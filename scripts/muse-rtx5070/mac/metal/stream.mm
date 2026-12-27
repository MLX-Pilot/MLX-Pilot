// macOS arm64. Measure sequential reads with an independently checked block sum.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#import <dispatch/dispatch.h>
#include <arm_neon.h>
#include <sys/sysctl.h>

#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>

namespace {
constexpr unsigned threads = 256;
constexpr unsigned words = 8 * threads * 4;
constexpr unsigned blocks = 16384;
constexpr size_t bytes = size_t(blocks) * words * sizeof(uint32_t);
constexpr int warmups = 3;
constexpr int trials = 15;
using Clock = std::chrono::steady_clock;

void check(bool ok, const char *why) {
    if (!ok) {
        fprintf(stderr, "%s\n", why);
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

void sum_cpu(const uint32_t *in, uint32_t *out, unsigned begin, unsigned end) {
    for (unsigned block = begin; block < end; ++block) {
        const uint32_t *p = in + block * words;
        uint32x4_t a = {}, b = {}, c = {}, d = {};
        for (unsigned j = 0; j < words; j += 16) {
            a += vld1q_u32(p + j);
            b += vld1q_u32(p + j + 4);
            c += vld1q_u32(p + j + 8);
            d += vld1q_u32(p + j + 12);
        }
        out[block] = vaddvq_u32(a + b + c + d);
    }
}

const char *source = R"METAL(
#include <metal_stdlib>
using namespace metal;
kernel void stream(device const uint4 *in [[buffer(0)]],
                   device uint *out [[buffer(1)]],
                   uint block [[threadgroup_position_in_grid]],
                   uint idx [[thread_index_in_threadgroup]],
                   uint lane [[thread_index_in_simdgroup]],
                   uint simd [[simdgroup_index_in_threadgroup]]) {
    threadgroup uint parts[8];
    uint4 sum = 0;
    #pragma unroll
    for (uint j = 0; j < 8; ++j) {
        sum += in[block * 2048u + j * 256u + idx];
    }
    uint partial = simd_sum(sum.x + sum.y + sum.z + sum.w);
    if (lane == 0) parts[simd] = partial;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if (simd == 0) {
        uint result = simd_sum(lane < 8 ? parts[lane] : 0u);
        if (lane == 0) out[block] = result;
    }
}
)METAL";

int run() {
    pressure();
    id<MTLDevice> device = MTLCreateSystemDefaultDevice();
    check(device && device.hasUnifiedMemory, "Requires Apple Silicon");
    NSError *err = nil;
    id<MTLLibrary> lib = [device newLibraryWithSource:[NSString stringWithUTF8String:source]
                                             options:nil error:&err];
    if (!lib) check(false, err.localizedDescription.UTF8String);
    id<MTLComputePipelineState> pipeline =
        [device newComputePipelineStateWithFunction:[lib newFunctionWithName:@"stream"] error:&err];
    if (!pipeline) check(false, err.localizedDescription.UTF8String);
    check(pipeline.threadExecutionWidth == 32 && pipeline.maxTotalThreadsPerThreadgroup >= threads,
          "Unexpected SIMD width or thread limit");
    id<MTLCommandQueue> queue = [device newCommandQueue];
    id<MTLBuffer> input = [device newBufferWithLength:bytes options:MTLResourceStorageModeShared];
    id<MTLBuffer> output = [device newBufferWithLength:blocks * sizeof(uint32_t)
                                               options:MTLResourceStorageModeShared];
    check(queue && input && output, "Metal allocation failed");
    auto *in = static_cast<uint32_t *>(input.contents);
    auto *out = static_cast<uint32_t *>(output.contents);
    std::vector<uint32_t> expected(blocks);
    // Max per block is 8192 * 131071. Exact even in 32-bit unsigned arithmetic.
    uint32_t seed = 42;
    for (unsigned b = 0; b < blocks; ++b) {
        for (unsigned j = 0; j < words; ++j) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            const uint32_t value = seed >> 15;
            in[b * words + j] = value;
            expected[b] += value;
        }
    }

    const unsigned modes[] = {1, 4, 10, 0};
    for (int r = -warmups; r < trials; ++r) {
        for (unsigned i = 0; i < 4; ++i) @autoreleasepool {
            int before = pressure();
            const unsigned jobs = modes[(i + r + warmups) % 4];
            std::fill(out, out + blocks, UINT32_MAX);
            id<MTLCommandBuffer> cb = nil;
            if (jobs == 0) {
                cb = [queue commandBuffer];
                id<MTLComputeCommandEncoder> enc = [cb computeCommandEncoder];
                [enc setComputePipelineState:pipeline];
                [enc setBuffer:input offset:0 atIndex:0];
                [enc setBuffer:output offset:0 atIndex:1];
                [enc dispatchThreadgroups:MTLSizeMake(blocks, 1, 1)
                    threadsPerThreadgroup:MTLSizeMake(threads, 1, 1)];
                [enc endEncoding];
            }
            const auto start = Clock::now();
            if (jobs == 0) {
                [cb commit];
                [cb waitUntilCompleted];
            } else if (jobs == 1) {
                sum_cpu(in, out, 0, blocks);
            } else {
                dispatch_apply(jobs, dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0),
                               ^(size_t k) {
                    sum_cpu(in, out, k * blocks / jobs, (k + 1) * blocks / jobs);
                });
            }
            const double wall = std::chrono::duration<double>(Clock::now() - start).count();
            const int after = pressure();
            check(!cb || cb.status == MTLCommandBufferStatusCompleted, "GPU execution failed");
            const double gpu = cb ? cb.GPUEndTime - cb.GPUStartTime : 0;
            check(wall > 0 && (!cb || gpu > 0), "Clock unavailable");
            check(std::equal(expected.begin(), expected.end(), out), "Incorrect reduction");
            if (r < 0) continue;
            printf("{\"run\":%d,\"order\":%u,\"jobs\":%u,\"backend\":\"%s\","
                   "\"input_bytes\":%zu,\"checked_blocks\":%u,\"wall_s\":%.9f,\"gpu_s\":",
                   r + 1, i + 1, jobs, jobs ? "neon" : "metal", bytes, blocks, wall);
            if (cb) printf("%.9f", gpu);
            else printf("null");
            printf(",\"pressure_before\":%d,\"pressure_after\":%d}\n", before, after);
        }
    }
    return 0;
}
}  // namespace

int main() {
    @autoreleasepool { return run(); }
}
