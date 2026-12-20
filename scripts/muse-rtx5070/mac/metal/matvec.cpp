// Standalone, read-only microbenchmark for llama.cpp b13514, macOS arm64.
#include <ggml.h>
#include <ggml-alloc.h>
#include <ggml-backend.h>
#include <ggml-metal.h>
#include <gguf.h>
#include <sys/sysctl.h>

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <string>
#include <vector>

namespace {
constexpr int hidden = 6656;
constexpr int ff = 19968;
constexpr int copies = 4;
constexpr int samples = 64;
constexpr int warmups = 3;
constexpr int trials = 11;
using Clock = std::chrono::steady_clock;

void check(bool ok, const char *why) {
    if (!ok) {
        std::fprintf(stderr, "%s\n", why);
        std::exit(1);
    }
}

int pressure() {
    int level = 0;
    size_t n = sizeof(level);
    check(sysctlbyname("kern.memorystatus_vm_pressure_level", &level, &n, nullptr, 0) == 0,
          "Cannot measure memory pressure");
    check(level == 1 || level == 2, "Critical or unknown pressure, aborting");
    return level;
}

struct Weights {
    std::vector<unsigned char> data;
    int64_t index;
};

Weights load(const char *path, gguf_context *meta, ggml_type type) {
    // Equal shapes for all formats. Take whole, unmodified quantization blocks.
    // The Q3_K reference uses a prefix of the embedding, not a Muse FFN layer.
    const size_t bytes = ggml_row_size(type, hidden) * ff;
    for (int64_t i = 0; i < gguf_get_n_tensors(meta); ++i) {
        if (gguf_get_tensor_type(meta, i) != type || gguf_get_tensor_size(meta, i) < bytes) continue;
        const char *name = gguf_get_tensor_name(meta, i);
        if (type == GGML_TYPE_Q3_K ? std::strcmp(name, "token_embd.weight") != 0
                                   : std::strstr(name, ".ffn_") == nullptr) continue;
        Weights w{std::vector<unsigned char>(bytes), i};
        std::ifstream input(path, std::ios::binary);
        input.seekg(gguf_get_data_offset(meta) + gguf_get_tensor_offset(meta, i));
        input.read(reinterpret_cast<char *>(w.data.data()), bytes);
        check(input.good(), "Weight read failed");
        return w;
    }
    check(false, "Representative tensor missing");
    return {};
}

void bench(ggml_backend_t backend, const Weights &w, ggml_type type, int cols, int batch) {
    pressure();
    const int rows = cols == hidden ? ff : hidden;
    const auto *traits = ggml_get_type_traits(type);
    check(traits && traits->to_float, "Missing reference decoder");
    auto *ctx = ggml_init({1024 * 1024, nullptr, true});
    check(ctx, "Cannot allocate context");
    auto *graph = ggml_new_graph_custom(ctx, 64, false);
    auto *x = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, cols, batch);
    ggml_tensor *matrix[copies], *out[copies];
    for (int i = 0; i < copies; ++i) {
        matrix[i] = ggml_new_tensor_2d(ctx, type, cols, rows);
        check(ggml_nbytes(matrix[i]) == w.data.size(), "Incorrect matrix size");
        out[i] = ggml_mul_mat(ctx, matrix[i], x);
        ggml_set_output(out[i]);
        ggml_build_forward_expand(graph, out[i]);
    }
    check(ggml_graph_n_nodes(graph) == copies, "Unexpected graph");
    auto buffer = ggml_backend_alloc_ctx_tensors(ctx, backend);
    check(buffer, "Cannot allocate tensors");
    std::vector<float> input(batch * cols), output(batch * rows), row(cols);
    uint32_t seed = 42;
    for (auto &v : input) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        v = float(seed >> 8) / 8388608.f - 1.f;
    }
    ggml_backend_tensor_set(x, input.data(), 0, ggml_nbytes(x));
    for (int i = 0; i < copies; ++i) {
        check(ggml_backend_supports_op(backend, out[i]), "Metal does not support MUL_MAT");
        ggml_backend_tensor_set(matrix[i], w.data.data(), 0, w.data.size());
    }
    std::vector<double> ref(batch * samples, 0);
    auto index = [rows](int s) { return s * (rows - 1) / (samples - 1); };
    for (int s = 0; s < samples; ++s) {
        traits->to_float(w.data.data() + index(s) * ggml_row_size(type, cols), row.data(), cols);
        for (int b = 0; b < batch; ++b) {
            for (int j = 0; j < cols; ++j)
                ref[b * samples + s] += double(input[b * cols + j]) * row[j];
        }
    }

    for (int r = -warmups; r < trials; ++r) {
        const int before = pressure();
        const auto start = Clock::now();
        const auto status = ggml_backend_graph_compute(backend, graph);
        const double sec = std::chrono::duration<double>(Clock::now() - start).count();
        check(status == GGML_STATUS_SUCCESS && sec > 0, "MUL_MAT failed");
        const int after = pressure();
        double sum_ref = 0, sum_diff = 0, max_diff = 0;
        for (auto *y : out) {
            ggml_backend_tensor_get(y, output.data(), 0, ggml_nbytes(y));
            for (float v : output) check(std::isfinite(v), "Nonfinite result");
            for (int b = 0; b < batch; ++b) {
                for (int s = 0; s < samples; ++s) {
                    const double expected = ref[b * samples + s];
                    const double diff = output[b * rows + index(s)] - expected;
                    max_diff = std::max(max_diff, std::abs(diff));
                    sum_ref += expected * expected;
                    sum_diff += diff * diff;
                }
            }
        }
        const double relative = std::sqrt(sum_diff / sum_ref);
        check(relative < 0.01, "Sampled relative L2 error >= 1%");
        if (r < 0) continue;
        std::printf("{\"type\":\"%s\",\"tensor_index\":%lld,\"cols\":%d,\"rows\":%d,"
                    "\"batch\":%d,\"copies\":%d,\"bytes_per_matrix\":%zu,\"run\":%d,"
                    "\"graph_s\":%.9f,\"sample_rows\":%d,\"relative_l2\":%.8g,\"max_abs\":%.8g,"
                    "\"pressure_before\":%d,\"pressure_after\":%d}\n", ggml_type_name(type),
                    static_cast<long long>(w.index), cols, rows, batch, copies, w.data.size(),
                    r + 1, sec, samples, relative, max_diff, before, after);
    }
    ggml_backend_buffer_free(buffer);
    ggml_free(ctx);
}
}  // namespace

