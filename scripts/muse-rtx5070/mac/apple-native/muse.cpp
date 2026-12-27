// Native text tower for the pinned Glimmer 1.5 configuration.
// Semantics follow Apple's mlx-lm model at 0d4d3d0, with an explicit
// preallocated K/V ring, validated tensor layouts and optional disk lookups.
#include "muse.h"
#include <mlx/mlx.h>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdio>
#include <memory>
#include <stdexcept>

namespace mx = mlx::core;

namespace {
using mx::array;
using Arrays = std::vector<array>;
using Tensors = std::unordered_map<std::string, array>;
using Shape = mx::Shape;
constexpr int d_head = 128, n_kv = 2, kv_dim = d_head * n_kv;
#ifdef MUSE_FIXTURE
constexpr int hidden = 256, intermediate = 512, heads = 4;
constexpr int vocab = 256, layers = 4, window = 8;
#else
constexpr int hidden = 6656, intermediate = 19968, heads = 32;
constexpr int vocab = 202048, layers = 52, window = 2048;
#endif
constexpr int q_dim = heads * d_head;
constexpr float eps = 1e-5f, post_eps = 1e-8f;
thread_local char last_error[512];

void record_error() noexcept {
    try {
        throw;
    } catch (const std::exception &e) {
        std::snprintf(last_error, sizeof(last_error), "%s", e.what());
    } catch (...) {
        std::snprintf(last_error, sizeof(last_error), "unexpected MLX error");
    }
}

void require(bool ok, const std::string &msg) {
    if (!ok) throw std::invalid_argument(msg);
}

// The companion Rust reader issues positional reads into u32-aligned
// buffers. view() preserves 16-bit BF16 bit patterns, unlike a numeric cast.
array plane(MusePlane p, int n, int width, mx::Dtype dtype) {
    const auto total = size_t(n) * width * dtype.size();
    require(p.data && p.words == total / 4 && total % 4 == 0, "invalid embedding plane");
    const auto packed = array(p.data, Shape{n, int(p.words / n)}, mx::uint32);
    return mx::view(packed, dtype);
}

// Move each tensor out of the loader map. Packed layers can then release
// their original storage as soon as the new contiguous buffers are ready.
array consume(Tensors &all, const std::string &key) {
    auto node = all.extract(key);
    require(!node.empty(), "missing tensor: " + key);
    return std::move(node.mapped());
}

struct Matrix {
    array w, scales, biases;
    int bits;
    int group;
    Matrix(Tensors &all, const std::string &name, int in, int out, MuseMemory &mem)
        : w(consume(all, name + ".weight")), scales(consume(all, name + ".scales")),
          biases(consume(all, name + ".biases")), bits(0), group(0) {
        require(w.ndim() == 2 && scales.ndim() == 2 && scales.shape(1) > 0, name);
        bits = (w.shape(1) * 32) / in;
        group = in / scales.shape(1);
        require(bits >= 2 && bits <= 4 && (group == 32 || group == 64 || group == 128)
            && w.shape() == Shape{out, in * bits / 32} && w.dtype() == mx::uint32
            && scales.shape() == Shape{out, in / group}
            && biases.shape() == scales.shape() && biases.dtype() == scales.dtype()
            && scales.dtype() == mx::bfloat16, "unsupported affine matrix: " + name);
        mem.matrices[bits]++;
    }

    array operator()(const array &x) const {
        return mx::quantized_matmul(x, w, scales, biases, true, group, bits, "affine");
    }

    array embed(const uint32_t *ids, int n, const MusePlane *raw) const {
        // Do not dequantize the whole vocabulary.
        if (raw) {
            return mx::dequantize(
                plane(raw[0], n, w.shape(1), w.dtype()),
                plane(raw[1], n, scales.shape(1), scales.dtype()),
                plane(raw[2], n, biases.shape(1), biases.dtype()), group, bits);
        }
        const auto indices = array(ids, Shape{n}, mx::uint32);
        return mx::dequantize(mx::take(w, indices, 0), mx::take(scales, indices, 0),
                              mx::take(biases, indices, 0), group, bits);
    }
};

// Pack projections sharing the same input along their output axis.
// No requantization. A mixed group remains separate when its layouts differ.
struct Parallel {
    std::vector<Matrix> matrices;
    Shape cuts;
    Parallel(std::vector<Matrix> m, bool fuse, MuseMemory &mem) : matrices(std::move(m)) {
        auto &first = matrices.front();
        const bool compatible = std::all_of(matrices.begin(), matrices.end(), [&](const auto &a) {
            return a.group == first.group && a.bits == first.bits;
        });
        if (fuse && compatible) {
            Arrays weights, scales, biases;
            int offset = 0;
            for (auto &a : matrices) {
                if (offset > 0) cuts.push_back(offset);
                offset += a.w.shape(0);
                weights.push_back(a.w);
                scales.push_back(a.scales);
                biases.push_back(a.biases);
            }
            first.w = mx::concatenate(weights, 0);
            first.scales = mx::concatenate(scales, 0);
            first.biases = mx::concatenate(biases, 0);
            mx::eval(first.w, first.scales, first.biases);
            matrices.erase(matrices.begin() + 1, matrices.end());
        }
        mem.projections += matrices.size();
    }

