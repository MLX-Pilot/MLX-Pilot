# MLX Pilot CUDA variant

<a id="variante-cuda-do-mlx-pilot"></a>

[Português (Brasil)](README.pt-BR.md)

This component is optional. The official daemon and the user’s Strata installation remain separate. Distribution builds use MSVC and CUDA. Normal kernel compilation uses Rust code, NVRTC and local kit libraries with no need for Node.js, nvcc or MSVC on the target machine.

<a id="reproduzir-o-kit-x64"></a>

## Reproduce the x64 kit

Use PowerShell 7 in a Visual Studio 2022 x64 developer shell. Validated versions include MSVC 14.44, CMake 4.2.3, Ninja 1.13.2 and CUDA 13.0.2. The tools must be on PATH. Set CUDA_PATH to the toolkit with nvcc 13.0.88, nvvm, crt, cccl, cudart, NVRTC and cuBLAS. Use the [NVIDIA redistributables](https://developer.download.nvidia.com/compute/cuda/redist/redistrib_13.0.2.json) to verify versions and SHA-256 hashes.

Start in the directory containing this README and open a new temporary directory outside any Git repository. Set STRATA_COMPONENT to the authenticated local directory of the official q4_lite 0.1.89 Windows x64 cuda13 component. The kit uses the two cuBLAS DLLs and 128-row verification window size from this component. The official BUILD.json identifies revision eeafb7efee3c. The kit compiles the code from [tag v0.2.37](https://github.com/Niko1221/Strata/tree/7c98495a367b22cd968bb46f0a474058dbaf377b) with the local patch for sm_120. The tar archive checksum was computed with Git 2.52.0 for Windows and LF line endings.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$native = (Get-Location).Path
$base = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("pilot-kit-" + [guid]::NewGuid()))
Set-Location $base.FullName
$component = Get-Content "$env:STRATA_COMPONENT\BUILD.json" -Raw | ConvertFrom-Json
if ($component.version -ne '0.1.89' -or $component.commit -ne 'eeafb7efee3c' -or $component.cuda -ne '13.0' -or $component.verify_max_t -ne 128) { throw "Unexpected component" }
$rev = "7c98495a367b22cd968bb46f0a474058dbaf377b"
git clone --bare --depth 1 --branch v0.2.37 https://github.com/Niko1221/Strata.git upstream.git
if ((git -C upstream.git rev-parse HEAD) -ne $rev) { throw "Strata tag changed" }
git -C upstream.git -c core.autocrlf=false archive -o "$($base.FullName)\source.tar" $rev -- engine LICENSE
if ((Get-FileHash .\source.tar).Hash -ne "A13F7B00CC702E2EB874DD04BA904FD86B2551C12D197012D98C31E0C0EFF8B3") { throw "Source archive differs from the audited revision" }
New-Item -ItemType Directory -Path source,kit,kit\licenses
tar -xf source.tar -C source
git -C source -c core.autocrlf=false apply --check "$native\strata.patch"
git -C source -c core.autocrlf=false apply "$native\strata.patch"
# Inside another repository, git apply can skip all three files and still report success.
if (!(Select-String -Quiet -SimpleMatch 'mlx_pilot::load()' source\engine\src\program\generate.cpp) -or
    !(Select-String -Quiet -SimpleMatch 'mlx_pilot::down(' source\engine\src\kernels\cuda\iq_kernels.cu) -or
    !(Select-String -Quiet -SimpleMatch 'MLX_PILOT_Q3' source\engine\cmake\strata_gpu_engine.cmake)) { throw "Missing or incomplete MLX Pilot patch" }
Copy-Item "$native\mlx_pilot.hpp" source\engine\include\strata\kernels
Copy-Item "$native\mlx_pilot.cpp" source\engine\src\kernels
cmake -S source\engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_CUDA_ARCHITECTURES=120-real -DSTRATA_GEOMETRY=q4_lite -DSTRATA_ENABLE_CUDA=ON -DSTRATA_NATIVE_EXPERTS=ON -DSTRATA_BUILD_TESTS=OFF -DSTRATA_PORTABLE=ON -DSTRATA_Q6K_EXPERTS=ON "-DCUDAToolkit_ROOT=$env:CUDA_PATH" -DCMAKE_CUDA_RUNTIME_LIBRARY=Shared -DSTRATA_WINDOW_MAX_T=128
cmake --build build --target strata -j 6
Copy-Item build\strata.exe kit
foreach ($name in 'cudart64_13.dll','nvrtc64_130_0.dll','nvrtc-builtins64_130.dll') {
    Copy-Item -LiteralPath "$env:CUDA_PATH\bin\x64\$name" -Destination kit
}
foreach ($name in 'cublas64_13.dll','cublasLt64_13.dll') {
    Copy-Item -LiteralPath "$env:STRATA_COMPONENT\$name" -Destination kit
}
Copy-Item "$env:STRATA_COMPONENT\licenses\*.txt" kit\licenses
Copy-Item source\LICENSE kit\licenses\Strata-MIT.txt
$env:MLX_ENGINE_KIT = (Resolve-Path .\kit).Path
if ((.\kit\strata.exe --version) -ne 'strata 0.1.89') { throw "Incorrect executor version" }
if ((.\kit\strata.exe --geometry) -ne 'q4_lite') { throw "Incorrect geometry" }
```

Keep the license files for the cuda_cudart, cuda_nvrtc and libcublas redistributables in kit\licenses as well. Review the terms for each version before distribution. When you build the application in the same shell, build.rs requires the version compatibility marker in the executor and pins hashes of the kit defined by MLX_ENGINE_KIT. The marker prevents accidentally packaging the old kit. Verifying provenance depends on reviewing the sources and build toolchain. MSVC linking can include machine-specific data, so recalculate hashes for every distribution.

<a id="operação-e-prova-de-uso"></a>

## Operation and proof of use

The module is bound to the session before CUDA graph capture. Leaving MLX_PILOT_CUBIN unset preserves normal dispatch. Explicit selection requires the absolute local path to a CUDA binary validated by the caller. The loader checks the header, architecture, ABI and symbols, and exits with an error on a mismatch. The caller must restrict the module to authenticated content from the local build and protect it against substitution during loading. Never point to a file received from a third party.

Specialization covers the Q3_K down projection with a 220-byte row, 512 Q8_1 inputs, 2,048 FP32 outputs and no additional transformation. There are two dispatch points in `native_expert_grouped`, one for mode 8 enabled on sm_120 and one for the CUDA path used when the grid strides over groups. The audit selects the matching reference for each path. Each half-warp reads two Q3_K blocks per row, reuses weights across group inputs and retains the reference implementation’s reduction order. The rest of the graph uses the same engine.

The two variants set MLX_THREADS to 128 or 256. Rust passes the q3_down.cu source to NVRTC with `--gpu-architecture=sm_120 --std=c++17 -DMLX_THREADS=128` or `256`. On Windows, load nvrtc-builtins64_130.dll before nvrtc64_130_0.dll. The CUBIN exposes the symbols mlx_q3_down, mlx_abi and mlx_count. With MLX_PILOT_AUDIT=1 the engine first writes the native reference in the same stream and compares each element bit by bit before replacing it. A mismatch or nonfinite value fails the run.

The `[mlx-engine]` prefix identifies logs on stderr. The cumulative `down` counter sums expert inputs actually processed on the GPU, including graph replays. `audited` counts compared FP32 elements. `mismatches` records discrepancies. During the audit, require `audited == 2048 × down`. In both modes, require a positive `down` delta and zero discrepancies. A load log line alone cannot prove execution.

<a id="teste-unitário-na-gpu"></a>

## GPU unit test

After generating each local CUBIN, compile test_q3.cpp and mlx_pilot.cpp in the x64 developer shell with the same toolkit. Use the temporary root above as your working directory. Set MLX_PILOT_CUBIN to one of the two modules generated by the builder itself and repeat the test for the other.

```powershell
$env:PATH = "$env:MLX_ENGINE_KIT;$env:PATH"
cl /nologo /MT /O2 /std:c++17 /arch:AVX2 /EHsc /Isource\engine\include "/I$env:CUDA_PATH\include" "$native\test_q3.cpp" "$native\mlx_pilot.cpp" /Fe:test_q3.exe /link "/LIBPATH:$env:CUDA_PATH\lib\x64" cuda.lib cudart.lib
$env:MLX_PILOT_AUDIT = '1'
$log = .\test_q3.exe 2>&1
$status = $LASTEXITCODE
$log
if ($status -or -not ($log -match 'down=288 audited=589824 mismatches=0') -or -not ($log -match 'fp64_max_abs=')) { throw 'Q3_K execution or parity failure' }
Remove-Item Env:MLX_PILOT_AUDIT,Env:MLX_PILOT_CUBIN
```

Each module must complete 32 CUDA Graph replays, one per seed, with groups of 1, 0, 2 and 6 inputs. This gives 288 expert inputs and 589,824 FP32 elements per module. The three original inputs per seed remain identical. The group of six crosses the limit of four activations at a time. Vectors exercise zero activations and weights, weights from −4 to +3, integer scales of −32 and +31 and FP16 scales of zero, minimum subnormal, minimum normal, one and the positive and negative finite extremes. Check the integrity of all input buffers and three sentinel rows in the output, including an unused destination.

The scalar CPU reference decodes weights separately and requires bitwise equality with the native FP32 reduction. This requirement implies zero error between the two FP32 results. In parallel, the CPU accumulates the 16 products in FP64 and compares the GPU result against that value per element. The test reports `fp64_max_abs` and `fp64_max_rel_nonzero`, the latter calculated only for nonzero references. Record both measured values for each module.

The additional bound against FP64 is `(g32 + g64) / (1 − g64) × sum of absolute values of the 16 terms`, with `g32 = 5 × 2⁻²⁴ / (1 − 5 × 2⁻²⁴)` and `g64 = 15 × 2⁻⁵³ / (1 − 15 × 2⁻⁵³)`. The product of the two FP16 scales is exact in FP32. Multiplication by the integer sum and the four additions in the FP32 tree allow five roundings per path. The sequential FP64 sum and the sum of magnitudes allow 15 each. This bound accounts for cancellation while preserving the FP32 equality requirement. Any mismatch, nonfinite value or bound violation fails the test.

A relative path, missing file or file other than a CUBIN must fail. This trial measures correctness. End-to-end benchmarking with the actual model is still required.
