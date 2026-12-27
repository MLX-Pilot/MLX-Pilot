// Opt-in translation unit. No duplication of the target projections, kernels,
// model loader or SSD format. The baseline build compiles muse.cpp on its own.
#include "muse.cpp"
#include "flash.h"

// Independent C++ implementation of the Muse assistant described by MLX-VLM's
// dflash2 and qwen3_dflash modules (see LICENSE.mlx-vlm). Batch size is one.
namespace {

#ifdef MUSE_FIXTURE
constexpr std::array<int, 2> taps{0, 2};
constexpr int draft_kv = 2, rank_dim = 64;
#else
constexpr std::array<int, 5> taps{1, 13, 25, 37, 49};
constexpr int draft_kv = 8, rank_dim = 256;
#endif
constexpr int draft_width = draft_kv * d_head;
constexpr int top_k = 16, group_width = 16, groups = hidden / group_width;

// Preserve references only for local layers that will actually evict keys.
// In particular a trial crossing token 2048 must not permanently evict old
// history until its accepted length is known. MLX arrays are value-semantic.
struct Trial {
    int n = 0;
    std::vector<std::optional<KV>> saved;

    void begin(const std::vector<KV> &caches, int count) {
        require(!n && count >= 1 && count <= 16, "invalid trial");
        n = count;
        saved.resize(caches.size());
        if (n > 1) {
            for (size_t i = 0; i < caches.size(); ++i) {
                const auto &c = caches[i];
                if (c.valid + n > c.size) {
                    require(n <= c.size, "trial wider than local cache");
                    saved[i] = c;
                }
            }
        }
    }

    void commit(std::vector<KV> &caches, int keep) {
        require(keep >= 1 && keep <= n && caches.size() == saved.size(), "bad commit");
        if (const int rejected = n - keep) {
            for (size_t i = 0; i < caches.size(); ++i) {
                auto &c = caches[i];
                if (!saved[i]) {
                    // No eviction, so rejected slots are simply invalid.
                    c.valid -= rejected;
                    c.cursor = c.valid % c.size;
                } else {
                    // A crossing multi-token append left the last 'size'
                    // positions in chronological order. Reuse its projected
                    // K/V for the committed inputs, without another forward.
                    const int first = c.size - n;
                    auto k = range(c.keys, first, first + keep);
                    auto v = range(c.values, first, first + keep);
                    c = std::move(*saved[i]);
                    c.update(k, v, keep);
                }
            }
        }
        saved.clear();
        n = 0;
    }
};

array bf16(Tensors &weights, const std::string &name, Shape shape) {
    auto x = consume(weights, name);
    require(x.shape() == shape && x.dtype() == mx::bfloat16, "bad assistant tensor: " + name);
    return x;
}

array rows(const array &x, int begin, int end) {
    return mx::slice(x, Shape{0, begin, 0}, Shape{1, end, x.shape(2)});
}

// Two independent banks (before/after attention or MLP), two causal taps.
// Dynamic coefficients are shared only within a group of 16 channels.
struct Conv {
    Matrix projection;
    array base;
    Conv(Tensors &w, const std::string &p, MuseMemory &m)
        : projection(w, p + "kernel_projection", hidden, 4 * groups, m),
          base(mx::reshape(bf16(w, p + "base_kernel", {2, 2, hidden}), {4, groups, group_width})) {}

    array operator()(const array &x, const array &dynamic, int bank) const {
        const int n = x.shape(1);
        auto coefficient = [&](int i) {
            return mx::take(base, i, 0) + mx::take(dynamic, i, 1);
        };
        const auto shape = Shape{n, groups, group_width};
        auto lag = mx::concatenate({mx::zeros({1, 1, hidden}, x.dtype()), rows(x, 0, n - 1)}, 1);
        auto result = coefficient(2 * bank) * mx::reshape(x, shape)
            + coefficient(2 * bank + 1) * mx::reshape(lag, shape);
        return mx::reshape(result, x.shape());
    }

    template <typename F>
    array residual(const array &x, const array &norm, F op) const {
        auto h = mx::fast::rms_norm(x, norm, eps);
        auto dynamic = mx::reshape(projection(h), {x.shape(1), 4, groups, 1});
        auto prepared = (*this)(h, dynamic, 0);
        return x + (*this)(op(prepared), dynamic, 1);
    }
};

// Only teacher states enter this cache. The assistant's own predictions
// are visible within their noncausal block and are discarded afterwards.
struct History {
    std::optional<array> keys, values;
    int cursor = 0;