    Arrays operator()(const array &x) const {
        if (!cuts.empty()) return mx::split(matrices.front()(x), cuts, -1);
        Arrays outputs;
        for (const auto &a : matrices) outputs.push_back(a(x));
        return outputs;
    }
};

array norm_weight(const Tensors &all, const std::string &key, bool centered = true) {
    auto w = all.at(key + ".weight");
    require(w.shape() == Shape{hidden} && w.dtype() == mx::bfloat16, "invalid norm: " + key);
    if (centered) w = w + array(1.0f, w.dtype());
    return w;
}

Shape kv_shape(int n) { return {1, n_kv, n, d_head}; }

array range(const array &a, int begin, int end) {
    return mx::slice(a, Shape{0, 0, begin, 0}, kv_shape(end));
}

// A single sequence, with monotonic absolute RoPE offsets and independent
// physical write indices. Keep at most 2048 tokens on the 39 local layers.
struct KV {
    int size, cursor = 0, valid = 0;
    array keys, values;
    explicit KV(int n) : size(n), keys(mx::zeros(kv_shape(n), mx::bfloat16)),
                         values(mx::zeros(kv_shape(n), mx::bfloat16)) {}

    array append(array &cache, const array &x, int n) const {
        if (n > 1 && valid + n > size) {
            // Every query in a prefill chunk must still see its own left
            // context. Keep up to size - 1 *old* entries for the first one.
            auto prior = range(cache, 0, valid);
            if (valid == size && cursor != 0) {
                prior = mx::concatenate({range(cache, cursor, size), range(cache, 0, cursor)}, 2);
            }
            if (valid == size) prior = range(prior, 1, size);
            auto full = mx::concatenate({prior, x}, 2);
            cache = mx::contiguous(range(full, full.shape(2) - size, full.shape(2)));
            return full;
        }
        cache = mx::slice_update(cache, x, Shape{0, 0, cursor, 0}, kv_shape(cursor + n));
        return range(cache, 0, std::min(size, valid + n));
    }

    void update(array &k, array &v, int n) {
        k = append(keys, k, n);
        v = append(values, v, n);
        cursor = n > 1 && valid + n > size ? 0 : (cursor + n) % size;
        valid = std::min(size, valid + n);
    }
};

Arrays silu(const Arrays &x) { return {x[0] * mx::sigmoid(x[0])}; }
Arrays swiglu(const Arrays &x) { return {(x[0] * mx::sigmoid(x[0])) * x[1]}; }
Arrays gate(const Arrays &x) { return {x[0] * mx::sigmoid(x[1])}; }
struct Kernels {
    bool fuse;
    using Fn = std::function<Arrays(const Arrays &)>;
    Fn activation = mx::compile(silu, true);
    Fn fused_mlp = mx::compile(swiglu, true);
    Fn fused_gate = mx::compile(gate, true);
};

struct Layer {
    bool local;
    Parallel attention, feed_forward;
    Matrix out, down;
    array pre_attn, post_attn, pre_ff, post_ff;
    Layer(Tensors &all, const std::string &p, bool sliding, bool fuse, MuseMemory &mem)
        : local(sliding),
          attention({
              Matrix(all, p + "self_attn.q_proj", hidden, q_dim, mem),
              Matrix(all, p + "self_attn.k_proj", hidden, kv_dim, mem),
              Matrix(all, p + "self_attn.v_proj", hidden, kv_dim, mem),
              Matrix(all, p + "self_attn.gate_proj", hidden, q_dim, mem)}, fuse, mem),
          feed_forward({
              Matrix(all, p + "mlp.gate_proj", hidden, intermediate, mem),
              Matrix(all, p + "mlp.up_proj", hidden, intermediate, mem)}, fuse, mem),
          out(all, p + "self_attn.o_proj", q_dim, hidden, mem),
          down(all, p + "mlp.down_proj", intermediate, hidden, mem),
          pre_attn(norm_weight(all, p + "input_layernorm")),
          post_attn(norm_weight(all, p + "post_attention_layernorm")),
          pre_ff(norm_weight(all, p + "pre_feedforward_layernorm")),
          post_ff(norm_weight(all, p + "post_feedforward_layernorm")) {
        mem.projections += 2; // output and down
    }

