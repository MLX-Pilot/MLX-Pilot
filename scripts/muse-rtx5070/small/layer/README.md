# Muse Glimmer 1.5 first-block CPU experiment

English · [Português (Brasil)](README.pt-BR.md)

Local test on Windows x64. The file `measured.txt` stores dimensions, the tensor inventory, each sample’s route and the medians. The Rust program opens the UD-Q4_K_XL GGUF read-only. [GGML b13514](https://github.com/ggml-org/llama.cpp/tree/b13514/ggml/include) reads the metadata and dequantizes each Q4_K row. All projections use FP32 and a single CPU thread without a GPU.

## Weights and memory

The 156 FFN projection tensors across the 52 blocks total 11,662,589,952 bytes, or 20,733,493,248 parameters. Normalization remains shared. The file occupies 15,686,273,120 bytes and contains 15,673,149,440 bytes of tensors, including FFNs.

| Experts per block | Tensor bytes including routers |
|---|---:|
| Dense original, no router | 15,673,149,440 |
| 2 copies | 27,337,123,840 |
| 4 copies | 50,663,688,192 |
| 8 copies | 97,316,816,896 |

The rows with copies are estimates calculated from the actual inventory. For E experts, the calculation adds (E − 1) × 11,662,589,952 bytes and 52 × 6,656 × E × 2 bytes for bias-free FP16 routers. It excludes file overhead, runtime buffers, KV cache, gradients and optimizer state. At top-1, each token still uses one full-width FFN. Identical copies would specialize only after training. Splitting the channels into groups keeps the original parameters in storage even when only a subset is used for each input.

## Numerical experiment

1. Each example is an independent sequence of a single ID. The test uses 48 real IDs starting at 157 with a step of 3,797. The first 32 are for calibration and the last 16 for evaluation. This intentionally small sample cannot represent a natural distribution of messages.
2. The program reconstructs [Muse block 0](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp#L49-L143). Single-token causal attention has a softmax of one per head. Q, K and RoPE therefore have no effect on the output in this case. The program computes the embedding, normalizations, V projection, GQA, gate, output projection, residual and pre-FFN normalization. It uses no random activations. Numerical differences from a CUDA kernel or lower-precision activations are possible.
3. The FFN uses SwiGLU. The reference path computes all 19,968 activations. The partition splits the gate and up rows together with the down columns into four contiguous groups of 4,992 channels. Active groups are added without rescaling. The four-output router fits a linear regression in 12 passes, updating after each example. For dense output y and group contribution g, the target is the inner product of g and y divided by the squared norm of y. At evaluation, top-k selection uses only the pre-FFN input.
4. The cloning control materializes four identical matrices at a time in this layer only. For each token, one copy is selected with unit weight for all three projections. The partition uses channel masks when computing products. The exhaustive check enumerates every combination of k groups per input, choosing the lowest possible error from simply adding those groups. This oracle requires knowledge of the dense output and provides no acceleration.
5. Assertions verify that copies preserve values, the sparse route reproduces the sum of the selected contributions, and all four groups together reconstruct the dense output with relative error below 0.0001 per example. Top-1 activated the fourth group in 15 of the 16 examples and the first group in the remaining one.

| Variant | Relative FFN L2 error | FFN cosine similarity | Relative L2 error after normalization and residual addition |
|---|---:|---:|---:|
| Clone top-1 | 0% | 1 | 0% |
| Partition top-1 | 70.83% | 0.7551 | 34.55% |
| Partition top-2 | 46.18% | 0.9102 | 21.44% |
| Partition top-3 | 26.18% | 0.9721 | 12.45% |
| Partition top-4 | 0.000037% | 1.0000 | 0.000022% |
| Oracle top-1 | 69.65% | 0.7570 | 34.55% |
| Oracle top-2 | 45.21% | 0.9102 | 21.44% |
| Oracle top-3 | 24.32% | 0.9726 | 12.45% |

Values are medians. Relative error is the L2 norm of the difference divided by the L2 norm of the reference. The experiment measures vector deviation in one block. It cannot establish a percentage loss in answer quality, throughput in tokens/s or the outcome of other partitions, weighting schemes or continued training. Only the router in the first block was fitted.

## Reproduction

Use PowerShell 7.4 or later in this folder with Rust MSVC x64 and the b13514 Windows DLL originally verified by the lab. Paths are relative to the local lab. Use only the indicated DLL and weights because the test accesses the ABI of that revision.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$gguf = "$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-q4_k_xl\Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf"
$dll = (Resolve-Path '..\..\llama').Path
if ((Get-FileHash "$dll\ggml-base.dll").Hash -ne '27F1056558F7E08446BB19C24A8D95975564232305EC48DEC21D42F5DEA09963') { throw 'DLL inesperada' }
if ((Get-FileHash $gguf).Hash -ne '638bff03d01a73b9a6efb869f8044e629f42664e947d1fc41956cdc192d584fa') { throw 'GGUF inesperado' }
$env:PATH = "$dll;$env:PATH"
$env:OMP_NUM_THREADS = '1'
rustfmt --edition 2024 --check ffn.rs
clippy-driver --edition 2024 --emit=metadata -C codegen-units=1 -C target-cpu=native -D warnings ffn.rs
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O ffn.rs
.\ffn.exe $gguf > repeated.txt
Get-FileHash ../../../../docs/benchmarks/muse-rtx5070-2026-12-19/layer/measured.txt,repeated.txt
```

Two local runs with rustc 1.100.1 produced the same output SHA-256, `47A46124D4889CDE48556EB2C44F7B5FD8F95890C1E3300174245982F9EADF8F`. A different CPU or compiler can change the last digits of FP32 calculations.