    static array part(const array &x, int first, int end) {
        return mx::slice(x, Shape{0, 0, first, 0}, Shape{1, draft_kv, end, d_head});
    }

    array append(std::optional<array> &previous, const array &next) const {
        constexpr int limit = window - 1;
        if (!previous) return next;
        auto old = *previous;
        const int len = old.shape(2);
        if (next.shape(2) == 1 && len >= limit) {
            if (len > limit) old = part(old, len - limit, len);
            const int at = cursor < limit ? cursor : 0;
            return mx::slice_update(old, next, Shape{0, 0, at, 0}, Shape{1, draft_kv, at + 1, d_head});
        }
        if (cursor < len) {
            old = mx::concatenate({part(old, cursor, len), part(old, 0, cursor)}, 2);
        }
        // MLX-VLM RotatingKVCache retains at most max_size - 1 old
        // positions before appending a fresh chunk of teacher context.
        if (len >= limit) old = part(old, len - limit + 1, len);
        return mx::concatenate({old, next}, 2);
    }

    void update(const array &k, const array &v) {
        bool rotate = keys && keys->shape(2) >= window - 1 && k.shape(2) == 1;
        keys = append(keys, k);
        values = append(values, v);
        cursor = rotate ? (cursor < window - 1 ? cursor + 1 : 1) : keys->shape(2);
    }
};

struct DraftLayer {
    Matrix q, k, v, o, gate_proj, up, down;
    Conv attention_conv, mlp_conv;
    array q_norm, k_norm, input_norm, post_norm;
    History history;

    DraftLayer(Tensors &w, const std::string &p, MuseMemory &m)
        : q(w, p + "self_attn.q_proj", hidden, q_dim, m),
          k(w, p + "self_attn.k_proj", hidden, draft_width, m),
          v(w, p + "self_attn.v_proj", hidden, draft_width, m),
          o(w, p + "self_attn.o_proj", q_dim, hidden, m),
          gate_proj(w, p + "mlp.gate_proj", hidden, intermediate, m),
          up(w, p + "mlp.up_proj", hidden, intermediate, m),
          down(w, p + "mlp.down_proj", intermediate, hidden, m),
          attention_conv(w, p + "attention_conv.", m), mlp_conv(w, p + "mlp_conv.", m),
          q_norm(bf16(w, p + "self_attn.q_norm.weight", {d_head})),
          k_norm(bf16(w, p + "self_attn.k_norm.weight", {d_head})),
          input_norm(bf16(w, p + "input_layernorm.weight", {hidden})),
          post_norm(bf16(w, p + "post_attention_layernorm.weight", {hidden})) {}

    array forward(const array &x, const array &context, int offset, const Kernels &ops) {
        auto normalized = [](const array &x, const array &scale, int at) {
            auto h = mx::reshape(x, {1, x.shape(1), -1, d_head});
            h = mx::transpose(mx::fast::rms_norm(h, scale, eps), {0, 2, 1, 3});
            return mx::fast::rope(h, d_head, false, 500000.0f, 1.0f, at);
        };
        auto values = [&](const array &x) {
            return mx::transpose(mx::reshape(v(x), {1, x.shape(1), draft_kv, d_head}), {0, 2, 1, 3});
        };
        history.update(normalized(k(context), k_norm, offset - context.shape(1)), values(context));
        auto h = attention_conv.residual(x, input_norm, [&](const array &z) {
            auto query = normalized(q(z), q_norm, offset);
            auto key = mx::concatenate({*history.keys, normalized(k(z), k_norm, offset)}, 2);
            auto value = mx::concatenate({*history.values, values(z)}, 2);
            auto a = mx::fast::scaled_dot_product_attention(
                query, key, value, 1.0f / std::sqrt(float(d_head)));
            return o(mx::reshape(mx::transpose(a, {0, 2, 1, 3}), {1, z.shape(1), q_dim}));
        });
        return mlp_conv.residual(h, post_norm, [&](const array &z) {
            return down(ops.fused_mlp({gate_proj(z), up(z)})[0]);
        });
    }
};

struct Selector {
    Matrix project;
    array predecessor, successor;

