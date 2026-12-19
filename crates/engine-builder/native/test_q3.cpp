// Standalone hardware regression for the packed Q3_K projection and graph replays.
// Build and run as described in README.md. No model or Python modules required.
#include "strata/kernels/mlx_pilot.hpp"

#include <cuda_runtime_api.h>
#include <immintrin.h>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <random>
#include <vector>

static void check(cudaError_t rc) {
    if (rc != cudaSuccess) {
        std::fprintf(stderr, "CUDA failure %s\n", cudaGetErrorString(rc));
        std::exit(1);
    }
}

static float to_float(const uint8_t* p) {
    return _mm_cvtss_f32(_mm_cvtph_ps(_mm_cvtsi32_si128(p[0] + p[1] * 256)));
}

struct Reference {
    float fp32;
    double fp64, l1;
};

// Independent scalar decode. Pairwise FP32 follows Strata, FP64 accumulates serially.
static Reference expected(const uint8_t* row, const uint8_t* x) {
    float dots[16]{};
    double fp64 = 0, l1 = 0;
    for (int piece = 0; piece < 16; ++piece) {
        const auto* b = row + 110 * (piece / 8);
        const auto* a = x + 36 * piece;
        const int chunk = piece % 8;
        int sum = 0;
        for (int i = 0; i < 32; ++i) {
            const int low = (b[32 + (chunk / 4) * 32 + i] >> ((chunk % 4) * 2)) & 3;
            const int weight = low - ((b[i] & (1 << chunk)) ? 0 : 4);
            const int k = 2 * chunk + i / 16;
            const int s = ((b[96 + k % 8] >> (k / 8 * 4)) & 15) +
                          16 * ((b[104 + k % 4] >> (k / 4 * 2)) & 3) - 32;
            sum += weight * s * static_cast<int8_t>(a[4 + i]);
        }
        const float factor = to_float(b + 108) * to_float(a);
        dots[piece] += factor * sum;
        const double term = static_cast<double>(to_float(b + 108)) * to_float(a) * sum;
        fp64 += term;
        l1 += std::abs(term);
    }
    for (int n = 8; n; n /= 2)
        for (int j = 0; j < n; ++j) dots[j] += dots[j + n];
    return {dots[0], fp64, l1};
}

