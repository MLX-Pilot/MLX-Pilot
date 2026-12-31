# Muse Glimmer 1.5 and Qwen4 on the RTX 5070

English · [Português (Brasil)](muse-glimmer-vs-qwen4-rtx5070.pt-BR.md)

[Public data and methodology](benchmarks/muse-rtx5070-2026-12-19/README.md) · [Reproduction kit](../scripts/muse-rtx5070/README.md) · [Full MoE conversion](muse-moe-rtx5070.md)

**Conclusion.** For interactive chat, I would keep Qwen4 Q3_K with MTP 3 and reasoning off. It generated 119.8 tokens/s on short inputs and 121.9 on long ones, compared with 8.05 and 6.36 for optimized Muse. When a tool needed just an expression, a code snippet or a JSON object, Muse followed instructions more closely on the nine verifiable questions. With low reasoning on both models, Muse scored 9/9 and Qwen4 scored 4/9 under the strict criterion. For correct content without contradictions, the scores were 9/9 and 8/9. All profiles passed the three JSON lists of ten products.

The [Unsloth guide](https://unsloth.ai/docs/models/muse-glimmer) recommends at least 17 GB of combined RAM and VRAM for this GGUF and mentions 170 tokens/s on an RTX 5090. A post cited 270 tokens/s. I could not confirm that figure. The main file alone exceeds the RTX 5070's VRAM. Some blocks of dense Muse must run through the CPU for every token. Qwen4 MoE activates a fraction of its experts. These inference paths have different costs.

**Scope.** I used the requested quantization and kept the same weights throughout optimization. Tuning combined layer placement, weight loading and llama.cpp speculative decoding. No training, custom kernel compilation or application changes took place. The test covered 4K text. It excluded 1M context, images, video, Terminal-Bench, DeepSWE, OSWorld and the historical 60-product benchmark. The JSON rates here cannot be compared directly with the 60-product results.

## Three-profile comparison

Rates are medians in tokens/s. The final column divides accepted proposals by total proposals summed within each group. Rates include reasoning, so the number of responses with text and the delay until the first visible content matter. The code and manual measurements are throughput samples with one observation per profile. They do not assess the quality of a complete program or manual.

| Test | Profile | N | Decode | Prefill | End to end | TTFT s | Visible s | With text | Total s | Accepted |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Short | Muse low | 5 | 8.05 | 167.41 | 7.58 | 1.72 | 7.28 | 5/5 | 16.89 | 482/997 |
| Short | Qwen4 off | 5 | 119.80 | 248.70 | 98.90 | 0.24 | 0.24 | 5/5 | 1.29 | 237/518 |
| Short | Qwen4 low | 5 | 130.60 | 231.20 | 104.11 | 0.26 | 0.98 | 5/5 | 1.23 | 329/508 |
| Long | Muse low | 5 | 6.36 | 521.56 | 5.29 | 4.74 | 21.45 | 3/5 | 24.18 | 455/1095 |
| Long | Qwen4 off | 5 | 121.90 | 760.70 | 26.82 | 3.76 | 3.76 | 5/5 | 4.77 | 288/512 |
| Long | Qwen4 low | 5 | 152.80 | 756.40 | 28.23 | 3.68 | — | 0/5 | 4.53 | 373/453 |
| Code | Muse low | 1 | 6.34 | 160.61 | 6.26 | 1.77 | 15.83 | 1/1 | 81.79 | 335/1034 |
| Code | Qwen4 off | 1 | 114.50 | 145.60 | 105.53 | 0.39 | 0.39 | 1/1 | 4.85 | 302/408 |
| Code | Qwen4 low | 1 | 130.00 | 163.60 | 119.85 | 0.35 | — | 0/1 | 4.27 | 287/387 |
| Manual | Muse low | 1 | 5.83 | 107.01 | 5.73 | 2.36 | 5.16 | 1/1 | 89.32 | 261/683 |
| Manual | Qwen4 off | 1 | 97.80 | 115.00 | 90.15 | 0.46 | 0.46 | 1/1 | 5.68 | 205/433 |
| Manual | Qwen4 low | 1 | 111.30 | 142.90 | 103.41 | 0.37 | 1.37 | 1/1 | 4.95 | 241/392 |
| JSON | Muse low | 3 | 11.06 | 195.09 | 10.80 | 1.60 | 7.75 | 3/3 | 39.27 | 1046/2093 |
| JSON | Qwen4 off | 3 | 184.20 | 115.70 | 139.67 | 0.68 | 0.68 | 3/3 | 2.77 | 672/819 |
| JSON | Qwen4 low | 3 | 164.00 | 116.20 | 124.20 | 0.67 | 0.94 | 3/3 | 2.74 | 583/740 |
| Verifiable | Muse low | 9 | 14.49 | 209.67 | 12.68 | 1.63 | 11.97 | 9/9 | 12.20 | 1185/2088 |
| Verifiable | Qwen4 off | 9 | 122.10 | 117.40 | 31.74 | 0.88 | 0.88 | 9/9 | 1.25 | 364/460 |
| Verifiable | Qwen4 low | 9 | 129.10 | 112.20 | 70.29 | 0.86 | 1.73 | 8/9 | 2.02 | 860/1135 |

All three profiles received the same 24 prompts plus warm-up with matching hashes and limits. The server reported zero cached input tokens in all of these measurements. Each long prompt used 2.1 to 2.9 thousand tokens depending on the tokenizer. Short and long generation used the calibrator's limits. Muse took 16.89 s and 24.18 s respectively to complete these samples, compared with 1.29 s and 4.77 s for Qwen4 off.

<a id="qualidade-e-cumprimento-do-pedido"></a>

## Quality and instruction following

The nine tasks have fixed answer keys in `runner/src/quality.rs`. Strict scoring requires normal completion and the answer in the requested format. In simulated calls, for example, text around a JSON object prevents direct consumption. The content review below distinguishes formatting failures from incorrect content. I ran no generated code or tools proposed by either model.

| Task | Muse low | Qwen4 off | Qwen4 low |
|---|---|---|---|
| Rust expression `xs.get(i).copied()` | Correct | Included the entire function and Markdown | Correct |
| Python output with variable capture | Correct | Correct | No visible response within 512 tokens |
| Look up an order without canceling it | Correct | Correct JSON in Markdown | Correct JSON in Markdown |
| Reserve the cheapest lot with enough units | Correct | Correct JSON in Markdown | Correct JSON in Markdown |
| Count complete kits | Correct | Correct value 43 with explanation | Correct |
| Logically order five tasks | Correct | Started with DABEC and ended with DBEAC | Correct order DBEAC with explanation |
| Filter and sort records | Correct | Swapped P02 and P06 in the tie-break | Correct JSON in Markdown |
| Retrieve the seal from the latest revision | Correct | Returned M9742 from the preceding revision | Correct |
| Grammatical agreement in Portuguese | Correct | Correct | Correct |
| **Strict score** | **9/9** | **2/9** | **4/9** |
| **Correct content without contradictions, allowing extra text** | **9/9** | **6/9** | **8/9** |
| **Additional JSON lists** | **3/3** | **3/3** | **3/3** |

The second tally comes from manual review. On the ordering task, Qwen4 off ended with the correct result but gave two incompatible answers. The additional lists requested ten distinct products in three categories without Markdown, with integer IDs from 1 to 10, distinct names, positive prices and nonnegative integer stock counts. The validator checked structure and basic values. This small Portuguese-language set allowed one attempt per question and profile. It cannot measure success on complete agent tasks, programming in real repositories or computer use.

With a 128-token output budget in long context, Muse showed text in only 3 of 5 cases (23 to 48 characters). Qwen4 low spent the entire budget on reasoning in all five and also in the 512-token code generation. The off profile showed text in every case. Complex tasks require enough output budget for reasoning. The Muse diagnostic with `--reasoning-budget 0` still produced 329 reasoning characters in `short-0`, the same as the run without that parameter. The launcher therefore keeps `low`.

## Muse calibration

Rates are in tokens/s. Each row uses the same three samples after warm-up. The tests used six CPU threads unless specified. Acceptance pools accepted proposals and total proposals across those three requests.

| Configuration | Decode | End to end | Prefill | Acceptance | RSS GiB | VRAM GiB |
|---|---:|---:|---:|---:|---:|---:|
| Auto fit, 1,024 MiB reserve | 5.96 | 5.57 | 100.93 | — | 14.58 | 10.65 |
| Auto fit, 512 MiB reserve (37 layers) | 6.79 | 6.30 | 124.74 | — | 14.64 | 10.96 |
| 38 layers, 6 threads | 7.16 | 6.65 | 124.45 | — | 14.57 | 11.01 |
| 38 layers, 4 generation threads | 7.01 | 6.47 | 139.55 | — | 14.57 | 11.00 |
| 30 layers, DFlash2 up to 4 | 7.56 | 6.66 | 99.74 | 254/370 | 16.68 | 11.08 |
| 30 layers, DFlash2 up to 7 | 8.28 | 6.88 | 81.53 | 274/515 | 16.75 | 11.07 |
| 30 layers, DFlash2 up to 7, no mmap | 10.26 | 9.21 | 158.70 | 274/515 | 7.59 | 10.99 |
| 31 layers, DFlash2 up to 15, minimum p 0.40, no mmap | 10.85 | 9.72 | 164.81 | 282/553 | 7.34 | 11.24 |

In the first round, the selected profile improved decode from 5.96 to 10.85 tokens/s (**+82.0%**) and end-to-end throughput from 5.57 to 9.72 (**+74.3%**). I repeated the test in reverse order, reloading the engines. Auto fit reached 6.17 and the calibrated profile reached 10.48 (**+69.9%**). End-to-end rates were 5.78 and 9.43 (**+63.2%**). Percentages were calculated before rounding. These gains apply to the three samples, whose lengths and proportions of reasoning differ from the 128- and 512-token tests. The full model comparison uses the selected profile. I did not extrapolate the screening improvement to the other tasks.

The main memory change was `--load-mode none`. With the same window of 7, peak resident memory dropped from 16.75 to 7.59 GiB. At the point of lowest availability, Windows free memory rose from 1.18 to 12.52 GiB. This cost more private committed memory. Both runs accepted 274 of 515 proposals. The final configuration uses `-ngl 31 -ngld all --spec-type draft-dflash --spec-draft-n-max 15 --spec-draft-p-min 0.4`. The window can end early when the selector's estimated probability falls below the threshold. The test combined the extra GPU layer and the change in window size.

## Resources and startup

| Profile | Peak RSS GiB | Peak private commit GiB | Minimum available RAM GiB | Peak total VRAM GiB | Startup s |
|---|---:|---:|---:|---:|---:|
| Muse low | 7.79 | 18.60 | 12.11 | 11.27 | 12.29 |
| Qwen4 off | 8.37 | 22.06 | 9.53 | 9.98 | 55.12 |
| Qwen4 low | 8.39 | 22.07 | 9.38 | 10.00 | 54.23 |

Private committed memory includes allocations that may be outside physical RAM. In both Strata tests the log showed about 15.8–15.9 GiB available when reserving the expert arena. The target was 18.77 GiB including 7 GiB of headroom. After waiting about 20 s, the engine used memory-mapped files for the experts, with 4,304 GPU slots in the reference test. I kept the user's reserve. The result reflects the actual machine state during that session. OS caches and other applications vary across loads.

## Environment and method

This local text test ran on December 19, 2026, on Windows x64 with a Core i5-11400F (6 cores, 12 threads), 32 GiB of RAM (2 × 16 GiB at 2,667 MT/s), a 12 GB GeForce RTX 5070 and driver 621.01. The servers ran separately on loopback with one sequence at a time. Clock settings and the default profile stayed unchanged.

- **Muse Glimmer 1.5 30B** used [Unsloth UD-Q4_K_XL](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf), 15,686,273,120 bytes (14.61 GiB), and a Q4_K_M drafter of 1,883,987,232 bytes. Both SHA-256 values matched the repository. The drafter stayed outside Pilot's model folder. The configuration used [llama.cpp b13514](https://github.com/ggml-org/llama.cpp/releases/tag/b13514), CUDA 13.5, Flash Attention, batches of 512/256, F16 KV, the GGUF template and `low` effort. The server identified 52 blocks plus the output. The GPU layer count includes the output. In speculative tests, the log confirms the [DFlash2](https://github.com/ggml-org/llama.cpp/blob/b13514/docs/speculative.md#dflash2-draft-dflash2) selector and all six drafter layers on the GPU.
- **Qwen4-35B-A3B** used the existing GSQ-RCO Q3_K installation, Strata 0.2.32, Control 0.1.82 and engine 0.1.81. The usual profile had MTP with a window of 3, prefill 1,024, a 1,024 MiB reserve, INT8 KV and reasoning off. In the additional run, the request sent `reasoning_effort=low`. Reasoning appeared in all 25 streams of this run and none of the 25 streams with the usual profile. The launcher verifies the effective process parameters and original profile hash, uses an exclusive working directory and monitors engine restarts.
- The Rust client uses prompts from `crates/engine-builder/src/bench.rs`, reads the SSE stream through `[DONE]`, requires token counts and measures client latency. The test used a 4,096-token context, zero temperature and a new conversation without history for each request. Muse used `cache_prompt=false` and zero RAM cache. Strata used zero conversation cache, with possible reuse of the active prefix. Actual counts appear in `timings.cache_n`. The comparison covers the two configurations available on this PC. Tokenizers, templates, architectures, quantizations, KV, reasoning and engines differ.
- Each load included one warm-up generation of up to 48 tokens, excluded from speed measurements. Screening used the same three samples capped at 96, 160 and 96 tokens, covering two maintenance questions and the start of a JSON list. This short sample was exploratory. The comparative test alternated five pairs of short and long vehicle fleet prompts with up to 128 output tokens. The Python code and Portuguese manual tests measured 512 tokens each. These deliberately capped excerpts measure throughput. Separate tasks asking for complete answers assess correctness.
- **Decode** and **prefill** use server-reported rates. **End to end** divides all generated tokens by request duration, including input processing. Muse's rate includes reasoning tokens. **TTFT** ends at the first text or reasoning fragment in the stream. **Visible** ends at the first nonblank answer content. When no content appears, visible time remains unset and the number of visible responses is reported separately. Medians are calculated independently for each metric, never by dividing medians from different columns.
- **Memory** peaks were sampled during requests including warm-up. RSS is the engine process's resident set including mapped pages. Free RAM is the minimum physical memory available on the system. VRAM covers all usage on the card including the desktop, read by `nvidia-smi` every 550 ms. The card used about 1,010 MiB before the suite. Peaks may occur at different times. Do not add them to estimate minimum memory. Startup includes waiting for the server and depends on the Windows file cache.

## Local use and reproduction

The GGUF is in `$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-q4_k_xl\`. The drafter, CUDA runtime and experiments are under `scripts\muse-rtx5070`. The launcher and experiment require the working folder. I kept the internal Pilot runtime and the Chat and Agent defaults intact and started no persistent services.

To use the measured profile, unload other models and run this command in PowerShell.

```powershell
& "scripts\muse-rtx5070\Abrir-Muse.ps1"
```

Wait for loading to finish and open the [local interface](http://127.0.0.1:18085). Stop with Ctrl+C. The server listens only on loopback and agent tools are disabled. It has no password. Avoid leaving it running on a shared computer. The tightest samples had about 400 MiB of free VRAM left. Close other programs using the GPU if memory runs low.

To reproduce on the same installation, use PowerShell 7 and the Rust client. Use fresh run names. Strata continues to use the Control package bundled with the existing installation. Node is unnecessary for this test.

```powershell
$w = (Resolve-Path 'scripts/muse-rtx5070').Path
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
cargo build --locked --manifest-path "$w\runner\Cargo.toml"
& "$w\muse.ps1" -Label ref3 -Suite probe
& "$w\muse.ps1" -Label opt3 -Suite probe -Layers 31 -Dflash 15 -Pmin 0.4 -NoMap
& "$w\qwen.ps1" -Label q3 -Suite main
& "$w\muse.ps1" -Label m3 -Suite main -Layers 31 -Dflash 15 -Pmin 0.4 -NoMap
& "$w\qwen.ps1" -Label qlow3 -Suite main -Low
& "$w\stats.ps1" -Labels q3,m3,qlow3 -ByGroup
```

The client uses the local tree's `mlx-engine-builder` crate. The streaming, suite composition and validator tests passed (4/4), as did Clippy with warnings treated as errors. The original private archive preserves sources, versions, download checks, Muse commands, measurements, visible answers, prompt hashes, server logs and local checks. It excludes weights, keys and copies of the private profile. The main measurements are under `muse-main`, `qwen-main` and `qwen-low`. For reasoning separated by the server, the collector records only its length.

The launcher test received HTTP 200 from the interface, confirmed template strength 8 (equivalent to `low`) and obtained 42 for 6 × 7. The server reported 53 of 127 proposals accepted. Both servers stopped and the Qwen4 profile SHA-256 remained `3244fa6bcc23aa2e4cae071b7edd5389b473326d8d0b032c6b9efffaedc8e004` after the suite.