    Selector(Tensors &w, MuseMemory &m)
        : project(w, "candidate_selector.hidden_projection", hidden, rank_dim, m),
          predecessor(bf16(w, "candidate_selector.predecessor_codebook.weight", {vocab, rank_dim})),
          successor(bf16(w, "candidate_selector.successor_codebook.weight", {vocab, rank_dim})) {}

    void select(const array &h, const Matrix &head, uint32_t anchor, uint32_t *ids, float *p) const {
        const int n = h.shape(1);
        auto logits = mx::reshape(head(h), {n, vocab});
        auto indices = mx::argpartition(logits, vocab - top_k, -1);
        auto candidates = mx::slice(indices, Shape{0, vocab - top_k}, Shape{n, vocab});
        auto unary = mx::take_along_axis(logits, candidates, -1);
        auto hidden_edges = mx::reshape(project(h), {n, rank_dim});
        auto previous = array(anchor, mx::uint32);
        Arrays choices, maxima;
        for (int i = 0; i < n; ++i) {
            auto options = mx::take(candidates, i, 0);
            auto edge = mx::take(predecessor, previous, 0) * mx::take(hidden_edges, i, 0);
            auto scores = mx::take(unary, i, 0) + mx::sum(edge * mx::take(successor, options, 0), -1);
            previous = mx::take(options, mx::argmax(scores), 0);
            choices.push_back(previous);
            maxima.push_back(mx::max(mx::softmax(mx::astype(scores, mx::float32), -1)));
        }
        auto tokens = mx::contiguous(mx::stack(choices));
        auto probabilities = mx::contiguous(mx::stack(maxima));
        mx::eval(tokens, probabilities);
        std::copy_n(tokens.data<uint32_t>(), n, ids);
        std::copy_n(probabilities.data<float>(), n, p);
    }
};

array embedded(MuseModel &model, const uint32_t *ids, int n, const MusePlane *raw) {
    require(ids && n > 0 && (raw != nullptr) == model.disk, "invalid embedding input");
    for (int i = 0; i < n; ++i) require(ids[i] < vocab, "bad token");
    return mx::reshape(model.embedding->embed(ids, n, raw), {1, n, hidden});
}

array target_choice(const array &logits) {
#ifdef MUSE_NORMALIZED
    // Match the dense teacher's BF16 subtraction for each position. Reducing
    // over the entire proposal block would couple distinct token positions.
    return mx::argmax(logits - mx::logsumexp(logits, -1, true), -1);
#else
    return mx::argmax(logits, -1);
#endif
}

} // namespace

struct MuseFlash {
    Budget budget;
    std::optional<Matrix> fc;
    std::optional<array> hidden_norm, norm;
    std::vector<DraftLayer> blocks;
    std::optional<Selector> selector;
    Arrays features;
    Trial trial;

    explicit MuseFlash(const char *path) {
        MuseMemory mem{};
        auto weights = mx::load_safetensors(std::string(path), mx::Device::cpu).first;
        materialize(weights, "fc.");
        fc.emplace(weights, "fc", hidden * int(taps.size()), hidden, mem);
        materialize(weights, "candidate_selector.");
        selector.emplace(weights, mem);
        for (size_t i = 0; i < taps.size(); ++i) {
            auto prefix = "layers." + std::to_string(i) + ".";
            materialize(weights, prefix);
            blocks.emplace_back(weights, prefix, mem);
        }
        materialize(weights, "");
        hidden_norm = bf16(weights, "hidden_norm.weight", {hidden});
        norm = bf16(weights, "norm.weight", {hidden});
        require(weights.empty() && mem.matrices[4] == 9 * taps.size() + 2, "wrong assistant weights");
    }