    array forward(const array &x, KV &cache, int offset, int n, const Kernels &ops) const {
        const auto input = mx::fast::rms_norm(x, pre_attn, eps);
        auto parts = attention(input);
        auto query = mx::fast::rms_norm(
            mx::reshape(parts[0], {1, n, heads, d_head}), std::nullopt, eps);
        query = query * array(3.87f, query.dtype());
        auto key = mx::fast::rms_norm(
            mx::reshape(parts[1], {1, n, n_kv, d_head}), std::nullopt, eps);
        auto value = mx::reshape(parts[2], {1, n, n_kv, d_head});
        query = mx::transpose(query, {0, 2, 1, 3});
        key = mx::transpose(key, {0, 2, 1, 3});
        value = mx::transpose(value, {0, 2, 1, 3});
        if (local) {
            query = mx::fast::rope(query, d_head, false, 500000.0f, 1.0f, offset);
            key = mx::fast::rope(key, d_head, false, 500000.0f, 1.0f, offset);
        }
        cache.update(key, value, n);
        const bool across_boundary = local && key.shape(2) > window;
        auto a = mx::fast::scaled_dot_product_attention(query, key, value,
            1.0f / std::sqrt(float(d_head)), across_boundary ? window : -1, n > 1 ? "causal" : "");
        a = mx::reshape(mx::transpose(a, {0, 2, 1, 3}), {1, n, q_dim});
        auto &g = parts[3];
        auto gated = ops.fuse ? ops.fused_gate({a, g})[0] : a * mx::sigmoid(g);
        auto h = x + mx::fast::rms_norm(out(gated), post_attn, post_eps);
        auto normalized = mx::fast::rms_norm(h, pre_ff, eps);
        auto ff = feed_forward(normalized);
        auto &s = ff[0], &u = ff[1];
        auto activated = ops.fuse ? ops.fused_mlp({s, u})[0] : ops.activation({s})[0] * u;
        return h + mx::fast::rms_norm(down(activated), post_ff, post_eps);
    }
};

Tensors load(const char *const *shards, size_t count, bool disk, MuseMemory &memory) {
    Tensors text;
    for (size_t i = 0; i < count; ++i) {
        auto file = mx::load_safetensors(std::string(shards[i]), mx::Device::cpu);
        for (auto &[key, data] : file.first) {
            auto name = key;
            if (name.starts_with("language_model.")) name.erase(0, 15);
            if (name.starts_with("model.language_model.")) name.erase(6, 15);
            if (!(name.starts_with("model.layers.") || name.starts_with("model.embed_tokens.")
                || name == "model.norm.weight" || name.starts_with("lm_head."))) continue;
            require(text.emplace(name, data).second, "duplicate text tensor: " + name);
            if (disk && name.starts_with("model.embed_tokens.")) {
                memory.offloaded += data.nbytes();
            }
        }
    }
    return text;
}
// Evaluating lazy safetensors on the CPU alone lets the compressor evict
// weights before the GPU first sees their buffers. Schedule a tiny reduction
// on each buffer and finish a layer before proceeding to the next one.
void materialize(const Tensors &all, const std::string &prefix) {
    Arrays reads;
    for (const auto &[key, tensor] : all) {
        if (!key.starts_with(prefix)) continue;
        auto flat = mx::reshape(tensor, {-1});
        auto part = mx::slice(flat, Shape{0}, Shape{std::min(128, flat.shape(0))});
        auto converted = mx::astype(part, mx::float32, mx::Device::gpu);
        reads.push_back(mx::sum(converted, false, mx::Device::gpu));
    }
    require(!reads.empty(), "no weights: " + prefix);
    mx::eval(reads);
    mx::clear_cache();
}

// The CLI owns this MLX process. Restore both settings on unload or failure.
struct Budget {
    std::optional<size_t> wired;
    size_t cache;
    Budget() : cache(mx::set_cache_limit(128ULL << 20)) {
        try {
            const auto &info = mx::device_info(mx::Device::gpu);
            auto it = info.find("max_recommended_working_set_size");
            if (it != info.end()) wired = mx::set_wired_limit(std::get<size_t>(it->second));
        } catch (...) {
            mx::set_cache_limit(cache);
            throw;
        }
    }
    ~Budget() {
        try {
            mx::synchronize();
            if (wired) mx::set_wired_limit(*wired);
            mx::set_cache_limit(cache);
        } catch (...) {
            record_error();
        }
    }
};
} // namespace

