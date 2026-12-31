# Muse Glimmer 1.5 on the 12 GB RTX 5070

English · [Português (Brasil)](muse-glimmer-vram-moe-rtx5070.pt-BR.md)

[Public data and methodology](benchmarks/muse-rtx5070-2026-12-19/README.md) · [Reproduction kit](../scripts/muse-rtx5070/README.md) · [Full MoE conversion](muse-moe-rtx5070.md)

**For speed and VRAM headroom, use UD-IQ2_XXS with a 4,096-token context, F16 KV cache and 53/53 layers on CUDA.** I kept the original Q4 for tasks where fidelity comes first and preserved the default Qwen4. The new local launcher runs separately from the application. The profile leaves Chat and Agent behavior unchanged.

## Running on this PC

Unload the other models, run the following command in PowerShell and open [the local interface](http://127.0.0.1:18086) after the model loads. Stop the server with Ctrl+C. It listens on loopback without a password or agent tools.

```powershell
& "scripts\muse-rtx5070\Abrir-Muse-VRAM.ps1"
```

The GGUF is in `$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs`. The launcher uses llama.cpp CUDA b13514 from `scripts/muse-rtx5070/llama`. Keep the local experiment folder. The measured configuration applies to this launcher. Running directly through Pilot’s generic provider may use different options.

## Configuration and GPU evidence

Windows x64, i5-11400F, 32 GiB of RAM, RTX 5070 with 12,227 MiB, driver 621.01. The weights come from [the same Unsloth revision](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf). The [hardware guide](https://unsloth.ai/docs/models/muse-glimmer) lists IQ2_XXS in the 12 GB range. At 13,124,419,872 bytes, the smallest IQ3 in that revision exceeds the card’s total physical memory. At 12,251,578,656 bytes, IQ2_M exceeds the measured free memory even before allocating the KV cache and work buffers. File sizes include metadata. Both IQ2 variants tested use a mix of tensor types.

| File | Bytes | Verified SHA-256 |
|---|---:|---|
| UD-IQ2_XS | 11,508,309,792 | `156983ef904295d7f4d729ea319eb59c305b182d9c58dd7659a256675c2b8909` |
| UD-IQ2_XXS | 10,740,580,128 | `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339` |

The [llama.cpp loader](https://github.com/ggml-org/llama.cpp/blob/b13514/src/llama-model.cpp#L1881-L1883) leaves the input on the CPU by default. I used a [tensor override](https://github.com/ggml-org/llama.cpp/blob/b13514/src/llama-model-loader.cpp#L1288-L1311) to move the input embedding table to the GPU as well. The final configuration uses `--fit off -ngl 53 -ot "^token_embd[.]weight$=CUDA0" --load-mode none -fa on -b 256 -ub 128 -c 4096 -np 1`. I omitted DFlash2 from the IQ2 runs because the Q4 helper alone already used about 1,784 MiB of VRAM.

- The XXS and launcher logs show 53/53 layers, a 10,230.49 MiB model buffer entirely on CUDA0, KV buffers of 52 and 87.75 MiB on CUDA0 and a 43.82 MiB compute buffer on CUDA0. The 0.77 MiB of output and 8.07 MiB of compute buffers on CUDA_Host hold no weights.
- In the Windows samples, the XXS process used 10,587.6 to 10,593.6 MiB of dedicated memory and 88 MiB of shared memory. [WDDM](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/) also counts supporting allocations. There is no evidence of continuous layer transfers with XXS. These samples cannot guarantee that every page stays physically resident at all times as Windows workloads change.
- XS with F16 showed heavy PCIe traffic even with 53/53 layers on the GPU. Median GPU receive throughput was 11,068.5 MB/s over 48 samples during generation. For XXS the median was 3 MB/s over 108 samples, with a maximum of 113 MB/s, according to [nvidia-smi dmon](https://docs.nvidia.com/deploy/nvidia-smi/index.html). The samples cover the entire card over different time windows. This is consistent with memory pressure on XS, but the samples alone cannot identify which allocation crossed PCIe.
- For XS, switching both K and V to Q8_0 and reducing the batch sizes to 128/64 eased pressure on the card. Median receive throughput fell to 3 MB/s with peaks of 4,961 MB/s. I changed both settings together. A download for the other variant ran during part of the XS F16 session. I repeated the final XXS tests without downloads.

## Inference results

Measurements from December 19, 2026 used a single sequence, the same text and limits, zero temperature, `low` for Muse and no prompt caching. The Rust client requires a completed stream, token counts and a finish reason. Each full series has one discarded warmup and 24 measured responses. The compact models ran in isolation. I reloaded XXS through the local launcher with the HTTP interface available. The optimized Q4 with DFlash2 and Qwen4 Q3_K Strata MTP 3 with reasoning disabled are [earlier measurements on this computer](muse-glimmer-vs-qwen4-rtx5070.md). Qwen4 uses a different architecture, tokenizer and reasoning mode.

Generation rates are medians in tokens/s for each scenario. The last column compares XXS in the first test suite with Q4. XS with Q8 KV also uses smaller batches.

| Test | N | Muse Q4 | XS F16 | XS Q8 | XXS F16 | XXS launcher | Qwen4 | XXS/Q4 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Short input | 5 | 8.05 | 27.62 | 44.86 | 47.63 | 47.69 | 119.80 | 5.92× |
| Long input | 5 | 6.36 | 12.99 | 43.44 | 46.30 | 46.33 | 121.90 | 7.28× |
| Code | 1 | 6.34 | 24.61 | 44.70 | 47.38 | 47.40 | 114.50 | 7.47× |
| Portuguese manual | 1 | 5.83 | 24.53 | 44.69 | 47.41 | 47.36 | 97.80 | 8.13× |
| JSON list | 3 | 11.06 | 24.64 | 44.60 | 47.36 | 47.26 | 184.20 | 4.28× |
| Answer key | 9 | 14.49 | 25.86 | 44.55 | 47.23 | 47.27 | 122.10 | 3.26× |

Prompt hashes and output limits match the Q4 suite. All four compact runs passed the nine exact-answer questions and three JSON lists of ten products. Throughput includes all generated tokens, including reasoning. The 128-token cutoff measures performance over a limited window. On long prompts, XS F16 produced visible text in 1/5 responses, XS Q8 in 0/5 and XXS in 2/5 in both runs. The code and Portuguese manual tasks had a 512-token limit and were not scored as complete solutions.

With XXS, median time to visible text on short inputs fell from 7.28 s to 2.01 s. Median duration for the JSON list fell from 39.27 s to 8.29 s. On long inputs, prefill rose from 521.56 to 1,225.58 tokens/s. Total duration per 128-token request was 4.52 s on XXS. Generation time alone excludes some of the time spent reading the prompt.

When I repeated the five long inputs via the launcher with a 512-token limit, all five displayed text. Median generation throughput was 45.83 tokens/s, with 39.61 tokens/s end to end, 4.76 s to visible text and 12.93 s per request. All five reached the 512-token limit. Visible text alone does not prove that the model completed the requested plan.

### Resource use

| Profile | Peak engine RSS (MiB) | Total VRAM in use (MiB) | Minimum free VRAM (MiB) | Peak power (W) | Peak temperature (°C) |
|---|---:|---:|---:|---:|---:|
| Q4 with DFlash2, earlier measurement | 7,979 | 11,544 | 399 | 128.72 | 63.73 |
| XS with KV F16 | 999 | 11,554 | 390 | 183.30 | 70.56 |
| XS with KV Q8 | 862 | 11,536 | 408 | 256.43 | 81.93 |
| XXS with KV F16 | 799 | 10,950 | 994 | 256.68 | 81.91 |
| XXS via launcher | 1,022 | 10,948 | 996 | 257.14 | 82.79 |
| XXS via launcher, 512-token outputs | 1,025 | 10,948 | 996 | 256.60 | 84.27 |

RSS measures physical memory used by the process. VRAM usage, power and temperature are whole-card nvidia-smi samples taken during requests, including warmup. Driver reservations account for the gap between nominal capacity and the sum of used and free memory. Peak power does not measure total energy per response. The 512-token output test ran immediately after the main test, with the card already warm. I left power limits, clocks, cooling and Windows policies unchanged.

## Fidelity relative to Q4

I ran [llama-perplexity from b13514](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/README.md) using Q4 logits as the reference. The corpus alternates 25-line blocks from the Portuguese README and the Rust source in `crates/hardware-fit/src/lib.rs` at Pilot commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1`. I compared eight blocks of 512 tokens. The [divergence calculation](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/perplexity.cpp#L562-L575) uses 255 predictions per block, or 2,040 positions. I kept all three models at 31 layers on CUDA with Flash Attention, F16 KV and 512/128 batch sizes to isolate the effect of the weights from the chat settings.

| Variant | Paired perplexity | Change from Q4 | Mean KL divergence | Top-1 token agreement with Q4 |
|---|---:|---:|---:|---:|
| Q4_K_XL | 5.3628 | Reference | — | — |
| IQ2_XS | 5.4552 | +1.72% | 0.06881 | 88.92% |
| IQ2_XXS | 5.5649 | +3.77% | 0.08159 | 88.68% |

The Q4 row uses the paired reference read from the logits file during comparison. The original pass that wrote the file reported 5.3723. Lower perplexity indicates a higher probability assigned to this corpus. Top-1 agreement measures how often the model repeats Q4’s choice, without assuming Q4 is always correct. The difference between 88.92% and 88.68% is small for this sample. The increase in perplexity and the divergence show that compression affects predictions despite the tie on the questions. The Q4 reference is itself quantized. I did not validate BF16 equivalence, repository agent tasks, images, video or a 1M context.

## What an MoE conversion would do

[Meta’s Muse Glimmer 1.5](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B) is dense. In the [llama.cpp implementation used here](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp#L20-L47), the FFN uses three matrices. The SwiGLU gate controls activations without selecting experts.

The [original sparse upcycling paper](https://arxiv.org/abs/2212.05055) initializes an MoE from dense weights and continues training. There are also [variants with finer-grained experts](https://arxiv.org/abs/2410.07524). [MergeKit](https://github.com/arcee-ai/mergekit/blob/main/docs/moe.md) documents how to combine FFNs from compatible models under shared attention. I found no set of fine-tuned Muse 1.5 experts with a validated router for this runtime. Even with useful specializations, storing every FFN requires memory for all of them. Routing reduces the active subset relative to the full MoE.

### Rust experiment with real weights

The Q4 GGUF inventory revealed 156 FFN projection matrices in 52 blocks. They total 20,733,493,248 parameters and occupy 11,662,589,952 bytes. The table estimates tensor memory with FFNs cloned at the same precision and bias-free FP16 routers. It excludes the KV cache, work buffers and file metadata. I did not create the full files for 2 or 4 experts.

| Configuration | Tensors (GiB) | FFN work per token with top-1 routing |
|---|---:|---|
| Dense Q4 | 14.60 | One FFN |
| Two copies per block | 25.46 | One full FFN and routing |
| Four copies per block | 47.18 | One full FFN and routing |

The numerical test in `scripts/muse-rtx5070/small/layer/ffn.rs` reconstructs the first block from Q4 on the CPU with FP32 projections. It uses 48 independent single-token sequences, 32 to fit the linear router and 16 for evaluation. Identical copies preserved the output. To reduce active work, I split the 19,968 channels into four contiguous groups of 4,992. The router tries to select the groups that contribute most to the output. The test compares the resulting vectors with the dense block. The medians are relative L2 norm errors.

| Route | FFN output error | Error after normalization and residual addition |
|---|---:|---:|
| One of four identical clones | 0% | 0% |
| One of four smaller groups | 70.83% | 34.55% |
| Two groups | 46.18% | 21.44% |
| Three groups | 26.18% | 12.45% |
| Four groups | 0.000037% | 0.000022% |

Both runs produced identical files. With top-1 routing, 15 of 16 samples chose the same group. Even the best pair selected with knowledge of the dense output had a median FFN error of 45.21% for this partition. These numbers measure a single block and cannot quantify loss of chatbot accuracy. Other partitions, such as [activation-based clustering](https://arxiv.org/html/2602.15521v1), require separate calibration and validation. Keeping all four parts resident retains the original weights and adds the router. The experiment produced no trained MoE checkpoint. I left the original weights unchanged.

## Audit and reproduction

The private archive of the original run contains 96 verified entries including the Rust client and block 0 experiment sources, parameters, versions, measurements, filtered logs, corpus, visible responses and checks. It contains no weights or credentials. The files `small/validated.json` and `small/metrics.json` summarize the series. The launcher test verified the command line, health endpoint and HTTP 200 on the interface. The Rust client passed four tests and Clippy with warnings treated as errors. The block 0 experiment has its own instructions in `small/layer/README.md`.

To repeat the XXS suite on the local installation, stop the launcher, use PowerShell 7 and choose a new folder for each run. The script stops the server it starts.

```powershell
$w = (Resolve-Path 'scripts/muse-rtx5070').Path
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
cargo build --locked --manifest-path "$w\runner\Cargo.toml"
& "$w\muse.ps1" -Label xxs-reteste -Quant IQ2_XXS -Suite main -Layers 53 -EmbGPU -NoMap -Batch 256 -Micro 128
& "$w\stats.ps1" -Labels 'small/xxs-reteste' -ByGroup
```

The `small/fidelity.ps1` script requires all three GGUF files and a new `fidelity` output directory. To repeat that experiment, retrieve IQ2_XS from the specified revision, verify the SHA-256 above and place it in `small/weights`. Measurements and logs remain available. IQ2_XS and the temporary logits file were removed after testing. Q4 and its existing helper were preserved.