    void target(MuseModel &model, const uint32_t *ids, int n, const MusePlane *raw,
                bool verify, uint32_t *out) {
        require(!trial.n && n > 0 && n <= model.capacity - model.offset, "bad target span");
        if (verify) {
            require(out, "missing winners");
            trial.begin(model.caches, n);
            features.clear();
        } else {
            require(!out || n == 1, "last prompt step must be one ID");
        }
        auto h = mx::fast::rms_norm(embedded(model, ids, n, raw), std::nullopt, eps);
        Arrays parts;
        for (int i = 0; i < layers; ++i) {
            h = model.blocks[i].forward(h, model.caches[i], model.offset, n, model.ops);
            if (std::find(taps.begin(), taps.end(), i) != taps.end()) parts.push_back(h);
        }
        features.push_back(mx::concatenate(parts, -1));
        if (!verify) model.offset += n;
        if (!out) {
            Arrays pending{features.back()};
            for (const auto &c : model.caches) pending.insert(pending.end(), {c.keys, c.values});
            mx::eval(pending);
            mx::clear_cache();
            return;
        }
        auto logits = (*model.projection)(mx::fast::rms_norm(h, *model.norm, eps));
        logits = logits * array(0.19611613513818404f, logits.dtype());
        auto cap = array(20.0f, logits.dtype());
        auto winners = target_choice(mx::tanh(logits / cap) * cap);
        mx::eval(winners, features.back());
        std::copy_n(winners.data<uint32_t>(), n, out);
    }

    void propose(MuseModel &model, const uint32_t *ids, int n, const MusePlane *raw,
                 uint32_t *guesses, float *probabilities, size_t *kv_bytes) {
        require(!features.empty() && !trial.n && n >= 2 && n <= std::min(16, window)
            && n <= model.capacity - model.offset && guesses && probabilities && kv_bytes, "bad proposal");
        auto x = embedded(model, ids, n, raw);
        auto input = features.size() == 1 ? features.front() : mx::concatenate(features, 1);
        features.clear();
        // Project before clipping to match the reference QMM dispatch.
        // Early clipping changed raw draft IDs in the synthetic test.
        auto context = mx::fast::rms_norm((*fc)(input), *hidden_norm, eps);
        if (context.shape(1) >= window) {
            context = rows(context, context.shape(1) - window + 1, context.shape(1));
        }
        *kv_bytes = 0;
        for (auto &block : blocks) {
            x = block.forward(x, context, model.offset, model.ops);
            *kv_bytes += block.history.keys->nbytes() + block.history.values->nbytes();
        }
        auto final = rows(mx::fast::rms_norm(x, *norm, eps), 1, n);
        selector->select(final, *model.projection, ids[0], guesses, probabilities);
    }

    void commit(MuseModel &model, int keep) {
        require(features.size() == 1 && features.front().shape(1) == trial.n, "missing target features");
        trial.commit(model.caches, keep);
        features.front() = rows(features.front(), 0, keep);
        model.offset += keep;
    }
};

extern "C" MuseFlash *flash_open(const char *weights) {
    try {
        require(weights && mx::is_available(mx::Device::gpu), "missing assistant or GPU");
        mx::set_default_device(mx::Device::gpu);
        return new MuseFlash(weights);
    } catch (...) { record_error(); return nullptr; }
}
extern "C" void flash_close(MuseFlash *flash) { delete flash; }
extern "C" int flash_reset(MuseFlash *flash) {
    try {
        require(flash, "missing assistant");
        flash->features.clear();
        flash->trial = Trial{};
        for (auto &block : flash->blocks) block.history = History{};
        return 0;
    } catch (...) { record_error(); return -1; }
}
extern "C" int flash_target(MuseFlash *flash, MuseModel *target, const uint32_t *ids,
                             int n, const MusePlane *raw, int verify, uint32_t *output) {
    try {
        require(flash && target, "models not loaded");
        flash->target(*target, ids, n, raw, verify != 0, output);
        return 0;
    } catch (...) { record_error(); return -1; }
}
extern "C" int flash_propose(MuseFlash *flash, MuseModel *target, const uint32_t *ids,
                              int n, const MusePlane *raw, uint32_t *guesses,
                              float *confidence, size_t *kv_bytes) {
    try {
        require(flash && target, "models not loaded");
        flash->propose(*target, ids, n, raw, guesses, confidence, kv_bytes);
        return 0;
    } catch (...) { record_error(); return -1; }
}
extern "C" int flash_commit(MuseFlash *flash, MuseModel *target, int keep) {
    try {
        require(flash && target, "models not loaded");
        flash->commit(*target, keep);
        return 0;
    } catch (...) { record_error(); return -1; }
}

#ifdef MUSE_FIXTURE
#include "flash_kv_test.inc"
#endif