struct MuseModel {
    Budget budget;
    MuseMemory mem{};
    bool disk;
    Kernels ops;
    std::vector<Layer> blocks;
    std::vector<KV> caches;
    std::optional<Matrix> embedding, projection;
    std::optional<array> norm;
    int capacity = 0, offset = 0;

    MuseModel(const char *const *shards, size_t count, bool fuse, bool use_file)
        : disk(use_file), ops{fuse} {
        auto all = load(shards, count, disk, mem);
        if (!disk) materialize(all, "model.embed_tokens.");
        embedding.emplace(all, "model.embed_tokens", hidden, vocab, mem);
        materialize(all, "lm_head.");
        projection.emplace(all, "lm_head", hidden, vocab, mem);
        mem.projections = 1; // lm_head
        materialize(all, "model.norm.");
        norm = norm_weight(all, "model.norm", false);
        Arrays centered;
        for (int i = 0; i < layers; ++i) {
            const auto prefix = "model.layers." + std::to_string(i) + ".";
            materialize(all, prefix);
            auto &l = blocks.emplace_back(all, prefix, (i + 1) % 4 != 0, fuse, mem);
            centered.insert(centered.end(), {l.pre_attn, l.post_attn, l.pre_ff, l.post_ff});
        }
        mx::eval(centered);
        mx::clear_cache();
    }

    void start(int maximum) {
        require(maximum > 0 && maximum <= 4096, "bad context capacity");
        caches.clear();
        offset = 0;
        capacity = maximum;
        mx::reset_peak_memory();
        mem.kv = 0;
        for (const auto &layer : blocks) {
            const auto n = layer.local ? std::min(window, maximum) : maximum;
            caches.emplace_back(n);
            mem.kv += 2 * caches.back().keys.nbytes();
        }
    }

    void step(const uint32_t *ids, int n, const MusePlane *raw, uint32_t *prediction) {
        require(ids && n > 0 && n <= capacity - offset && (raw != nullptr) == disk, "invalid input");
        for (int i = 0; i < n; ++i) require(ids[i] < vocab, "id outside vocabulary");
        auto h = mx::reshape(embedding->embed(ids, n, raw), {1, n, hidden});
        h = mx::fast::rms_norm(h, std::nullopt, eps);
        for (int i = 0; i < layers; ++i) {
            h = blocks[i].forward(h, caches[i], offset, n, ops);
        }
        offset += n;
        if (!prediction) {
            // MLX lazy evaluation skips the final layer's unused output for
            // prefill, including the very large vocabulary projection.
            Arrays pending;
            for (const auto &c : caches) pending.insert(pending.end(), {c.keys, c.values});
            mx::eval(pending);
            return;
        }
        auto y = mx::fast::rms_norm(mx::take(h, n - 1, 1), *norm, eps);
        auto z = (*projection)(y);
        z = z * array(0.19611613513818404f, z.dtype());
        auto cap = array(20.0f, z.dtype());
        auto logits = mx::tanh(z / cap) * cap;
        auto id = mx::argmax(logits - mx::logsumexp(logits, true));
        *prediction = id.item<uint32_t>();
        require(*prediction < vocab, "invalid prediction");
    }
};

extern "C" MuseModel *muse_open(const char *const *files, size_t n, int fuse, int disk) {
    try {
        require(files && n > 0 && mx::is_available(mx::Device::gpu), "MLX GPU unavailable or no weights");
        mx::set_default_device(mx::Device::gpu);
        return new MuseModel(files, n, fuse, disk);
    } catch (...) { record_error(); return nullptr; }
}

extern "C" int muse_start(MuseModel *model, int capacity) {
    try {
        require(model, "model not loaded");
        model->start(capacity);
        return 0;
    } catch (...) { record_error(); return -1; }
}

extern "C" int muse_step(MuseModel *model, const uint32_t *tokens, int length,
                         const MusePlane *embedding, uint32_t *prediction) {
    try {
        require(model, "model not loaded");
        model->step(tokens, length, embedding, prediction);
        return 0;
    } catch (...) { record_error(); return -1; }
}

extern "C" MuseMemory muse_memory(const MuseModel *model) {
    try {
        require(model, "model not loaded");
        auto stats = model->mem;
        stats.active = mx::get_active_memory();
        stats.peak = mx::get_peak_memory();
        stats.cache = mx::get_cache_memory();
        return stats;
    } catch (...) { record_error(); return {}; }
}

extern "C" const char *muse_error() { return last_error; }
extern "C" void muse_close(MuseModel *model) { delete model; }
