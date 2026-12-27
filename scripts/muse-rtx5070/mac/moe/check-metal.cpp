// Build against the b13514 GGML public API. The graph runs directly on Metal,
// without a scheduler that could move a failed operation to CPU.
#include "ggml-alloc.h"
#include "ggml-backend.h"
#include "ggml-metal.h"
#include "gguf.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <map>
#include <stdexcept>
#include <string>
#include <vector>

static constexpr int cols = 256;
static constexpr int rows = 64;

static void check(bool ok, const char *message) {
    if (!ok) throw std::runtime_error(message);
}

static bool probe(ggml_backend_t backend, gguf_context *gguf, std::ifstream &file,
                  int64_t index, int experts, int k, int tokens, int width) {
    const auto type = gguf_get_tensor_type(gguf, index);
    auto *ctx = ggml_init({8 << 20, nullptr, true});
    check(ctx, "ggml_init");
    auto *graph = ggml_new_graph(ctx);
    auto *weights = ggml_new_tensor_3d(ctx, type, cols, rows, experts);
    auto *input = ggml_new_tensor_3d(ctx, GGML_TYPE_F32, cols, width, tokens);
    auto *scores = ggml_new_tensor_2d(ctx, GGML_TYPE_F32, experts, tokens);
    auto *ids = ggml_cont(ctx, ggml_argsort_top_k(ctx, scores, k));
    auto *output = ggml_mul_mat_id(ctx, weights, input, ids);
    ggml_build_forward_expand(graph, output);
    auto buffer = ggml_backend_alloc_ctx_tensors(ctx, backend);
    check(buffer, "Metal allocation");
    for (int i = 0; i < ggml_graph_n_nodes(graph); ++i) {
        auto *node = ggml_graph_node(graph, i);
        check(ggml_backend_supports_op(backend, node), ggml_op_name(node->op));
    }

    std::vector<unsigned char> packed(ggml_nbytes(weights));
    check(packed.size() <= gguf_get_tensor_size(gguf, index), "GGUF tensor too short");
    file.seekg(gguf_get_data_offset(gguf) + gguf_get_tensor_offset(gguf, index));
    check(bool(file.read(reinterpret_cast<char *>(packed.data()), packed.size())), "read GGUF");
    std::vector<float> matrix(ggml_nelements(weights));
    ggml_get_type_traits(type)->to_float(packed.data(), matrix.data(), matrix.size());

    std::vector<float> x(ggml_nelements(input)), s(ggml_nelements(scores));
    for (size_t i = 0; i < x.size(); ++i) x[i] = float(int((i * 97 + 43) % 509) - 254) / 254;
    for (int t = 0; t < tokens; ++t) {
        for (int rank = 0; rank < experts; ++rank) {
            s[t * experts + (rank * 5 + t + 1) % experts] = float(experts - rank);
        }
    }
    ggml_backend_tensor_set(weights, packed.data(), 0, packed.size());
    ggml_backend_tensor_set(input, x.data(), 0, ggml_nbytes(input));
    ggml_backend_tensor_set(scores, s.data(), 0, ggml_nbytes(scores));
    check(ggml_backend_graph_compute(backend, graph) == GGML_STATUS_SUCCESS, "Metal compute");

    std::vector<int32_t> gpu_ids(ggml_nelements(ids));
    std::vector<float> y(ggml_nelements(output));
    ggml_backend_tensor_get(ids, gpu_ids.data(), 0, ggml_nbytes(ids));
    ggml_backend_tensor_get(output, y.data(), 0, ggml_nbytes(output));
    int bad_ids = 0;
    double squared_error = 0, norm = 0, max_abs = 0;
    for (int t = 0; t < tokens; ++t) {
        for (int j = 0; j < k; ++j) {
            const int expert = (j * 5 + t + 1) % experts;
            bad_ids += gpu_ids[t * k + j] != expert;
            for (int row = 0; row < rows; ++row) {
                const float *a = &matrix[(expert * rows + row) * cols];
                const float *b = &x[(t * width + j % width) * cols];
                double ref = 0;
                for (int c = 0; c < cols; ++c) ref += double(a[c]) * b[c];
                double diff = y[(t * k + j) * rows + row] - ref;
                check(std::isfinite(diff), "non-finite result");
                squared_error += diff * diff;
                norm += ref * ref;
                max_abs = std::max(max_abs, std::abs(diff));
            }
        }
    }
    check(norm > 0, "zero reference");
    double relative = std::sqrt(squared_error / norm);
    bool ok = bad_ids == 0 && relative < 0.005;
    std::printf(R"({"tensor":"%s","type":"%s","experts":%d,"k":%d,"tokens":%d,"input_width":%d,"bad_ids":%d,"relative_l2":%.9g,"max_abs":%.9g,"pass":%s})" "\n",
                gguf_get_tensor_name(gguf, index), ggml_type_name(type), experts, k, tokens,
                width, bad_ids, relative, max_abs, ok ? "true" : "false");
    std::fflush(stdout);
    ggml_backend_buffer_free(buffer);
    ggml_free(ctx);
    return ok;
}

int main(int argc, char **argv) try {
    bool extended = argc == 3 && std::string(argv[2]) == "--extended";
    check(argc == 2 || extended, "usage: check-metal Muse-IQ2_XXS.gguf [--extended]");
    auto *gguf = gguf_init_from_file(argv[1], {true, nullptr});
    check(gguf, "GGUF metadata");
    std::ifstream file(argv[1], std::ios::binary);
    std::map<ggml_type, int64_t> samples;
    for (int layer = 0; layer < 52; ++layer) {
        for (auto projection : {"gate", "up", "down"}) {
            const auto name = "blk." + std::to_string(layer) + ".ffn_" + projection + ".weight";
            auto index = gguf_find_tensor(gguf, name.c_str());
            check(index >= 0, "missing FFN tensor");
            samples.emplace(gguf_get_tensor_type(gguf, index), index);
        }
    }
    check(samples.size() == 4, "expected the four FFN quantizations of the reference GGUF");
    auto backend = ggml_backend_metal_init();
    check(backend, "Metal backend");
    bool ok = true;
    for (const auto &[type, index] : samples) {
        for (int n : {1, 128}) {
            for (int e : {2, 13}) {
                if (e > 2 && !extended) continue;
                for (int k : {e - 1, e}) {
                    ok &= probe(backend, gguf, file, index, e, k, n, 1);
                    if (k > 1) ok &= probe(backend, gguf, file, index, e, k, n, k);
                }
            }
        }
    }
    ggml_backend_free(backend);
    gguf_free(gguf);
    return ok ? 0 : 1;
} catch (const std::exception &error) {
    std::fprintf(stderr, "%s\n", error.what());
    return 2;
}