int main() {
    mlx_pilot::load();
    if (!mlx_pilot::enabled() || !mlx_pilot::auditing()) return 2;
    cudaStream_t stream;
    check(cudaStreamCreate(&stream));
    constexpr int offset = 16;
    constexpr int blob_bytes = offset + 2048 * 220;
    std::vector<uint8_t> w(3 * blob_bytes), x(9 * 576), readback(w.size());
    const int start[]{0, 1, 1, 3, 9}, dst[]{1, 3, 0, 9, 4, 6, 5, 8, 7}, groups = 4;
    // Guard rows before/after the output and an unused destination at index 2.
    std::vector<float> want(2048 * 12, -999.f), got(want.size());
    std::vector<Reference> refs(9 * 2048);
    double max_abs = 0, max_rel = 0;
    // The product of two finite binary16 scales fits exactly in binary32.
    // One FP32 multiply and four additions, plus the FP64 sum and L1 roundoff.
    constexpr double g32 = 5 * 0x1p-24 / (1 - 5 * 0x1p-24);
    constexpr double g64 = 15 * 0x1p-53 / (1 - 15 * 0x1p-53);
    constexpr double bound = (g32 + g64) / (1 - g64);
    auto alloc = [](size_t bytes, const void* src = nullptr) {
        void* p;
        check(cudaMalloc(&p, bytes));
        if (src) check(cudaMemcpy(p, src, bytes, cudaMemcpyHostToDevice));
        return p;
    };
    auto* gw = static_cast<uint8_t*>(alloc(w.size()));
    void* gx = alloc(x.size());
    auto* out = static_cast<float*>(alloc(want.size() * sizeof(float)));
    const unsigned long long ptr[]{reinterpret_cast<uintptr_t>(gw), 0, reinterpret_cast<uintptr_t>(gw + blob_bytes),
                                   reinterpret_cast<uintptr_t>(gw + 2 * blob_bytes)};
    const auto* gp = static_cast<unsigned long long*>(alloc(sizeof(ptr), ptr));
    const auto* gs = static_cast<int*>(alloc(sizeof(start), start));
    const auto* gn = static_cast<int*>(alloc(sizeof(groups), &groups));
    const auto* gd = static_cast<int*>(alloc(sizeof(dst), dst));
    cudaGraph_t graph;
    cudaGraphExec_t exec;
    check(cudaStreamBeginCapture(stream, cudaStreamCaptureModeGlobal));
    mlx_pilot::down(gp, gs, gn, gd, gx, out + 2048, offset, 2, stream);
    check(cudaStreamEndCapture(stream, &graph));
    check(cudaGraphInstantiate(&exec, graph, 0));
    for (unsigned seed = 0; seed < 32; ++seed) {
        std::mt19937 rng(seed);
        // Keep the first three entries identical to the original 32-seed test.
        for (int i = 0; i < 2 * blob_bytes; ++i) w[i] = static_cast<uint8_t>(rng());
        for (int i = 0; i < 3 * 576; ++i) x[i] = seed ? static_cast<uint8_t>(rng()) : 0;
        for (int i = 0; i < 2; ++i)
            for (int j = 0; j < 4096; ++j)
                w[i * blob_bytes + offset + j * 110 + 109] = 0x20 + rng() % 24;
        for (int j = 1; j < 3 * 576; j += 36) x[j] = 0x20 + rng() % 24;
        // Six entries cross the four-entry activation tile boundary.
        constexpr uint16_t scales[]{0, 1, 0x0400, 0x3c00, 0x7bff, 0xfbff};
        for (int j = 0; j < 4096; ++j) {
            auto* b = w.data() + 2 * blob_bytes + offset + j * 110;
            for (int k = 0; k < 108; ++k) b[k] = static_cast<uint8_t>(rng());
            if (j < 6) {
                std::memset(b, j < 2 ? 0 : 255, 32);
                std::memset(b + 32, j < 4 ? 0 : 255, 64); // rows of -4, zero, +3
            }
            if (j % 4 < 2) std::memset(b + 96, j % 4 ? 255 : 0, 12); // scales +31 and -32
            std::memcpy(b + 108, &scales[(j + seed) % 6], 2);
        }
        for (int i = 3; i < 9; ++i) {
            auto* a = x.data() + i * 576;
            for (int k = 0; k < 576; ++k) a[k] = seed ? static_cast<uint8_t>(rng()) : 0;
            for (int k = 0; k < 16; ++k) std::memcpy(a + k * 36, &scales[i - 3], 2);
        }
        for (int i = 0; i < 9; ++i) {
            const int blob = i < 1 ? 0 : (i < 3 ? 1 : 2);
            for (int r = 0; r < 2048; ++r) {
                auto& ref = refs[i * 2048 + r];
                ref = expected(w.data() + blob * blob_bytes + offset + r * 220, x.data() + i * 576);
                want[(1 + dst[i]) * 2048 + r] = ref.fp32;
            }
        }
        check(cudaMemcpy(gw, w.data(), w.size(), cudaMemcpyHostToDevice));
        check(cudaMemcpy(gx, x.data(), x.size(), cudaMemcpyHostToDevice));
        check(cudaMemcpy(out, want.data(), want.size() * sizeof(float), cudaMemcpyHostToDevice));
        check(cudaGraphLaunch(exec, stream));
        check(cudaStreamSynchronize(stream));
        check(cudaMemcpy(got.data(), out, got.size() * sizeof(float), cudaMemcpyDeviceToHost));
        if (std::memcmp(got.data(), want.data(), got.size() * sizeof(float)) != 0) {
            std::fprintf(stderr, "projection mismatch on seed %u\n", seed);
            return 3;
        }
        auto unchanged = [&](const void* device, const void* host, size_t bytes) {
            check(cudaMemcpy(readback.data(), device, bytes, cudaMemcpyDeviceToHost));
            return std::memcmp(readback.data(), host, bytes) == 0;
        };
        if (!unchanged(gw, w.data(), w.size()) || !unchanged(gx, x.data(), x.size()) ||
            !unchanged(gp, ptr, sizeof(ptr)) || !unchanged(gs, start, sizeof(start)) ||
            !unchanged(gn, &groups, sizeof(groups)) || !unchanged(gd, dst, sizeof(dst))) {
            std::fprintf(stderr, "input modified on seed %u\n", seed);
            return 4;
        }
        for (int i = 0; i < 9; ++i) {
            for (int r = 0; r < 2048; ++r) {
                const auto& ref = refs[i * 2048 + r];
                const double error = std::abs(got[(1 + dst[i]) * 2048 + r] - ref.fp64);
                if (!(error <= bound * ref.l1)) {
                    std::fprintf(stderr, "FP64 mismatch seed=%u entry=%d row=%d error=%.17g limit=%.17g\n",
                                 seed, i, r, error, bound * ref.l1);
                    return 5;
                }
                max_abs = std::fmax(max_abs, error);
                if (ref.fp64 != 0) max_rel = std::fmax(max_rel, error / std::abs(ref.fp64));
            }
        }
    }
    mlx_pilot::report();
    std::printf("fp64_max_abs=%.17g fp64_max_rel_nonzero=%.17g\n", max_abs, max_rel);
    check(cudaGraphExecDestroy(exec));
    check(cudaGraphDestroy(graph));
    check(cudaStreamDestroy(stream));
    for (auto p : std::array<const void*, 7>{gp, gs, gn, gd, out, gx, gw})
        check(cudaFree(const_cast<void*>(p)));
}
