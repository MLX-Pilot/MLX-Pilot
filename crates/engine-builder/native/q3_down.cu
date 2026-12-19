// Qwen4 GSQ-RCO Q3_K down, ABI 1. Cooperatively stage 8/16 rows of
// packed experts and up to four Q8_1 inputs using contiguous global reads.
static_assert(MLX_THREADS == 128 || MLX_THREADS == 256, "unsupported launch");

extern "C" {
__constant__ unsigned mlx_abi[2] = {0x51031101, MLX_THREADS};
__device__ unsigned long long mlx_count[3] = {};
}

using Byte = unsigned char;
constexpr int rows = MLX_THREADS / 16;
constexpr int row_words = 55;   // two 110-byte Q3_K blocks
constexpr int act_words = 16 * 9;
constexpr int tile = 4;

__device__ __forceinline__ float half_value(unsigned short bits) {
    float value;
    asm("cvt.f32.f16 %0, %1;" : "=f"(value) : "h"(bits));
    return value;
}

__device__ __forceinline__ unsigned word(const unsigned* p, unsigned shift) {
    // The second block starts two bytes into word 27. All callers use
    // offsets 0..23, so both aligned reads remain inside the current row.
    unsigned v;
    asm("shf.r.wrap.b32 %0, %1, %2, %3;" : "=r"(v) : "r"(p[0]), "r"(p[1]), "r"(shift));
    return v;
}

__device__ __forceinline__ int scale(const Byte* scales, int i) {
    const unsigned low = (scales[i & 7] >> ((i >> 3) * 4)) & 15;
    const unsigned high = (scales[8 + (i & 3)] >> ((i >> 2) * 2)) & 3;
    return static_cast<int>(low | (high << 4)) - 32;
}

__device__ __forceinline__ void stage(const unsigned* src, unsigned* dst, int remaining) {
    const int words = (remaining < tile ? remaining : tile) * act_words;
    for (int i = threadIdx.x; i < words; i += MLX_THREADS) dst[i] = src[i];
}

extern "C" __global__ void __launch_bounds__(MLX_THREADS)
mlx_q3_down(const unsigned long long* __restrict__ groups, const int* __restrict__ starts,
            const int* __restrict__ count, const int* __restrict__ destinations,
            const unsigned* __restrict__ q8, float* __restrict__ output,
            unsigned long long offset, int audit) {
    const int ng = *count;
    if (ng <= 0 || static_cast<int>(blockIdx.y) >= ng) return;
    __shared__ unsigned blocks[rows * row_words];
    __shared__ unsigned acts[tile * act_words];
    const int lane = threadIdx.x & 15;
    const int local = threadIdx.x >> 4;
    const int row = blockIdx.x * rows + local;
    const int chunk = lane & 7;
    const unsigned shift = (lane >> 3) * 16;
    for (int g = blockIdx.y; g < ng; g += gridDim.y) {
        const int begin = starts[g], end = starts[g + 1];
        if (begin >= end) continue;
        if (g != blockIdx.y) __syncthreads();
        // Each Qwen4 blob and its gate/up prefix are at least word-aligned.
        const auto* src = reinterpret_cast<const unsigned*>(groups[g] + offset)
                        + blockIdx.x * rows * row_words;
        for (int i = threadIdx.x; i < rows * row_words; i += MLX_THREADS)
            blocks[i] = src[i];
        stage(q8 + begin * act_words, acts, end - begin);
        __syncthreads();

        const unsigned* mask = blocks + local * row_words + (lane >> 3) * 27;
        const unsigned* packed = mask + 8 + 8 * (chunk >> 2);
        const Byte* b = reinterpret_cast<const Byte*>(mask) + (lane >> 3) * 2;
        int weights[8];
#pragma unroll
        for (int i = 0; i < 8; ++i) {
            unsigned low = (word(packed + i, shift) >> (2 * (chunk & 3))) & 0x03030303u;
            unsigned high = (word(mask + i, shift) >> chunk) & 0x01010101u;
            weights[i] = static_cast<int>(((low | (high << 2) | 0x80808080u) - 0x04040404u) ^ 0x80808080u);
        }
        const int s0 = scale(b + 96, 2 * chunk);
        const int s1 = scale(b + 96, 2 * chunk + 1);
        const float d = half_value(*reinterpret_cast<const unsigned short*>(b + 108));
        for (int e = begin; e < end; ++e) {
            const int entry = (e - begin) % tile;
            if (!entry && e != begin) {
                __syncthreads();
                stage(q8 + e * act_words, acts, end - e);
                __syncthreads();
            }
            const unsigned* x = acts + entry * act_words + lane * 9;
            int sums[2] = {};
#pragma unroll
            for (int k = 0; k < 8; ++k) {
                asm("dp4a.s32.s32 %0, %1, %2, %0;" : "+r"(sums[k >> 2]) : "r"(weights[k]), "r"(x[1 + k]));
            }
            float v = d * half_value(static_cast<unsigned short>(x[0])) * (s0 * sums[0] + s1 * sums[1]);
            v = __fadd_rn(0.f, v);
#pragma unroll
            for (int mask = 8; mask; mask >>= 1)
                v += __shfl_xor_sync(0xffffffffu, v, mask, 16);
            if (lane == 0) {
                float* out = output + destinations[e] * 2048 + row;
                if (audit && (__float_as_uint(*out) != __float_as_uint(v) ||
                              (__float_as_uint(v) & 0x7f800000u) == 0x7f800000u))
                    atomicAdd(mlx_count + 2, 1ULL);
                *out = v;
            }
        }
    }
    // starts is the contiguous prefix sum of all grouped entries. Report
    // exactly once per executed grid, also on CUDA graph replay.
    if (blockIdx.x == 0 && blockIdx.y == 0 && threadIdx.x == 0) {
        const int n = starts[ng] - starts[0];
        if (n > 0) {
            atomicAdd(mlx_count, static_cast<unsigned long long>(n));
            if (audit) atomicAdd(mlx_count + 1, 2048ULL * n);
        }
    }
}
