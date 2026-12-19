#include "strata/kernels/mlx_pilot.hpp"

#include <cuda.h>
#include <cuda_runtime_api.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <vector>

namespace mlx_pilot {
namespace {
CUmodule module;
CUfunction kernel;
CUdeviceptr counters;
unsigned threads;
int audit;

[[noreturn]] void fail(const char* what, int code = 0) {
    std::fprintf(stderr, "[mlx-engine] failure=%s code=%d\n", what, code);
    std::exit(1);
}

void check(CUresult rc, const char* op) {
    if (rc != CUDA_SUCCESS) fail(op, rc);
}
} // namespace

bool enabled() { return kernel != nullptr; }
bool auditing() { return audit != 0; }

// Load once on the primary device, before CUDA graph capture. The module must
// outlive every replay, including the last one at process shutdown.
void load() {
    const wchar_t* raw = _wgetenv(L"MLX_PILOT_CUBIN");
    if (!raw) return;
    const std::filesystem::path path(raw);
    // Rust canonicalize() returns verbatim drive paths. Keep the prefix for long filenames.
    const wchar_t* drive = path.native().find(L"\\\\?\\") == 0 ? raw + 4 : raw;
    if (!((drive[0] >= L'A' && drive[0] <= L'Z') || (drive[0] >= L'a' && drive[0] <= L'z')) ||
        drive[1] != L':' || (drive[2] != L'\\' && drive[2] != L'/')) fail("local-path");
    std::ifstream file(path, std::ios::binary | std::ios::ate);
    const auto length = file.tellg();
    if (!file || length < 64 || length > 4 * 1024 * 1024) fail("size");
    std::vector<char> bytes(static_cast<size_t>(length));
    if (!file.seekg(0).read(bytes.data(), length) || std::memcmp(bytes.data(), "\177ELF\2\1", 6) ||
        static_cast<unsigned char>(bytes[18]) != 190 || bytes[19] != 0) fail("cubin");
    if (cudaFree(nullptr) != cudaSuccess) fail("context");
    CUdevice device;
    check(cuCtxGetDevice(&device), "device");
    int major, minor;
    check(cuDeviceGetAttribute(&major, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR, device), "major");
    check(cuDeviceGetAttribute(&minor, CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR, device), "minor");
    if (major != 12 || minor != 0) fail("architecture");
    check(cuModuleLoadData(&module, bytes.data()), "load");
    CUdeviceptr descriptor;
    size_t size;
    unsigned abi[2];
    check(cuModuleGetGlobal(&descriptor, &size, module, "mlx_abi"), "descriptor");
    if (size != sizeof(abi)) fail("descriptor-size");
    check(cuMemcpyDtoH(abi, descriptor, size), "read-abi");
    if (abi[0] != 0x51031101 || (abi[1] != 128 && abi[1] != 256)) fail("abi");
    threads = abi[1];
    check(cuModuleGetGlobal(&counters, &size, module, "mlx_count"), "counters");
    if (size != sizeof(unsigned long long) * 3) fail("counter-size");
    check(cuModuleGetFunction(&kernel, module, "mlx_q3_down"), "symbol");
    const char* validation = std::getenv("MLX_PILOT_AUDIT");
    audit = validation && std::strcmp(validation, "1") == 0;
    std::fprintf(stderr, "[mlx-engine] loaded sm=120 threads=%u audit=%d\n", threads, audit);
}

void down(const unsigned long long* groups, const int* starts, const int* group_count,
          const int* destination, const void* activations, float* output,
          unsigned long long offset, unsigned int grid_y, void* stream) {
    void* params[]{&groups, &starts, &group_count, &destination, &activations, &output, &offset, &audit};
    check(cuLaunchKernel(kernel, 2048 * 16 / threads, grid_y, 1, threads, 1, 1, 0,
                         static_cast<CUstream>(stream), params, nullptr), "launch");
}

void report() {
    if (!enabled()) return;
    unsigned long long counts[3];
    check(cuMemcpyDtoH(counts, counters, sizeof(counts)), "read-counts");
    std::fprintf(stderr, "[mlx-engine] down=%llu audited=%llu mismatches=%llu\n",
                 counts[0], counts[1], counts[2]);
    if (counts[2]) fail("parity");
}
} // namespace mlx_pilot
