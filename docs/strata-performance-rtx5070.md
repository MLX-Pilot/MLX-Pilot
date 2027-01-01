# Strata performance in MLX Pilot

[Português (Brasil)](strata-performance-rtx5070.pt-BR.md) · [Independent CUDA prefill benchmark](integration/rtx5070-synthetic.md)

This report covers historical Compact measurements on MLX Pilot 0.1.2. The independent CUDA protocol uses different weights and a different workload. Keep the two series separate.

## Environment and diagnosis

The local system ran Windows x64, NVIDIA driver 621.01, PCIe 4 ×16, Strata `v0.2.29`, Control `0.1.78` and `strata-q4-lite 0.1.77` for CUDA 13. MLX Pilot `0.1.2` used Tauri `2.10.2` and WebView2 `158.0.4370.61`. Control bundled Python `3.12.15`. Qwen4 35B A3B Compact ran with PLE Q4, `int8` KV, one inference slot and vision off. The [upstream benchmark](https://github.com/Niko1221/Strata/releases/tag/v0.2.28) used engine `0.1.75.1` and reported 112 tokens/s for Compact decode and 1,981 tokens/s for prefill on a 16K prompt.

| Machine | Configuration | Coverage in this report |
| --- | --- | --- |
| Windows x64 PC | Core i5-11400F, 32 GB RAM, RTX 5070 12 GB | Measured profile and CUDA inference on the RTX 5070. |
| Mac mini M4 ARM64 | 24 GB unified memory | Upstream documented Metal. No local measurements on this Mac. |

With a game running and Strata loaded, the GPU had about 554 MiB free. The engine log recorded `VirtualLock` error 1455 after pinning 7,168 of the PLE table's 10,986 MiB. The engine read unpinned rows from disk. After the game closed, about 10,296 MiB of VRAM was free before model startup. When the same model loaded again, the engine pinned the entire PLE table in RAM, about 10.7 GiB.

In the direct 4K run, the engine logged 8,346 experts in VRAM (6.73 GiB), 1,894 experts pinned in host memory (1.27 GiB), 2.11 GiB for the trunk and approximately 0.08 GiB of KV across 40 pools. CUDA remained active. This capacity normally requires hybrid placement. The logs quantify residency. WDDM provided no per-process VRAM figure, and the sample did not establish an expert hit rate. Ollama was open with zero models listed or loaded. [Upstream PLE and KV settings](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/QWEN4_35B.md)

## Applied configuration

MLX Pilot previously forced `--mtp off` and `--loop off` for Qwen4. The tested configuration requested `--mtp auto`, kept Control's default for Loop and preferred the existing PLE Q4 file. Control chose the backend and determined whether the drafter fit in memory. This profile used one slot with vision and reasoning off. The interface allowed context selection. MLX Pilot status reported validated context, KV, PLE and drafting choices from the generated profile. The `draft_tokens` and `accepted_draft_tokens` counters depended on request telemetry. DFlash2 was a separate upstream option for compatible NVIDIA devices and stayed outside the comparison. [Pinned release and drafters](https://github.com/Niko1221/Strata/releases/tag/v0.2.29)

Direct run A selected `component:strata-q4-lite/strata-q4-lite`, PLE Q4, `--max-ctx 4096`, `--kv int8`, reasoning off and drafting off, with no MTP sidecar. The effective command in `A-baseline-4096/engine.log` confirmed Windows CUDA 13 binary `0.1.77` and added `--serve --vram-reserve 1536 --ram-reserve-mib 6530`. Control supplied both reserves because run A's `run-profile.json` omitted them. The `ram-budget-0217.done` marker records memory reserve handling. It does not establish that performance calibration ran.

- **Memory reserves.** An explicit VRAM value takes precedence over the WDDM default. For a `.strata` pack on an NVIDIA display GPU using WDDM, Control adds `--vram-reserve 1536` when no value is set. This default does not apply to Metal, Linux, AMD or TCC cards. A positive user-specified host RAM reserve takes priority. Otherwise, on supported engines, the `performance` profile reserves 2,048 MiB and the default `work` profile reserves 20% of physical RAM. [Reserve implementation](https://github.com/Niko1221/Strata/blob/v0.2.29/terminal/strata_control/qwen4_family.py)
- **PLE selection.** An explicit `--ple` takes precedence. On a discrete GPU, automatic selection chooses Q8 only if RAM can hold the table, experts outside VRAM and system reserves. On an integrated GPU, the estimate also includes the memory pool, context and buffers. The Metal path for a `.strata` pack selects Q4 and reads the table from disk. This RTX 5070 run used the existing Q4 file, which fit entirely in RAM after the game closed. [Upstream sizing rules](https://github.com/Niko1221/Strata/blob/v0.2.29/terminal/strata_control/qwen4_fit.py)
- **Tuning and calibration.** `strata launch --tune` accepts `quick`, `thorough` and `skip`. Control reuses saved results for identical settings on the same machine. Use `--retune` for a new measurement. MLX Pilot delegates defaults to Control. Run A recorded neither fresh tuning nor reuse of a measured performance profile. The STRP expert ranking visible in the log has a separate effect from machine calibration. [Tuning guide](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/TERMINAL_LAUNCH.md)

## Metrics and health

- `prompt_tokens`, `completion_tokens`, `total_tokens` and `reasoning_tokens` use Strata's published counts. The client reports `cached_prompt_tokens` separately when available.
- `prompt_tps`, `prefill_duration_ms`, `generation_tps` and `decode_duration_ms` preserve native request timings. The footer displays `generation_tps` as decode speed.
- `time_to_first_token_ms` runs from the start of daemon forwarding to the first observable text or reasoning delta. `latency_ms` covers the request through completion in the daemon. `end_to_end_tps` uses reported output tokens and the full request duration.
- `profile_prepare_duration_ms` measures profile preparation. `model_load_duration_ms` spans serving process launch to authenticated readiness. Runtime status reports both separately from decode.
- The main window shows overall health. The selector shows the chosen backend's state, and the details retain individual warnings.

## Comparison method

| Label | Measurement |
| --- | --- |
| A | Query official Control directly. |
| B | Read native managed-engine timings for the same request measured by C. |
| C | Time the MLX Pilot API using the same temperature, output limit and input as A. |
| D | Run through the Tauri window with the same input and web search off. |

B separates inference time from the time observed by the C or D client. A warm run starts with the engine loaded. The local 4K samples used 92, 3,405 or 1,869 input tokens and 512 or 2,048 output tokens. The benchmark samples preserve the prompt, quantization, zero temperature and generation limits. The Tauri test used the ordinary WebView chat flow. Automation changed only the test request's sampling parameters to match A and C because normal chat uses temperature 0.2 and exposes no token limit.

## Local results

Each decode cell reports median tokens/s followed by the number of samples reaching the output limit. The direct and managed runs started with different expert rankings.

| Context | Input | Output | A initial | A repeat | B via daemon | D in window |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 4K | 92 | 512 | 117.3 (3) | 108.5 (3) | 99.7 (3) | 100.9 (3) |
| 4K | 3,405 | 512 | 106.0 (3) | 111.6 (3) | 99.8 (3) | 100.7 (3) |
| 4K | 1,869 | 2,048 | 109.6 (3) | — | 97.6 (3) | 99.2 (3) |
| 8K | 7,501 | 512 | 110.4 (3) | — | 102.9 (3) | 102.1 (3) |
| 8K | 5,965 | 2,048 | 105.3 (3) | — | 102.4 (3) | 101.8 (3) |
| 16K | 15,693 | 512 | 104.3 (3) | — | 100.2 (3) | 103.4 (3) |
| 16K | 14,157 | 2,048 | 106.8 (2) | — | 99.6 (3) | 102.5 (3) |
| 32K | 32,077 | 512 | 113.3 (3) | — | 100.3 (3) | 101.0 (3) |
| 32K | 30,541 | 2,048 | 112.2 (3) | — | 100.7 (3) | 100.7 (3) |

| Context | Input | Output | TTFT C (ms) | Prefill B (ms) | Decode B (s) | E2E C (s) | E2E D in DOM (s) | C residual (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4K | 92 | 512 | 86 | 79.1 | 5.136 | 5.222 | — | 6.7 |
| 4K | 3,405 | 512 | 1,456 | 1,431.3 | 5.131 | 6.567 | — | 12.4 |
| 4K | 1,869 | 2,048 | 841 | 834.9 | 20.993 | 21.835 | 21.364 | 6.7 |
| 8K | 7,501 | 512 | 2,983 | 2,975.1 | 4.975 | 7.958 | 8.044 | 8.4 |
| 8K | 5,965 | 2,048 | 2,442 | 2,435.4 | 19.993 | 22.371 | 22.548 | 7.1 |
| 16K | 15,693 | 512 | 6,297 | 6,271.0 | 5.109 | 11.437 | 11.235 | 26.2 |
| 16K | 14,157 | 2,048 | 5,673 | 5,648.0 | 20.570 | 26.203 | 25.703 | 25.3 |
| 32K | 32,077 | 512 | 12,618 | 12,563.2 | 5.103 | 17.730 | 17.674 | 50.3 |
| 32K | 30,541 | 2,048 | 12,083 | 12,031.8 | 20.343 | 32.426 | 32.412 | 52.3 |

The two 2,048-token samples that captured the final DOM timestamp showed the footer at 21.193 s and 21.535 s, 9–10 ms after the duration reported by the daemon. The C residual subtracts native prefill and decode from total client time. It includes SDK, queueing, transport and forwarding. At 4K the median residuals ranged from 7 to 12 ms.

Managed 4K profile preparation took 9.561 s and the process reached readiness 28.870 s after launch. A's first load took 27.499 s to readiness. These startup observations are separate from warm repetitions. A and B used the same binary and model arguments with CUDA active and PLE resident in RAM. The initial expert rankings covered 479 tokens in A and 28,865 in B. The direct 4K repeat reproduced the same 512-token replies by output hash and the same expert counts in VRAM and RAM. Control still loaded the shared ranking based on 28,942 tokens. That difference left sustained A/B performance under equivalent conditions unresolved. Observed HTTP and DOM overhead remained below 5% on completed requests.

With the game running, MLX Pilot initially delivered 9.5–13.4 tokens/s. With enough RAM to hold PLE, the window sustained 4K medians of 99.2–100.9 tokens/s. The machine's workload changed between these observations. Upstream measurements serve as an external reference.

## Follow-up at 8K, 16K and 32K

Each combination had three completed API repetitions and three in the Tauri window. At 16K the window recorded a connection failure during an automated conversation switch. That attempt was discarded and repeated. All layers used the same prompts, zero temperature and matching output limits.

Median time from HTTP submission to completion, excluding native prefill and decode, ranged from 7.1 to 52.3 ms. The footer appeared 13.3–48.0 ms after the duration measured by the daemon. Larger contexts increased prefill time and time to first token while decode stayed near 100 tokens/s.

| Context | Profile preparation | Launch to readiness |
| --- | ---: | ---: |
| 8K | 8.324 s | 40.312 s |
| 16K | 7.957 s | 24.358 s |
| 32K | 7.824 s | 25.147 s |

CUDA 13 stayed active with PLE Q4 in RAM (10.7 GiB). The runtime held 6.64–6.68 GiB of experts in VRAM and pinned 1.32–1.36 GiB in host RAM. At 32K the virtual KV reserve rose to 0.35 GiB across 40 pools.

Official Control took 22.185 s to reach readiness at 32K. Median decode reached 113.3 tokens/s for 512 generated tokens and 112.2 tokens/s for 2,048. The daemon reported 100.3 and 100.7 tokens/s on the native engine clock. The 10.2%–11.5% native gap appeared before HTTP transport. The managed and direct processes began with rankings based on 28,987 and 28,982 tokens and with 8,321 and 8,315 experts in VRAM, respectively. Both runs used identical weights, engine class, sampling and KV reserve. HTTP integration and rendering overhead stayed below 5% in the samples. The native 32K A/B decode gap remained above target.

<a id="mtp-em-8k"></a>

## MTP at 8K

Control received the official draft artifact in a separate test catalog and activated `mtp_auto`. The effective engine command included `--mtp` and `--spec 2`. The engine logged proposals and acceptances for all six generations.

| Output | Without MTP (tokens/s) | With MTP (tokens/s) | Change | Accepted drafts |
| ---: | ---: | ---: | ---: | ---: |
| 512 | 102.9 | 60.3 | -41.4% | 215 / 440 (48.9%) |
| 2,048 | 102.4 | 66.5 | -35.1% | 942 / 1,722 (54.7%) |

The first MTP load took 37.619 s to prepare the profile and 31.203 s for the process to become ready. The regular catalog retained its original files and Strata's automatic mode.

## Validation and open questions

After the fixes, 104 daemon tests and 63 desktop tests passed. Formatting checks, Clippy with warnings treated as errors and the Tauri release build also passed on Windows. The direct 16K benchmark with 2,048 output tokens had two samples. Expert calibration varied across starts. MTP was measured only at 8K. No Metal hardware was available for this round.

## Controlling for expert ranking at 32K

The same initial ranking file was copied to two isolated catalogs. SHA-256 `95b784e228636a86a8af3e07d07ad69db8a78694bfcc3bac9b8981f975c91555` matched at both starts, before and after readiness. Both used CUDA 13, engine `0.1.77`, `int8` KV, PLE Q4 in RAM and identical context and reserve arguments. The prompt contained 32,077 tokens. Every included sample generated 512 tokens and produced byte-identical output. The direct and managed engines started with 8,270 and 8,265 experts in VRAM, respectively, each occupying 6.64 GiB.

| Strata process | Window state | Median native decode | Samples |
| --- | --- | ---: | ---: |
| Direct | Window closed | 109.5 tokens/s | 3 |
| Direct | MLX Pilot open with animated background | 98.6 tokens/s | 2 |
| Direct | MLX Pilot open with software rendering for diagnosis | 105.2 tokens/s | 2 |
| Managed | Animated background | 98.3 tokens/s | 3 |
| Managed | Static background applied during the test | 100.8 tokens/s | 3 |
| Managed | Window minimized | 101.2 tokens/s | 2 |

The direct test alternated window states using the same Strata process and HTTP path. Opening the window reproduced the decode slowdown without going through the MLX Pilot proxy. In the managed process, switching the background and minimizing the window recovered some performance. The fix made the background and idle connection indicator static. The background canvas still redraws on resize. The automated test verified that it stopped scheduling continuous frames.

Software rendering helped isolate contention between WebView2 and inference. Normal WebView2 acceleration stayed enabled. A residual difference remained in the controlled measurement. The instrumented window validated the static background in the same process, and 64 desktop checks passed. [WebView2 performance guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance)

Starting with version 0.1.3, background and connection animations returned by visual preference. The measurements above document the static-background experiment.