int main(int argc, char **argv) {
    check(argc == 3, "Usage: matvec DENSE_UD_IQ2_XXS.gguf DENSE_UD_Q4_K_XL.gguf");
    pressure();
    gguf_context *iq = gguf_init_from_file(argv[1], {true, nullptr});
    gguf_context *q4 = gguf_init_from_file(argv[2], {true, nullptr});
    check(iq && q4, "Invalid GGUF");
    auto backend = ggml_backend_metal_init();
    check(backend && ggml_backend_is_metal(backend), "Metal unavailable");
    std::fprintf(stderr, "backend: %s\n", ggml_backend_name(backend));
    for (auto type : {GGML_TYPE_IQ2_S, GGML_TYPE_IQ3_XXS, GGML_TYPE_Q4_K,
                      GGML_TYPE_IQ2_XXS, GGML_TYPE_IQ3_S, GGML_TYPE_Q3_K}) {
        pressure();
        const bool use_q4 = type == GGML_TYPE_Q4_K;
        auto w = load(argv[use_q4 ? 2 : 1], use_q4 ? q4 : iq, type);
        for (int cols : {hidden, ff})
            for (int batch : {1, 4}) bench(backend, w, type, cols, batch);
    }
    ggml_backend_free(backend);
    gguf_free(iq);
    gguf_free(q4);
}
