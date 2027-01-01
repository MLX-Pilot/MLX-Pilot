# Inference engines · local validation

[Português (Brasil)](resultado-motores-de-inferencia.pt-BR.md) · [Independent CUDA benchmark](integration/rtx5070-synthetic.md)

For the later portable edition update, oMLX integration and the 8K comparison of the control, MTP and DFlash2, see [oMLX and the native comparison](omlx-e-drafting-nativo.md). The results below come from the CUDA specialization campaign.

**MLX Pilot built and ran a specialized engine on the RTX 5070. The original configuration remains active.** With the portable app open, combined short and long input performance was **−5.2%** relative to the baseline. The headless replay reached +7.2% across pooled samples but fell to −0.2% in the second round. Neither experiment sustained the minimum gain across both rounds. The historical three-list JSON test reached **192.5 tokens/s**, below the historical median of 193.9.

| 4K results in the portable edition | A · installed | B · settings only | C · specialized | C vs. A |
|---|---:|---:|---:|---:|
| Short, tokens/s | 120.0 | 105.4 | 108.2 | −9.9% |
| Long, tokens/s | 120.8 | 120.2 | 120.6 | −0.2% |
| Historical JSON, tokens/s | 186.7 | 197.5 | 192.5 | +3.1% |
| Extended JSON, tokens/s | 194.0 | 194.3 | 191.2 | −1.4% |
| Correct answers to objective questions | 14/16 | 14/16 | 14/16 | 0 difference in correct answers |
| Valid JSON in the extended series | 30/30 | 30/30 | 30/30 | 0 failures |
| Peak process RAM, GiB | 15.48 | 15.63 | 15.55 | +0.07 GiB |
| Peak system VRAM, GiB | 10.67 | 10.69 | 10.71 | +0.04 GiB |

The tables report medians excluding warm-up and ratios calculated before rounding. Each peak is the highest observation across the two extended rounds for that engine. The three historical lists ran separately. The time column shows median total latency and P95 shows its 95th percentile. Acceptance divides the sum of accepted tokens by the total proposed. A dash indicates a missing count or an inapplicable metric. CUDA entries count the expert inputs processed by the kernel.

[Using the engine builder](#using-the-engine-builder) · [Portable edition with the UI open](#packaged-app-with-the-portuguese-ui-open) · [Headless control](#headless-replay-with-the-same-finalists) · [Package and tests](#package-and-tests) · [Changed files](#changed-files)

Development started from [MLX Pilot 0.1.7, 955bf9e](https://github.com/MLX-Pilot/MLX-Pilot/tree/955bf9e3eb6d11013c3b48462b10602f1b2d68a3). Local work used `feat/motores-de-inferencia`. See also the [plan](plano-motores-de-inferencia.md) and the [historical benchmark](strata-calibracao-qwen4.md).

## Previous configuration and traceability

On 18 December 2026, Windows 11 Pro x64 reported a GeForce RTX 5070 with 12,227 MiB, compute capability 12.0, driver 621.01, PCIe 4.0 x16, a Core i5-11400F and 34,235,604,992 bytes of physical RAM. The local CUDA 12.6 toolkit cannot generate native sm_120 code. The build used CUDA 13.0.2 tools extracted into a private directory, leaving the system toolkit unchanged.

The installation contained Strata v0.2.32, Control 0.1.82 and engine 0.1.81 for CUDA 13. The only active manual profile for Qwen4 35B A3B GSQ-RCO Q3_K at 4,096 tokens requested MTP, a prefill chunk of 1,024 and a 1,024 MiB VRAM reserve. The log confirmed `--kv int8`, `--spec 3`, `--spec-min-p 0.5` and the 40-layer trunk. We used one sequence, temperature zero and reasoning off. We found no newer installed configuration with a demonstrated advantage. The profile file initially had SHA-256 `3244fa6bcc23aa2e4cae071b7edd5389b473326d8d0b032c6b9efffaedc8e004`. The historical backup with the 1,536 MiB reserve remained intact.

### Two starts of the original executable

The initial tests used the previously installed daemon with the historical probe and prompts. Local data is in `output/engine-lab/phase1` and `phase1b`, with Strata logs and memory NDJSON in `output/engine-lab/telemetry`. The first run finished before we edited the inference path. The second used the same older binary. Compilation overlapped part of that run. We kept the series separate and excluded both from the acceptance controls for the generated engine.

| Metric | Historical | First start | Repeat |
|---|---:|---:|---:|
| Short input, median tokens/s | 89.0 | 72.5 | 88.8 |
| Long input | 108.1 | 59.4 | 97.7 |
| Repeat | 164.0 | 57.7 | 73.3 |
| Three lists of 60 products, decode | 193.9 | 119.9 | 168.7 |
| End-to-end JSON | 189.0 | 114.1 | 165.0 |
| Verifiable answers | 7/8 | 7/8 | 7/8 |
| Complete lists | 3/3 | 3/3 | 3/3 |
| JSON draft acceptance | — | 83.9% | 84.8% |
| Peak total VRAM, GiB | 11.07 | 11.32 | 10.94 |
| Combined working sets, peak GiB | 7.52 | 13.54 | 8.74 |
| Minimum free physical RAM, GiB | 7.63 | 1.51 | 5.86 |
| Experts resident in RAM, GiB | — | 0.48 | 6.51 |
| GPU expert slots | — | 4,375 | 4,272 |

The first start recorded 236,983 logical expert block reads from files. The second recorded 15,301. The counter includes accesses served by the Windows cache. The same VRAM reserve can coincide with very different host memory conditions. Total VRAM includes other applications, and summed working sets can double-count shared pages. The three lists had a 3,072-token cap and used the general, stationery and tools prompts. The best individual historical measurement was 200.2 tokens/s.

## What we compiled

The [native kit](../crates/engine-builder/native/README.md) starts from the pinned Strata tree. The official engine cites commit `fb649f5f`. The source revision `5b5df5c2` has the same engine directory. We kept the installed Control and weights. The inventory verified the source, PLE, expert index, trunk, MTP and tokenizer. In an independent test, reading all 23 files for integrity checks took 68.153 s for 56,903,414,103 bytes including derived files. That disk total does not indicate the RAM requirement.

This is a level 2 specialization. The [CUDA kernel](../crates/engine-builder/native/q3_down.cu) computes the Q3_K expert output projection from a 512-element Q8_1 input to a 2,048-element output. A layer qualifies only when its runtime layout satisfies the dispatch contract. Of the 40 main layers, 31 contain a Q3_K output projection. The reference engine handles all other operations. The model has eight expert format pairs and a separate MTP layer.

In the isolated test, the Rust compiler reproduced both CUBINs prepared for the native test byte for byte. Each image contained 25,296 bytes. SHA-256 was `6af2692c60a5e1e83a11f27b2b02bceb76434588bcc1df5c23ef46d3f4617346` for 128 threads and `cfa503ace6657c4275ccf29bb2333a509ce3b842323de845fb56ce95866b6ec3` for 256. The [independent test](../crates/engine-builder/native/test_q3.cpp) exercised 32 seeds, 96 rows and 196,608 FP32 values per image, including CUDA Graph replay, with zero bitwise mismatches. The loader rejected missing or corrupted images. This isolated evidence establishes correctness for the operation tested. Attributing a speed gain requires running it during full generation.

## Baseline campaign without the UI

Campaign `00985cd8-68f0-433e-aa81-b331bc3f74e2` uses the [Rust service](../crates/daemon/src/engines/campaign.rs) called by the `engine_lab` example. A loads the official engine. B changes only prefill and reserve, and only if an alternative passes the thresholds. C combines the best eligible configuration with a rebuilt executable and a local CUDA module. D uses that same executable without the module as an additional control to separate the effect of recompilation from that of the kernel.

The first technical attempt loaded the image but the counter stayed at zero. Control used the mode 8 PDL expert path. We extended the [patch](../crates/engine-builder/native/strata.patch) to handle that path too. The rebuilt executable has SHA-256 `caec5de9b462470926436bb48c0e9c91d751c8a2f4bc64c5c7f1b8455bb9c717`. The official executable stayed in its original folder.

During screening, NVRTC took 1,114 and 965 ms to compile the 128- and 256-thread variants. In separate starts with auditing enabled, the GPU compared 140,419,072 and 129,318,912 FP32 elements respectively against native results before replacing them. There were zero mismatches. Timed runs disabled duplicate execution. The original direct implementation had SHA-256 `0d9e3ebdbef945f738531d841713fd53fe4ce987cc6319ce01990b354d463281` and was kept locally in `output/engine-lab/tools/q3_down.cu`.

| Screening with warm-up | Short tok/s | Long tok/s | Correct | Decision |
|---|---:|---:|---:|---|
| A, 1024 / 1024 | 95.4 | 101.5 | 7/8 | Baseline |
| 1024 / 1536 | 103.8 | 108.2 | 7/8 | Short TTFT rose 18.7% |
| 512 / 1024 | 107.8 | 120.2 | 7/8 | Long TTFT rose 65.5% |
| 256 / 1024 | 97.5 | 99.2 | 7/8 | Long TTFT rose 188.7% |
| Auto / 1024 | 89.2 | 91.6 | 6/8 | Lost a correct answer |
| D, rebuilt without the module | 123.0 | 131.0 | 7/8 | Additional control |
| 128 threads | 113.3 | 120.4 | 7/8 | −7.99% combined vs. D |
| 256 threads | 118.4 | 114.8 | 7/8 | −8.15% combined vs. D |

B retained A's parameters in a fresh process. We characterized the 128-thread variant further even though it failed activation criteria. Each start used one warm-up and a new cache. Only the repeat group allowed prefix reuse. The combined metric is the geometric mean of short and long decode ratios. Promotion requires a 5% combined gain, at most a 3% loss in either group and at most a 10% increase in TTFT and total time in each group. The candidate must also preserve correct answers, engine generation, numerical parity and deterministic responses. The service compares hashes of streamed text. Control's streaming protocol provides neither complete logits nor all token IDs.

The [Rust corpus](../crates/engine-builder/src/bench.rs) reproduces the historical sequence of 20 requests and three lists capped at 3,072 tokens. The extended sequence has 59 requests per start with five repetitions per main scenario and eight objective questions. The fixed synthetic texts are independent of user conversations. TTFT measures time to the first nonempty part of the answer. Total time ends at the completion event. End-to-end throughput includes prefill and waiting. Quality review checks the 60 rows and distinct IDs, compares verifiable answers and examines hashes. A different hash alone cannot measure the semantic quality of code or prose.

### Historical replay

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 108.3 | 103.0 | 78.2 | -4.9% | -27.8% | -24.1% |
| Long | 3 | 115.9 | 72.1 | 64.9 | -37.8% | -44.0% | -10.0% |
| Repeated | 3 | 134.8 | 82.7 | 130.0 | -38.6% | -3.6% | +57.2% |
| Verifiable answers | 8 | 29.1 | 35.2 | 27.2 | +21.0% | -6.4% | -22.6% |
| JSON 60, pooled | 3 | 188.0 | 134.5 | 170.7 | -28.5% | -9.2% | +26.9% |
| General JSON | 1 | 188.0 | 111.6 | 166.0 | -40.6% | -11.7% | +48.7% |
| Stationery JSON | 1 | 205.1 | 134.5 | 170.7 | -34.4% | -16.8% | +26.9% |
| Tools JSON | 1 | 180.9 | 153.0 | 177.2 | -15.4% | -2.0% | +15.8% |

Combined changes were -23.1% for B vs. A, -36.4% for C vs. A and -17.3% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 46.84 | 8.58 | 7.66 | 11.01 | 7.15 | 4370 | 92.5% | 246 | 0 |
| historico-B | 46.67 | 8.89 | 6.03 | 11.17 | 6.85 | 4385 | 96.1% | 987 | 0 |
| historico-C | 44.64 | 8.19 | 7.32 | 11.17 | 6.34 | 4375 | 91.8% | 9080 | 2609830 |

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 257.4 | 240 | 1412 | 2282 | 90.7 | 46.5% | — |
| B | Short | 166.7 | 358 | 1650 | 2329 | 77.6 | 45.3% | — |
| C | Short | 173.2 | 349 | 2058 | 2871 | 62.2 | 46.0% | — |
| A | Long | 560.6 | 4964 | 6060 | 7791 | 21.1 | 57.8% | — |
| B | Long | 416.2 | 6684 | 8718 | 9300 | 14.7 | 53.2% | — |
| C | Long | 323.2 | 8603 | 11211 | 12076 | 11.4 | 54.5% | — |
| A | Repeated | 214.6 | 41 | 504 | 655 | 126.9 | 75.6% | — |
| B | Repeated | 151.1 | 55 | 816 | 959 | 78.4 | 76.7% | — |
| C | Repeated | 175.4 | 45 | 526 | 610 | 121.8 | 75.4% | — |
| A | Verifiable answers | 266.0 | 215 | 309 | 413 | 10.2 | 40.9% | 7/8 |
| B | Verifiable answers | 149.9 | 363 | 479 | 789 | 7.6 | 50.0% | 7/8 |
| C | Verifiable answers | 145.1 | 410 | 537 | 636 | 6.8 | 36.4% | 7/8 |
| A | JSON 60, pooled | 209.6 | 282 | 13076 | 14253 | 185.2 | 81.8% | 3/3 |
| B | JSON 60, pooled | 82.6 | 692 | 18985 | 22790 | 130.9 | 81.8% | 3/3 |
| C | JSON 60, pooled | 109.6 | 518 | 14641 | 15704 | 164.7 | 85.6% | 3/3 |
| A | General JSON | 275.0 | 206 | 13076 | 13076 | 185.2 | 81.0% | 1/1 |
| B | General JSON | 71.7 | 760 | 22790 | 22790 | 107.9 | 80.5% | 1/1 |
| C | General JSON | 220.9 | 255 | 14641 | 14641 | 163.2 | 86.6% | 1/1 |
| A | Stationery JSON | 209.6 | 282 | 12421 | 12421 | 200.6 | 85.2% | 1/1 |
| B | Stationery JSON | 112.5 | 529 | 18985 | 18985 | 130.9 | 83.6% | 1/1 |
| C | Stationery JSON | 101.8 | 566 | 15704 | 15704 | 164.7 | 84.4% | 1/1 |
| A | Tools JSON | 167.2 | 346 | 14253 | 14253 | 176.7 | 79.2% | 1/1 |
| B | Tools JSON | 82.6 | 692 | 17996 | 17996 | 147.3 | 81.4% | 1/1 |
| C | Tools JSON | 109.6 | 518 | 14487 | 14487 | 171.0 | 86.0% | 1/1 |

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 100.2 | 96.2 | 106.8 | -4.0% | +6.6% | +11.0% |
| Long | 5 | 115.2 | 120.4 | 121.6 | +4.5% | +5.6% | +1.0% |
| Repeated | 5 | 121.8 | 137.1 | 115.0 | +12.6% | -5.6% | -16.1% |
| Code | 5 | 118.9 | 129.0 | 125.9 | +8.5% | +5.9% | -2.4% |
| Portuguese | 5 | 115.1 | 116.2 | 116.1 | +1.0% | +0.9% | -0.1% |
| New input 512 | 5 | 107.0 | 114.7 | 114.2 | +7.2% | +6.7% | -0.4% |
| New input 2,048 | 5 | 123.6 | 128.6 | 124.2 | +4.0% | +0.5% | -3.4% |
| Verifiable answers | 8 | 48.5 | 50.2 | 47.7 | +3.4% | -1.8% | -5.0% |
| JSON 60, pooled | 15 | 182.8 | 185.4 | 185.9 | +1.4% | +1.7% | +0.3% |
| General JSON | 5 | 182.8 | 176.9 | 184.5 | -3.2% | +0.9% | +4.3% |
| Stationery JSON | 5 | 189.0 | 191.5 | 190.0 | +1.3% | +0.5% | -0.8% |
| Tools JSON | 5 | 178.7 | 184.6 | 180.9 | +3.3% | +1.2% | -2.0% |

Combined changes were +0.2% for B vs. A, +6.1% for C vs. A and +5.9% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 48.11 | 8.18 | 7.28 | 11.07 | 5.96 | 4375 | 96.2% | 122113 | 0 |
| B1 | 46.53 | 8.50 | 7.25 | 11.12 | 7.24 | 4375 | 96.4% | 0 | 0 |
| C1 | 43.38 | 8.87 | 6.94 | 11.10 | 6.82 | 4382 | 96.7% | 1795 | 18637876 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 78.3 | 88.6 | 78.1 | +13.2% | -0.3% | -11.9% |
| Long | 5 | 79.4 | 90.5 | 97.6 | +14.0% | +22.9% | +7.8% |
| Repeated | 5 | 105.3 | 169.6 | 76.3 | +61.1% | -27.5% | -55.0% |
| Code | 5 | 109.2 | 116.2 | 95.2 | +6.4% | -12.8% | -18.1% |
| Portuguese | 5 | 92.6 | 116.9 | 99.5 | +26.2% | +7.5% | -14.9% |
| New input 512 | 5 | 106.3 | 98.4 | 96.2 | -7.4% | -9.5% | -2.2% |
| New input 2,048 | 5 | 118.4 | 102.0 | 117.1 | -13.9% | -1.1% | +14.8% |
| Verifiable answers | 8 | 28.2 | 36.7 | 27.7 | +30.0% | -1.8% | -24.4% |
| JSON 60, pooled | 15 | 187.1 | 181.8 | 173.9 | -2.8% | -7.1% | -4.3% |
| General JSON | 5 | 175.9 | 170.2 | 179.4 | -3.2% | +2.0% | +5.4% |
| Stationery JSON | 5 | 191.7 | 194.0 | 178.6 | +1.2% | -6.8% | -7.9% |
| Tools JSON | 5 | 188.1 | 185.6 | 167.9 | -1.3% | -10.7% | -9.5% |

Combined changes were +13.6% for B vs. A, +10.7% for C vs. A and -2.5% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 46.18 | 8.74 | 7.42 | 10.45 | 7.11 | 4383 | 94.8% | 530 | 0 |
| B2 | 63.40 | 8.23 | 7.65 | 10.24 | 6.01 | 4322 | 96.6% | 123553 | 0 |
| C2 | 46.88 | 12.04 | 2.80 | 11.81 | 6.25 | 4339 | 94.3% | 83096 | 18585516 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 97.6 | 90.9 | 90.9 | -6.9% | -6.9% | 0.0% |
| Long | 10 | 97.0 | 97.0 | 112.6 | 0.0% | +16.1% | +16.1% |
| Repeated | 10 | 107.3 | 161.7 | 104.6 | +50.6% | -2.6% | -35.3% |
| Code | 10 | 111.0 | 120.4 | 107.7 | +8.6% | -2.9% | -10.6% |
| Portuguese | 10 | 105.3 | 116.6 | 105.7 | +10.6% | +0.3% | -9.4% |
| New input 512 | 10 | 106.7 | 107.5 | 107.9 | +0.8% | +1.2% | +0.4% |
| New input 2,048 | 10 | 118.9 | 121.2 | 122.7 | +1.9% | +3.2% | +1.3% |
| Verifiable answers | 16 | 34.3 | 43.5 | 38.8 | +26.6% | +12.8% | -10.9% |
| JSON 60, pooled | 30 | 184.4 | 185.0 | 181.4 | +0.3% | -1.6% | -1.9% |
| General JSON | 10 | 178.4 | 172.8 | 180.7 | -3.2% | +1.3% | +4.6% |
| Stationery JSON | 10 | 190.3 | 192.8 | 189.7 | +1.3% | -0.3% | -1.6% |
| Tools JSON | 10 | 184.3 | 185.0 | 177.4 | +0.4% | -3.7% | -4.1% |

Combined changes were -3.5% for B vs. A, +4.0% for C vs. A and +7.8% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 198.5 | 315 | 1686 | 2507 | 75.9 | 45.9% | — |
| B | Short | 162.7 | 369 | 1781 | 2574 | 71.9 | 45.1% | — |
| C | Short | 188.7 | 322 | 1769 | 3743 | 72.4 | 45.9% | — |
| A | Long | 421.9 | 6601 | 7930 | 9486 | 16.2 | 54.8% | — |
| B | Long | 462.0 | 6161 | 7513 | 11669 | 17.1 | 56.6% | — |
| C | Long | 417.4 | 6683 | 7875 | 9941 | 16.3 | 55.8% | — |
| A | Repeated | 139.3 | 52 | 641 | 858 | 99.9 | 70.1% | — |
| B | Repeated | 175.8 | 43 | 430 | 656 | 148.8 | 77.7% | — |
| C | Repeated | 131.8 | 57 | 657 | 1195 | 97.5 | 69.5% | — |
| A | Code | 122.5 | 465 | 9701 | 10643 | 105.6 | 82.4% | — |
| B | Code | 136.2 | 422 | 8912 | 9975 | 114.9 | 82.4% | — |
| C | Code | 118.7 | 491 | 10029 | 18036 | 103.1 | 82.0% | — |
| A | Portuguese | 99.8 | 595 | 9887 | 12460 | 99.1 | 48.8% | — |
| B | Portuguese | 119.6 | 498 | 8864 | 12127 | 109.9 | 50.8% | — |
| C | Portuguese | 100.8 | 607 | 9922 | 13552 | 97.2 | 50.2% | — |
| A | New input 512 | 126.1 | 421 | 5238 | 6605 | 97.7 | 49.2% | — |
| B | New input 512 | 139.8 | 384 | 5093 | 6124 | 100.7 | 48.2% | — |
| C | New input 512 | 133.6 | 406 | 5133 | 6663 | 99.8 | 49.2% | — |
| A | New input 2,048 | 170.9 | 309 | 17516 | 21417 | 116.9 | 51.6% | — |
| B | New input 2,048 | 157.9 | 335 | 17220 | 21913 | 119.0 | 52.2% | — |
| C | New input 2,048 | 162.6 | 325 | 16993 | 21060 | 120.5 | 52.3% | — |
| A | Verifiable answers | 198.8 | 292 | 400 | 626 | 9.0 | 38.6% | 14/16 |
| B | Verifiable answers | 181.2 | 312 | 382 | 680 | 8.7 | 40.9% | 14/16 |
| C | Verifiable answers | 223.6 | 261 | 341 | 447 | 9.4 | 36.4% | 14/16 |
| A | JSON 60, pooled | 170.4 | 346 | 14260 | 15696 | 178.8 | 85.2% | 30/30 |
| B | JSON 60, pooled | 162.5 | 359 | 14045 | 15635 | 180.5 | 85.1% | 30/30 |
| C | JSON 60, pooled | 158.3 | 369 | 14462 | 22910 | 176.7 | 84.1% | 29/30 |
| A | General JSON | 109.1 | 508 | 13971 | 15329 | 174.4 | 86.7% | 10/10 |
| B | General JSON | 120.5 | 478 | 14596 | 15481 | 167.3 | 86.8% | 10/10 |
| C | General JSON | 126.7 | 453 | 13908 | 16918 | 175.3 | 86.5% | 10/10 |
| A | Stationery JSON | 182.9 | 326 | 13754 | 16953 | 185.8 | 85.9% | 10/10 |
| B | Stationery JSON | 167.7 | 349 | 13430 | 15658 | 188.1 | 86.1% | 10/10 |
| C | Stationery JSON | 165.3 | 363 | 13766 | 22910 | 185.2 | 84.4% | 9/10 |
| A | Tools JSON | 171.1 | 342 | 14447 | 15696 | 180.2 | 83.1% | 10/10 |
| B | Tools JSON | 166.5 | 350 | 14280 | 15635 | 180.5 | 82.5% | 10/10 |
| C | Tools JSON | 157.0 | 375 | 15178 | 34334 | 173.9 | 81.6% | 10/10 |



In round 1, C met the speed threshold against A but trailed B on long-input TTFT (+17.7%) and total time (+16.5%). In round 2, C's combined change against B was −2.5%, and the fourth stationery list failed validation. Pooling both rounds, C gained 4.0% against A and lost 6.9% on short inputs. Pooled medians differ from the mean of the individual round gains.

Despite identical arguments, expert residency differed by more than 1 GiB between A and B in both rounds. A2 recorded 530 block reads and B2 recorded 123,553. In C2 free RAM dropped to 2.80 GiB and total VRAM reached 11.81 GiB. This variation and changes in the baseline's own answers prevent attributing the results to the kernel change alone. We preserved the initial profile. Replaying the historical JSON test with the first kernel yielded 170.7 tokens/s, 12.0% below 193.9. The median over 30 lists is a separate statistic.

## Second projection implementation

We limited optimization to one kernel rewrite, two thread block widths and campaigns with explicit deadlines. In the first design, every group of 16 threads reread the same 576 bytes of activations per entry, and 110-byte weight blocks caused misaligned accesses. The new kernel loads 8 or 16 contiguous weight rows and up to four activations at a time into shared memory. Scale calculation, integer summation and FP32 reduction preserve the executable's operation order. Counting now uses one atomic operation per grid. The comparison with D includes instrumentation and synchronization costs. The expected access pattern is an optimization hypothesis based on code and expert traffic counters. We did not measure DRAM transactions per instruction directly.

The new 128- and 256-thread modules have SHA-256 values `5d99819cde5985effc291c6647ff776a9c6d3bbc222895c6380266ef8b9d46f6` and `24c7f2b5c507fb6f7ffa1ee508ed711cd46c4659ffb04075b57481c3683e8857`. In the expanded independent test, both produced `down=288 audited=589824 mismatches=0`. The suite covered 32 seeds, an empty group, six entries in one group, extreme FP16 scales and sentinels. The FP32 algorithm matched exactly. Against a serial FP64 sum with synthetic scales reaching FP16 extremes, the maximum absolute difference was 164,475,904 and the maximum relative difference for nonzero results was 4.8343%. Those figures describe the FP64 comparison. The original engine was the reference for the separate parity check. The FP64 test checks a rounding bound proportional to the sum of absolute term values and accounts for numerical cancellation. It cannot establish a universal relative tolerance for arbitrary weights. Local log in `output/engine-lab/optimization/native.log`.


### Context of 8,192 tokens

Campaign `78debb88-a20e-4804-903a-f23c8597a88d` took 1,310 s. The installed manual profile covers 4,096 tokens. At 8,192, A used Control's own default with MTP confirmed. Comparisons in this section stay within that context window. The builds took 1,046 and 897 ms, with 132,585,472 and 123,193,344 elements audited on the real model without a mismatch. During screening, the 128-thread variant reached +4.34% combined against D. The 256-thread variant reached −6.60%. Even the first result fell short of the minimum.

In the extended-context series, free memory allowed Strata to create the full expert arena. The log format no longer reported partial residency in GiB. The tested version treated these fields as unknown, which prevented promotion. The later parser distinguishes the CUDA-registered arena from partial residency and retains the visible slot counts. We left the previous run's telemetry as recorded. The sm_120 version's own log says `ADAPT_FETCH` is on by default up to 16 GiB and can change generated text. We kept the user's setting.

The document workload used 5,900 to 6,000 input tokens and 512 output tokens. Neither individual round reproduced the pooled short and long gains above threshold. C trailed A by 3.6% on the larger document. With the full arena, loading took roughly 24 seconds at the cost of about 15.5 GiB in working sets. Configuration and timing differed from the 4,096-token test.

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 122.0 | 129.8 | 106.7 | +6.4% | -12.5% | -17.8% |
| Long | 5 | 116.6 | 122.7 | 139.8 | +5.2% | +19.9% | +13.9% |
| Repeated | 5 | 145.8 | 173.4 | 168.5 | +18.9% | +15.6% | -2.8% |
| Verifiable answers | 8 | 107.7 | 114.9 | 129.1 | +6.7% | +19.9% | +12.4% |
| 8K document | 5 | 161.6 | 160.9 | 154.7 | -0.4% | -4.3% | -3.9% |

Combined changes were +5.8% for B vs. A, +2.4% for C vs. A and -3.2% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 27.63 | 15.57 | 7.05 | 10.63 | — | — | 95.6% | — | 0 |
| B1 | 25.45 | 15.56 | 6.62 | 10.61 | — | — | 95.3% | — | 0 |
| C1 | 24.20 | 15.49 | 7.20 | 10.64 | — | — | 96.6% | — | 1544844 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 143.1 | 143.4 | 139.1 | +0.2% | -2.8% | -3.0% |
| Long | 5 | 151.1 | 157.4 | 160.7 | +4.2% | +6.4% | +2.1% |
| Repeated | 5 | 181.3 | 185.9 | 179.2 | +2.5% | -1.2% | -3.6% |
| Verifiable answers | 8 | 136.3 | 131.0 | 138.2 | -3.9% | +1.4% | +5.5% |
| 8K document | 5 | 163.1 | 161.3 | 158.1 | -1.1% | -3.1% | -2.0% |

Combined changes were +2.2% for B vs. A, +1.7% for C vs. A and -0.5% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 25.90 | 15.56 | 6.91 | 10.60 | — | — | 95.3% | — | 0 |
| B2 | 25.96 | 15.57 | 7.02 | 10.58 | — | — | 95.5% | — | 0 |
| C2 | 23.21 | 15.49 | 7.04 | 10.61 | — | — | 95.4% | — | 1528989 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 135.9 | 138.2 | 137.7 | +1.7% | +1.4% | -0.4% |
| Long | 10 | 135.4 | 143.4 | 151.4 | +5.9% | +11.8% | +5.6% |
| Repeated | 10 | 173.6 | 179.3 | 174.7 | +3.3% | +0.7% | -2.6% |
| Verifiable answers | 16 | 122.4 | 124.2 | 134.8 | +1.5% | +10.1% | +8.5% |
| 8K document | 10 | 162.1 | 161.2 | 156.3 | -0.6% | -3.6% | -3.0% |

Combined changes were +3.8% for B vs. A, +6.5% for C vs. A and +2.6% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 278.8 | 220 | 1163 | 1466 | 110.2 | 46.3% | — |
| B | Short | 293.4 | 211 | 1128 | 1437 | 113.5 | 46.8% | — |
| C | Short | 266.9 | 228 | 1150 | 1516 | 111.3 | 44.3% | — |
| A | Long | 1642.9 | 1714 | 2621 | 2904 | 48.8 | 55.0% | — |
| B | Long | 1641.2 | 1718 | 2650 | 2797 | 48.3 | 58.7% | — |
| C | Long | 1531.5 | 1829 | 2675 | 5684 | 47.9 | 58.9% | — |
| A | Repeated | 216.0 | 36 | 399 | 529 | 160.4 | 69.8% | — |
| B | Repeated | 211.0 | 37 | 386 | 551 | 165.7 | 70.1% | — |
| C | Repeated | 197.2 | 38 | 398 | 426 | 160.9 | 72.0% | — |
| A | Verifiable answers | 271.4 | 212 | 232 | 406 | 13.9 | 40.9% | 14/16 |
| B | Verifiable answers | 277.7 | 207 | 229 | 344 | 14.2 | 38.6% | 14/16 |
| C | Verifiable answers | 281.4 | 211 | 227 | 261 | 14.1 | 33.3% | 14/16 |
| A | 8K document | 1744.7 | 3429 | 6575 | 7078 | 77.9 | 62.8% | — |
| B | 8K document | 1732.7 | 3453 | 6698 | 8175 | 76.4 | 63.4% | — |
| C | 8K document | 1633.8 | 3713 | 6934 | 8164 | 73.8 | 61.5% | — |



## Compilation and reuse at 4,096 tokens

Headless campaign `484a88ff-8aca-49ef-9359-fb2bacced185` took 992 s. The same specialized Q3_K CUDA executable serves both context sizes because the expert projection dimensions are fixed. Planning and approval are context-specific. The 128-thread image was selected after comparison against D (+1.26% for 128 and −0.43% for 256). No alternative profile met the minimum gain within the latency limits. B used the same profile as the official engine.

C trailed A by 22.9% across pooled samples. The baseline rates of 141.0 and 154.4 tokens/s in this session used the full arena. Both 4,096-token series used the same model and profile but had different amounts of memory available. Simply subtracting rates across campaigns would confound the effects of the kernel change and the expert arena change. A dash marks missing data throughout. Full-arena mode omits the file counter used by partial residency mode.

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 141.4 | 142.0 | 120.3 | +0.4% | -14.9% | -15.3% |
| Long | 5 | 147.6 | 148.5 | 116.3 | +0.6% | -21.2% | -21.7% |
| Repeated | 5 | 177.9 | 182.0 | 135.9 | +2.3% | -23.6% | -25.3% |
| Verifiable answers | 8 | 141.2 | 131.6 | 92.2 | -6.8% | -34.7% | -30.0% |

Combined changes were +0.5% for B vs. A, -18.1% for C vs. A and -18.5% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 26.01 | 15.47 | 7.19 | 10.50 | — | 4391 | 95.1% | — | 0 |
| B1 | 26.08 | 15.47 | 7.30 | 10.49 | — | 4389 | 95.1% | — | 0 |
| C1 | 26.21 | 15.40 | 6.50 | 10.52 | — | 4415 | 95.0% | — | 730478 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 140.6 | 142.3 | 110.7 | +1.2% | -21.3% | -22.2% |
| Long | 5 | 158.9 | 147.5 | 112.3 | -7.2% | -29.3% | -23.9% |
| Repeated | 5 | 184.8 | 181.9 | 165.8 | -1.6% | -10.3% | -8.9% |
| Verifiable answers | 8 | 138.7 | 135.5 | 133.3 | -2.3% | -3.9% | -1.6% |

Combined changes were -3.1% for B vs. A, -25.4% for C vs. A and -23.0% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 25.94 | 15.48 | 7.06 | 10.52 | — | 4408 | 95.3% | — | 0 |
| B2 | 25.43 | 15.48 | 7.15 | 10.57 | — | 4389 | 95.1% | — | 0 |
| C2 | 24.13 | 15.40 | 6.97 | 10.50 | — | 4395 | 95.2% | — | 734981 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 141.0 | 142.2 | 113.3 | +0.8% | -19.6% | -20.3% |
| Long | 10 | 154.4 | 147.6 | 114.3 | -4.5% | -26.0% | -22.5% |
| Repeated | 10 | 181.6 | 181.9 | 159.9 | +0.2% | -11.9% | -12.1% |
| Verifiable answers | 16 | 140.8 | 134.7 | 119.2 | -4.4% | -15.4% | -11.5% |

Combined changes were -1.9% for B vs. A, -22.9% for C vs. A and -21.4% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 289.1 | 215 | 1120 | 1149 | 114.3 | 45.7% | — |
| B | Short | 281.7 | 219 | 1113 | 1204 | 115.0 | 45.3% | — |
| C | Short | 275.1 | 222 | 1339 | 1604 | 95.6 | 45.5% | — |
| A | Long | 762.6 | 3658 | 4494 | 4628 | 28.5 | 55.7% | — |
| B | Long | 758.5 | 3700 | 4547 | 5056 | 28.2 | 54.7% | — |
| C | Long | 754.8 | 3708 | 4786 | 5182 | 26.8 | 55.0% | — |
| A | Repeated | 218.9 | 37 | 384 | 408 | 166.7 | 71.8% | — |
| B | Repeated | 214.2 | 36 | 380 | 403 | 168.6 | 71.7% | — |
| C | Repeated | 211.9 | 37 | 429 | 538 | 149.2 | 74.3% | — |
| A | Verifiable answers | 292.8 | 204 | 218 | 437 | 15.3 | 44.9% | 14/16 |
| B | Verifiable answers | 288.4 | 198 | 212 | 246 | 15.1 | 40.9% | 14/16 |
| C | Verifiable answers | 267.2 | 208 | 231 | 385 | 13.6 | 40.9% | 14/16 |



<a id="operação-da-funcionalidade"></a>

## Using the engine builder

1. Open **Inference engines** on the main bar. Viewing the inventory, history or preview starts no work. Available memory is a snapshot that updates when you reload the panel. Hardware identification combines the operating system, architecture, CPU, SIMD, RAM, GPU UUID, driver version and compute capability. The UUID contributes to the local device hash.
2. Select the Qwen4 GSQ-RCO Q3_K GGUF already prepared by Strata. The preview shows architecture, quantization, estimated memory and the likely bottleneck. Short mode uses the 4K probe. Full comparison adds the historical sequence and texts of up to 3,072 tokens. The 8K mode uses the larger window's profile. The KV estimate uses 10 attention layers, 2 KV heads, 256 elements and INT8 K and V with scales. Strata's expert manager allocates the remaining budget across resident weights, GPU slots, RAM and file reads.
3. Stop any active Strata session. Set a time limit of 5 to 360 minutes, a free RAM floor and optionally a total VRAM ceiling. Select **Build and test** to start. You can change sections without interrupting the job. The app blocks concurrent Strata sessions. External programs and other providers can still use memory. Sampled limits can miss peaks between readings.
4. Review phase, elapsed time, telemetry, logs and rejection reasons. **Cancel** stops further requests and starts shutting down the private process. After an abrupt interruption, the next history query recognizes it once the lock disappears. Jobs do not resume automatically.
5. **Apply** requires campaign approval, the current revision and click confirmation. **Restore** switches back to the previous binding if still valid. Returning to defaults removes the override. The service leaves the profile file unchanged. If the baseline is unstable or a criterion fails, the candidate remains in history without authorization for use.
6. Only Strata text sessions with the same model, context and automatic drafting selection qualify. Automatic selection still respects the manual MTP profile. Activation rechecks the files, profile, policy, kit and hardware. Reading the full contents can substantially increase initial loading time in every session with an applied engine. Vision, explicit selection of another drafting method, other context windows and other providers follow their normal paths. The system can retry startup on the official engine only before sending the first request. It never automatically retries an Agent tool.

### Persistence, security and limits

The Tauri command `engine_request` is restricted to the desktop's main local WebView with an embedded daemon. The panel requires no Node.js. Control continues using Python from the Strata installation. The client supplies no code, commands, build directories or arbitrary compiler options. CUDA code and compiler settings are fixed. The NVRTC child process uses the application's own executable, a reduced environment, a timeout and a Windows Job Object. The temporary measurement server binds to loopback with a per-trial key and uses the same streaming provider. Neither the HTTP API nor Agent tools expose build or activation actions.

Under the data root, `engines/engines.sqlite` stores campaigns, modules, revisioned bindings and switches. The `engines/objects` directory holds CUBINs named by hash. The `engines/runs/<id>` directory holds the report, NDJSON samples and selected log excerpts. The module and manifest must match the approved content and local DPAPI seal. Changes to weights, template, profile, drafting configuration, kit version, CUDA code or driver can block use. The loader retains an open read handle. The compilation cache can reuse an image if the key matches, but a new build always repeats audits and measurements. The next explicit build quarantines a corrupted binary from an authenticated entry. History cannot install third-party code.

This level 2 executable specialization targets Strata on Windows x64 with one NVIDIA sm_120 GPU, Qwen4 35B A3B GSQ-RCO Q3_K and CUDA 13 components from the tested release. Other formats, MLX, llama.cpp, Ollama, Intel, AMD and Apple Silicon do not receive the CUBIN. The screen provides inventory and reports blockers. Build mode does not implement a universal graph compiler or a level 3 runtime. Strata still controls expert caching, routing, KV and MTP policies. The builder selects memory settings and variants and substitutes the eligible native projection. Counters measure inputs to that operation and cannot establish coverage of all model FLOPs. There is no driver isolation or dedicated AppContainer. Local protection does not cover attackers with the same user identity, build environment access or administrator privileges. The local test portable edition was unsigned for public distribution.

### Physical integration checks

The user's installation received no binding. To exercise the approval path that a rejected campaign cannot unlock, the [isolated hardware test](../crates/daemon/src/engines/lifecycle_tests.rs) created a test authorization in a disposable database and compiled a real module. It first verified that `no_gain` cannot be applied. The test authorization contains no measurements and contributes to no speed table. The streaming Chat call returned the expected answer, and the Agent's `chat_with_tools` provider completed the second request. The log recorded cumulative counts of 10,987 and 13,970 entries. No external tool ran. The test verified refusal to restore during an active session, fallback to Strata after damaging only the isolated object and restoration of the original revision. Total duration was 608.33 s, including three content checks under compilation load. Evidence is in `output/engine-lab/lifecycle.log`.

On the first release desktop build, cancellation test `906bce17` navigated through Chat, Agent and Engines before canceling during model loading. The job stopped at 80 s and released the process. Test `9e50dff9` requested a 40,000 MiB RAM floor on a machine with less memory and returned an explicit error without a recommendation. Forced interruption `eef87094` closed only the private instance during verification. The CDP client lost its connection as expected. On reopening, the app recognized all three states, `cancelled`, `failed` and `interrupted`. Two clean launches passed without starting a job or inference session, and the database remained free of bindings.


## Portable edition validation and cache control

The first complete UI run, `19b67fd8-acd4-44c6-ae8a-f1a80ff9f394`, was invalidated after 1,395 s. The second general JSON request in A1 recovered tokens from an earlier conversation despite intervening requests. Strata sizes its conversation store according to available RAM. The error `Unexpected cache usage in json-1` stopped the trial. We excluded this attempt from the statistics below.

We corrected the private configuration of **all** variants and required `--conversation-cache-mib 0` on the launch command line. This option takes effect after the drafting decision and only during tests. Repeats still use prefix caching for the immediately preceding conversation. Each sample reports the number of reused tokens. Any caching outside this group or mismatched counts between paired runs invalidates the comparison. Normal use gained no new cache option.

The new headless 4K probe, `cd8fd0c3-ff1d-4529-ae13-2e9a35be49c4`, took 999 s. It selected 128 threads and kept the profile. C trailed A by 3.2%. The full UI test selected different finalists, so the initial probe cannot isolate WebView overhead.

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 141.6 | 124.6 | 131.9 | -12.0% | -6.8% | +5.9% |
| Long | 10 | 151.0 | 144.5 | 151.9 | -4.3% | +0.6% | +5.1% |
| Repeated | 10 | 181.5 | 156.8 | 151.7 | -13.6% | -16.4% | -3.3% |
| Verifiable answers | 16 | 133.1 | 130.4 | 133.8 | -2.0% | +0.6% | +2.6% |

Combined changes were -8.2% for B vs. A, -3.2% for C vs. A and +5.5% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 294.1 | 211 | 1108 | 1500 | 115.5 | 45.5% | — |
| B | Short | 288.0 | 214 | 1238 | 1595 | 103.4 | 44.8% | — |
| C | Short | 279.6 | 219 | 1175 | 1528 | 109.1 | 45.7% | — |
| A | Long | 772.9 | 3636 | 4452 | 4596 | 28.8 | 55.5% | — |
| B | Long | 771.7 | 3625 | 4512 | 4790 | 28.4 | 54.9% | — |
| C | Long | 765.5 | 3676 | 4534 | 4949 | 28.2 | 57.7% | — |
| A | Repeated | 215.1 | 35 | 380 | 526 | 168.2 | 73.9% | — |
| B | Repeated | 218.8 | 35 | 436 | 588 | 146.9 | 69.0% | — |
| C | Repeated | 215.5 | 36 | 450 | 540 | 142.3 | 68.8% | — |
| A | Verifiable answers | 298.6 | 197 | 210 | 252 | 14.4 | 36.4% | 14/16 |
| B | Verifiable answers | 281.6 | 212 | 238 | 272 | 14.0 | 39.1% | 14/16 |
| C | Verifiable answers | 296.4 | 200 | 220 | 440 | 15.0 | 44.9% | 14/16 |



<a id="aplicativo-empacotado-com-a-janela-aberta-em-português"></a>

## Packaged app with the Portuguese UI open

We launched campaign `adb53c53-c7b0-4779-a8be-00ca41138f64` from the desktop button after extracting the corrected ZIP. It ran for 3,758 s. Selecting 8K and returning to 4K updated the preview without starting any work. The panel showed the model and driver version. The test isolated the WebView profile, settings, downloads and Strata derivatives. The original catalog weights had read-only protection. The desktop PATH contained only Windows directories. The test automation process ran outside the app.

A used the installed profile. Automatic prefill gained 6.96% in screening and met that stage's limits, becoming B. C used the same profile with the 256-thread image. Both modules came from the authenticated cache and underwent a new audit. The 128-thread variant compared 147,617,792 values and the 256-thread variant compared 152,739,840, with zero mismatches. The 256-thread C gained 4.42% over D, below 5%. In the historical replay, C's three requests reached 185.2, 200.6 and 192.5 tokens/s. The individual peak exceeded 200.2. **C's median was 1.4 tokens/s below the historical 193.9.** B's median in this particular test was 197.5.

Across the 118 requests in C1 and C2, including warm-ups, the GPU counter advanced after every completion. The kernel processed 37,040,948 expert entries, and logs confirmed that both starts loaded the 256-thread image. The controls did not load the module. All three alternatives scored 14/16 on objective questions and produced 30/30 valid JSON lists. A and C differed on 51 response hashes per round, including text variations already seen between baseline runs.

C's combined result was **5.2% below A** and 1.5% above B. In round 1, with a full arena, C trailed A by 5.0%. In the reversed round partial residency reached 7.25 GiB for A and 9.19 GiB for C. The difference of more than 1 GiB also blocked a recommendation. B delivered the lowest TTFT on long inputs. Median TTFT fell from 4,123 ms in A to 2,037 ms in B and was 2,725 ms in C. The panel displayed “Sem ganho comprovado. A configuração atual foi mantida.” (“No demonstrated gain. Current configuration retained.”) and blocked application.

### Historical replay

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 118.9 | 120.0 | 121.6 | +0.9% | +2.3% | +1.3% |
| Long | 3 | 113.7 | 118.5 | 108.8 | +4.2% | -4.3% | -8.2% |
| Repeated | 3 | 147.7 | 148.9 | 138.2 | +0.8% | -6.4% | -7.2% |
| Verifiable answers | 8 | 101.1 | 95.5 | 95.3 | -5.6% | -5.7% | -0.2% |
| JSON 60, pooled | 3 | 186.7 | 197.5 | 192.5 | +5.8% | +3.1% | -2.5% |
| General JSON | 1 | 186.5 | 195.9 | 185.2 | +5.0% | -0.7% | -5.5% |
| Stationery JSON | 1 | 198.5 | 197.5 | 200.6 | -0.5% | +1.1% | +1.6% |
| Tools JSON | 1 | 186.7 | 199.5 | 192.5 | +6.9% | +3.1% | -3.5% |

Combined changes were +2.6% for B vs. A, -1.1% for C vs. A and -3.5% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 22.93 | 15.48 | 6.12 | 10.62 | — | 4388 | 95.2% | — | 0 |
| historico-B | 25.14 | 15.63 | 6.25 | 10.62 | — | 4377 | 96.3% | — | 0 |
| historico-C | 21.28 | 15.55 | 6.55 | 10.67 | — | 4425 | 96.1% | — | 2705271 |

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 257.4 | 241 | 1312 | 1812 | 97.6 | 45.6% | — |
| B | Short | 260.3 | 238 | 1283 | 1944 | 99.8 | 46.4% | — |
| C | Short | 262.6 | 232 | 1275 | 1757 | 100.4 | 46.1% | — |
| A | Long | 700.0 | 4116 | 5239 | 5540 | 24.4 | 51.4% | — |
| B | Long | 1290.9 | 2165 | 3138 | 3902 | 40.8 | 54.3% | — |
| C | Long | 1334.2 | 2094 | 3202 | 4036 | 40.0 | 55.2% | — |
| A | Repeated | 196.9 | 42 | 470 | 477 | 136.1 | 73.3% | — |
| B | Repeated | 208.3 | 41 | 457 | 539 | 139.9 | 70.3% | — |
| C | Repeated | 216.5 | 38 | 499 | 507 | 128.2 | 76.3% | — |
| A | Verifiable answers | 212.1 | 273 | 306 | 336 | 11.4 | 40.9% | 7/8 |
| B | Verifiable answers | 186.2 | 294 | 323 | 417 | 10.6 | 40.9% | 7/8 |
| C | Verifiable answers | 201.8 | 288 | 315 | 345 | 10.0 | 40.0% | 7/8 |
| A | JSON 60, pooled | 232.6 | 249 | 13331 | 14322 | 183.6 | 84.3% | 3/3 |
| B | JSON 60, pooled | 225.4 | 258 | 12236 | 12817 | 193.7 | 87.0% | 3/3 |
| C | JSON 60, pooled | 231.7 | 258 | 13461 | 14193 | 189.2 | 86.1% | 3/3 |
| A | General JSON | 200.5 | 277 | 13331 | 13331 | 182.7 | 84.6% | 1/1 |
| B | General JSON | 200.2 | 278 | 12228 | 12228 | 191.6 | 87.9% | 1/1 |
| C | General JSON | 186.3 | 296 | 13461 | 13461 | 181.3 | 86.8% | 1/1 |
| A | Stationery JSON | 242.2 | 244 | 13098 | 13098 | 194.9 | 85.3% | 1/1 |
| B | Stationery JSON | 232.1 | 256 | 12817 | 12817 | 193.7 | 85.7% | 1/1 |
| C | Stationery JSON | 232.4 | 258 | 12826 | 12826 | 196.7 | 87.0% | 1/1 |
| A | Tools JSON | 232.6 | 249 | 14322 | 14322 | 183.6 | 83.0% | 1/1 |
| B | Tools JSON | 225.4 | 258 | 12236 | 12236 | 195.4 | 87.5% | 1/1 |
| C | Tools JSON | 231.7 | 251 | 14193 | 14193 | 189.2 | 84.7% | 1/1 |

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 129.4 | 110.3 | 114.3 | -14.8% | -11.7% | +3.6% |
| Long | 5 | 120.7 | 124.8 | 123.4 | +3.4% | +2.2% | -1.1% |
| Repeated | 5 | 157.8 | 161.5 | 147.3 | +2.3% | -6.7% | -8.8% |
| Code | 5 | 149.6 | 156.6 | 156.8 | +4.7% | +4.8% | +0.1% |
| Portuguese | 5 | 107.4 | 113.9 | 114.4 | +6.1% | +6.5% | +0.4% |
| New input 512 | 5 | 106.1 | 110.6 | 103.1 | +4.2% | -2.8% | -6.8% |
| New input 2,048 | 5 | 111.2 | 113.1 | 103.5 | +1.7% | -6.9% | -8.5% |
| Verifiable answers | 8 | 101.3 | 103.8 | 103.1 | +2.4% | +1.7% | -0.7% |
| JSON 60, pooled | 15 | 195.8 | 197.1 | 197.4 | +0.7% | +0.8% | +0.2% |
| General JSON | 5 | 188.4 | 185.9 | 197.4 | -1.3% | +4.8% | +6.2% |
| Stationery JSON | 5 | 199.7 | 199.2 | 199.9 | -0.3% | +0.1% | +0.4% |
| Tools JSON | 5 | 191.5 | 187.3 | 192.7 | -2.2% | +0.6% | +2.9% |

Combined changes were -6.1% for B vs. A, -5.0% for C vs. A and +1.2% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 22.05 | 15.48 | 5.68 | 10.67 | — | 4416 | 96.3% | — | 0 |
| B1 | 24.62 | 15.63 | 5.44 | 10.69 | — | 4422 | 97.2% | — | 0 |
| C1 | 23.09 | 15.55 | 4.25 | 10.71 | — | 4446 | 97.2% | — | 18780142 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 117.5 | 103.3 | 101.7 | -12.1% | -13.4% | -1.5% |
| Long | 5 | 121.0 | 113.9 | 111.8 | -5.9% | -7.6% | -1.8% |
| Repeated | 5 | 160.0 | 153.6 | 154.4 | -4.0% | -3.5% | +0.5% |
| Code | 5 | 138.7 | 147.9 | 121.4 | +6.6% | -12.5% | -17.9% |
| Portuguese | 5 | 106.7 | 113.9 | 103.4 | +6.7% | -3.1% | -9.2% |
| New input 512 | 5 | 103.2 | 105.9 | 101.3 | +2.6% | -1.8% | -4.3% |
| New input 2,048 | 5 | 114.1 | 116.4 | 112.3 | +2.0% | -1.6% | -3.5% |
| Verifiable answers | 8 | 54.0 | 58.4 | 37.8 | +8.2% | -30.0% | -35.4% |
| JSON 60, pooled | 15 | 193.1 | 194.0 | 188.4 | +0.5% | -2.4% | -2.9% |
| General JSON | 5 | 190.8 | 186.4 | 177.6 | -2.3% | -6.9% | -4.7% |
| Stationery JSON | 5 | 197.7 | 198.5 | 195.1 | +0.4% | -1.3% | -1.7% |
| Tools JSON | 5 | 187.1 | 182.9 | 187.8 | -2.2% | +0.4% | +2.7% |

Combined changes were -9.0% for B vs. A, -10.6% for C vs. A and -1.7% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 41.73 | 8.52 | 9.09 | 10.58 | 7.25 | 4358 | 95.5% | 0 | 0 |
| B2 | 45.72 | 10.46 | 7.71 | 10.63 | 9.05 | 4366 | 95.5% | 0 | 0 |
| C2 | 46.95 | 10.56 | 7.71 | 10.61 | 9.19 | 4373 | 94.3% | 0 | 18260806 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 120.0 | 105.4 | 108.2 | -12.1% | -9.9% | +2.6% |
| Long | 10 | 120.8 | 120.2 | 120.6 | -0.6% | -0.2% | +0.4% |
| Repeated | 10 | 158.9 | 158.6 | 149.6 | -0.2% | -5.9% | -5.7% |
| Code | 10 | 142.9 | 148.9 | 125.5 | +4.2% | -12.2% | -15.7% |
| Portuguese | 10 | 106.7 | 113.9 | 105.1 | +6.7% | -1.5% | -7.7% |
| New input 512 | 10 | 104.1 | 106.5 | 102.2 | +2.3% | -1.8% | -4.0% |
| New input 2,048 | 10 | 112.7 | 115.5 | 105.6 | +2.5% | -6.3% | -8.6% |
| Verifiable answers | 16 | 70.0 | 73.8 | 52.9 | +5.5% | -24.4% | -28.3% |
| JSON 60, pooled | 30 | 194.0 | 194.3 | 191.2 | +0.2% | -1.4% | -1.6% |
| General JSON | 10 | 189.6 | 186.2 | 189.4 | -1.8% | -0.1% | +1.7% |
| Stationery JSON | 10 | 198.4 | 198.8 | 197.9 | +0.3% | -0.2% | -0.5% |
| Tools JSON | 10 | 188.3 | 186.8 | 188.4 | -0.8% | +0.0% | +0.9% |

Combined changes were -6.5% for B vs. A, -5.2% for C vs. A and +1.5% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 271.1 | 225 | 1283 | 1954 | 99.8 | 46.8% | — |
| B | Short | 248.6 | 246 | 1431 | 1819 | 89.4 | 44.0% | — |
| C | Short | 252.9 | 244 | 1417 | 2017 | 90.4 | 45.8% | — |
| A | Long | 682.2 | 4123 | 5186 | 5773 | 24.7 | 55.9% | — |
| B | Long | 1374.4 | 2037 | 3122 | 4178 | 41.0 | 56.4% | — |
| C | Long | 1036.2 | 2725 | 3767 | 4827 | 34.0 | 57.7% | — |
| A | Repeated | 188.0 | 41 | 437 | 534 | 146.6 | 72.2% | — |
| B | Repeated | 202.1 | 37 | 432 | 458 | 148.1 | 74.3% | — |
| C | Repeated | 186.5 | 39 | 458 | 524 | 139.8 | 69.4% | — |
| A | Code | 182.1 | 319 | 7498 | 8740 | 136.6 | 82.2% | — |
| B | Code | 185.3 | 315 | 7179 | 8732 | 142.7 | 83.3% | — |
| C | Code | 158.0 | 365 | 8556 | 9507 | 119.7 | 83.1% | — |
| A | Portuguese | 153.6 | 387 | 9737 | 10577 | 102.2 | 50.0% | — |
| B | Portuguese | 155.4 | 383 | 9247 | 11794 | 109.1 | 50.1% | — |
| C | Portuguese | 139.4 | 435 | 9935 | 11193 | 100.4 | 50.6% | — |
| A | New input 512 | 188.0 | 286 | 5182 | 5627 | 98.8 | 48.3% | — |
| B | New input 512 | 185.4 | 293 | 5114 | 6977 | 100.1 | 48.1% | — |
| C | New input 512 | 173.0 | 311 | 5306 | 6226 | 96.5 | 49.7% | — |
| A | New input 2,048 | 215.2 | 246 | 18464 | 19985 | 110.9 | 51.8% | — |
| B | New input 2,048 | 226.0 | 237 | 17964 | 23691 | 114.0 | 52.0% | — |
| C | New input 2,048 | 216.8 | 249 | 19641 | 21421 | 104.3 | 51.8% | — |
| A | Verifiable answers | 204.7 | 268 | 315 | 391 | 10.4 | 40.9% | 14/16 |
| B | Verifiable answers | 189.6 | 293 | 332 | 531 | 9.7 | 43.5% | 14/16 |
| C | Verifiable answers | 200.4 | 281 | 335 | 408 | 10.1 | 42.9% | 14/16 |
| A | JSON 60, pooled | 219.9 | 264 | 13207 | 14928 | 189.6 | 85.3% | 30/30 |
| B | JSON 60, pooled | 213.1 | 268 | 13560 | 15990 | 190.3 | 83.7% | 30/30 |
| C | JSON 60, pooled | 214.5 | 271 | 13494 | 14743 | 187.0 | 85.0% | 30/30 |
| A | General JSON | 192.7 | 292 | 12905 | 13721 | 185.5 | 87.0% | 10/10 |
| B | General JSON | 191.3 | 292 | 13681 | 16999 | 182.0 | 83.0% | 10/10 |
| C | General JSON | 193.8 | 286 | 13021 | 14372 | 184.7 | 86.7% | 10/10 |
| A | Stationery JSON | 239.7 | 247 | 12796 | 13638 | 194.5 | 85.8% | 10/10 |
| B | Stationery JSON | 229.1 | 258 | 13009 | 15226 | 195.1 | 84.7% | 10/10 |
| C | Stationery JSON | 230.1 | 262 | 13223 | 13652 | 193.6 | 85.6% | 10/10 |
| A | Tools JSON | 220.4 | 264 | 13799 | 16010 | 184.6 | 83.1% | 10/10 |
| B | Tools JSON | 216.1 | 270 | 14082 | 15990 | 182.6 | 83.5% | 10/10 |
| C | Tools JSON | 220.2 | 265 | 14132 | 17215 | 184.9 | 82.9% | 10/10 |



## Larger documents with the UI open

Campaign `47caf206-d25a-458e-a4d2-5d80195399c6` ran for 1,638 s. At 8K context, with about 5,950 input tokens and 512 output tokens, C reached 124.8 tokens/s against A's 134.1. The difference was −6.9%. The combined short and long metric for the same trial was −6.8%. The service kept the default.

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 110.4 | 113.7 | 122.3 | +3.0% | +10.8% | +7.6% |
| Long | 5 | 117.4 | 116.4 | 114.9 | -0.9% | -2.1% | -1.3% |
| Repeated | 5 | 135.1 | 160.4 | 162.2 | +18.7% | +20.1% | +1.1% |
| Verifiable answers | 8 | 61.1 | 59.7 | 65.8 | -2.3% | +7.8% | +10.3% |
| 8K document | 5 | 133.9 | 129.7 | 130.9 | -3.1% | -2.2% | +0.9% |

Combined changes were +1.1% for B vs. A, +4.1% for C vs. A and +3.0% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 43.23 | 9.39 | 8.71 | 10.77 | 8.06 | 4441 | 95.0% | 0 | 0 |
| B1 | 44.04 | 10.18 | 7.83 | 10.66 | 8.79 | 4341 | 94.0% | 0 | 0 |
| C1 | 44.60 | 10.34 | 8.00 | 10.66 | 8.95 | 4333 | 94.8% | 0 | 1530206 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 101.7 | 96.1 | 93.5 | -5.5% | -8.1% | -2.7% |
| Long | 5 | 123.7 | 96.5 | 81.3 | -22.0% | -34.3% | -15.8% |
| Repeated | 5 | 119.7 | 115.0 | 122.3 | -3.9% | +2.2% | +6.3% |
| Verifiable answers | 8 | 61.4 | 67.4 | 38.4 | +9.8% | -37.5% | -43.0% |
| 8K document | 5 | 134.3 | 132.1 | 116.4 | -1.6% | -13.3% | -11.9% |

Combined changes were -14.1% for B vs. A, -22.3% for C vs. A and -9.5% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 46.10 | 9.37 | 8.79 | 10.79 | 8.05 | 4455 | 95.1% | 0 | 0 |
| B2 | 44.73 | 10.31 | 7.98 | 10.65 | 8.93 | 4328 | 95.3% | 0 | 0 |
| C2 | 43.89 | 10.35 | 7.21 | 10.64 | 9.01 | 4333 | 93.3% | 0 | 1491384 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 106.1 | 112.0 | 99.8 | +5.6% | -5.9% | -10.9% |
| Long | 10 | 118.5 | 108.9 | 109.5 | -8.1% | -7.6% | +0.5% |
| Repeated | 10 | 129.4 | 145.4 | 147.9 | +12.4% | +14.3% | +1.7% |
| Verifiable answers | 16 | 61.4 | 62.4 | 43.3 | +1.6% | -29.4% | -30.5% |
| 8K document | 10 | 134.1 | 130.0 | 124.8 | -3.1% | -6.9% | -4.0% |

Combined changes were -1.5% for B vs. A, -6.8% for C vs. A and -5.4% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 250.7 | 246 | 1451 | 2456 | 88.3 | 46.2% | — |
| B | Short | 237.6 | 256 | 1388 | 3123 | 92.2 | 44.9% | — |
| C | Short | 242.1 | 252 | 1526 | 2383 | 83.9 | 45.4% | — |
| A | Long | 1384.8 | 2032 | 3049 | 4242 | 42.0 | 54.9% | — |
| B | Long | 1386.5 | 2031 | 3246 | 4385 | 39.5 | 56.3% | — |
| C | Long | 1068.7 | 2643 | 3811 | 5190 | 33.6 | 54.9% | — |
| A | Repeated | 199.2 | 37 | 523 | 720 | 122.4 | 71.6% | — |
| B | Repeated | 188.3 | 39 | 471 | 1067 | 136.2 | 71.8% | — |
| C | Repeated | 193.8 | 38 | 464 | 612 | 138.0 | 74.8% | — |
| A | Verifiable answers | 194.9 | 287 | 340 | 536 | 9.4 | 41.8% | 13/16 |
| B | Verifiable answers | 190.2 | 317 | 362 | 396 | 9.4 | 38.6% | 14/16 |
| C | Verifiable answers | 196.2 | 294 | 356 | 428 | 8.9 | 34.1% | 14/16 |
| A | 8K document | 1642.0 | 3644 | 7469 | 8093 | 68.5 | 63.2% | — |
| B | 8K document | 2419.2 | 2487 | 6405 | 6697 | 79.9 | 64.4% | — |
| C | 8K document | 1739.5 | 3927 | 8090 | 10665 | 64.6 | 61.2% | — |



<a id="repetição-sem-janela-com-os-mesmos-finalistas"></a>

## Headless replay with the same finalists

To separate the effects of changing finalists and running the interface, I repeated the final campaign in release mode without the WebView after testing the package. The [Rust replay test](../crates/daemon/src/engines/lifecycle_tests.rs) checked the manifest, profile, hardware and weights, rebuilt the local source and required an identical CUBIN SHA-256. Trial `replay-9333f465-d53d-466c-80ad-55867373ae9b` took 3,010.69 s and used the same definitions of A, B and C in the same order. Each round had a fresh process per alternative and one warm-up. I compared prompt hashes, lengths, caps, cache, effective drafting, profile and image. The reported test duration includes initial preparation.

The table reports median decode rates in tokens/s. Each Δ uses the headless run of the **same** engine as its denominator. The headless test ran later. Free RAM, expert arena size and activity from other apps varied. These deltas cannot isolate the cost of rendering the interface.


| Scenario | A without UI | A with UI | Δ A | B without UI | B with UI | Δ B | C without UI | C with UI | Δ C |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Short | 107.7 | 120.0 | +11.4% | 119.3 | 105.4 | -11.6% | 127.5 | 108.2 | -15.2% |
| Long | 140.9 | 120.8 | -14.3% | 130.2 | 120.2 | -7.7% | 136.9 | 120.6 | -11.9% |
| Repeat | 144.4 | 158.9 | +10.0% | 124.7 | 158.6 | +27.2% | 164.4 | 149.6 | -9.0% |
| Verifiable answers | 54.4 | 70.0 | +28.7% | 64.0 | 73.8 | +15.2% | 67.3 | 52.9 | -21.4% |
| Portuguese | 130.9 | 106.7 | -18.5% | 135.0 | 113.9 | -15.6% | 134.3 | 105.1 | -21.7% |
| Code | 146.1 | 142.9 | -2.2% | 152.8 | 148.9 | -2.6% | 154.5 | 125.5 | -18.8% |
| New input 512 | 127.2 | 104.1 | -18.2% | 129.9 | 106.5 | -18.1% | 131.3 | 102.2 | -22.2% |
| New input 2,048 | 143.8 | 112.7 | -21.7% | 143.7 | 115.5 | -19.6% | 143.4 | 105.6 | -26.4% |
| JSON 60 | 202.4 | 194.0 | -4.2% | 203.8 | 194.3 | -4.6% | 203.3 | 191.2 | -6.0% |

**Round 1.** C vs. A was +14.9% without the window and -5.0% with it. C vs. B was +0.2% and +1.2% respectively.

**Round 2.** C vs. A was -0.2% without the window and -10.6% with it. C vs. B was +7.3% and -1.7% respectively.

**Pooled samples.** C vs. A was +7.2% without the window and -5.2% with it. C vs. B was +6.0% and +1.5% respectively.

In the replay of the three historical lists, headless medians were 204.7 tokens/s for A, 218.8 for B and 191.6 for C.

The 7.2% gain across pooled headless data did not hold in the second round. C's loss exceeded the limit for long inputs against A in that round and for short inputs against B in the first. A reserved 7.20 GiB of RAM for experts at both starts and C reserved 9.16 GiB. The difference exceeded the 1 GiB tolerance. In the package, C had already regressed in the first round with all three arenas full. The results provide no evidence of a stable gain attributable to specialization. Replay creates no recommendation and cannot modify the binding.


### Historical replay

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 115.6 | 130.7 | 120.1 | +13.1% | +3.9% | -8.1% |
| Long | 3 | 131.9 | 101.1 | 138.1 | -23.4% | +4.7% | +36.6% |
| Repeated | 3 | 122.5 | 155.5 | 164.6 | +26.9% | +34.4% | +5.9% |
| Verifiable answers | 8 | 60.5 | 67.4 | 36.7 | +11.5% | -39.3% | -45.5% |
| JSON 60, pooled | 3 | 204.7 | 218.8 | 191.6 | +6.9% | -6.4% | -12.4% |
| General JSON | 1 | 199.9 | 218.8 | 175.5 | +9.5% | -12.2% | -19.8% |
| Stationery JSON | 1 | 211.6 | 225.2 | 205.8 | +6.4% | -2.7% | -8.6% |
| Tools JSON | 1 | 204.7 | 210.5 | 191.6 | +2.8% | -6.4% | -9.0% |

Combined changes were -6.9% for B vs. A, +4.3% for C vs. A and +12.0% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 48.97 | 8.46 | 10.28 | 10.57 | 7.21 | 4393 | 94.5% | 0 | 0 |
| historico-B | 43.40 | 10.54 | 8.35 | 10.58 | 9.16 | 4414 | 94.3% | 0 | 0 |
| historico-C | 45.45 | 10.47 | 7.70 | 10.57 | 9.16 | 4413 | 92.6% | 0 | 2676875 |

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 241.5 | 257 | 1326 | 2136 | 96.5 | 45.3% | — |
| B | Short | 262.1 | 233 | 1195 | 1845 | 107.1 | 44.4% | — |
| C | Short | 304.8 | 202 | 1260 | 1650 | 101.6 | 45.1% | — |
| A | Long | 709.6 | 4002 | 5208 | 5340 | 24.6 | 56.8% | — |
| B | Long | 1593.4 | 1758 | 2957 | 3065 | 43.3 | 51.9% | — |
| C | Long | 1065.8 | 2705 | 3686 | 3727 | 34.7 | 51.7% | — |
| A | Repeated | 142.9 | 49 | 562 | 608 | 113.9 | 77.5% | — |
| B | Repeated | 187.3 | 38 | 449 | 523 | 142.5 | 74.5% | — |
| C | Repeated | 184.5 | 48 | 429 | 480 | 149.1 | 72.6% | — |
| A | Verifiable answers | 231.4 | 253 | 293 | 346 | 11.6 | 45.5% | 7/8 |
| B | Verifiable answers | 232.3 | 243 | 289 | 342 | 11.3 | 40.9% | 7/8 |
| C | Verifiable answers | 243.9 | 224 | 294 | 420 | 10.9 | 45.0% | 7/8 |
| A | JSON 60, pooled | 211.3 | 275 | 12615 | 12916 | 200.5 | 86.1% | 3/3 |
| B | JSON 60, pooled | 225.3 | 259 | 11571 | 12278 | 215.0 | 82.1% | 3/3 |
| C | JSON 60, pooled | 236.5 | 252 | 14038 | 14396 | 188.2 | 83.5% | 3/3 |
| A | General JSON | 274.5 | 206 | 12615 | 12615 | 196.7 | 86.4% | 1/1 |
| B | General JSON | 277.2 | 204 | 11291 | 11291 | 215.0 | 83.5% | 1/1 |
| C | General JSON | 306.7 | 188 | 14038 | 14038 | 173.3 | 85.8% | 1/1 |
| A | Stationery JSON | 192.6 | 312 | 11586 | 11586 | 206.1 | 87.7% | 1/1 |
| B | Stationery JSON | 225.3 | 262 | 11571 | 11571 | 220.3 | 83.4% | 1/1 |
| C | Stationery JSON | 236.5 | 252 | 12105 | 12105 | 201.7 | 86.1% | 1/1 |
| A | Tools JSON | 211.3 | 275 | 12916 | 12916 | 200.5 | 84.4% | 1/1 |
| B | Tools JSON | 224.7 | 259 | 12278 | 12278 | 206.2 | 79.5% | 1/1 |
| C | Tools JSON | 219.6 | 268 | 14396 | 14396 | 188.2 | 79.2% | 1/1 |

### Round 1

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 95.3 | 124.7 | 119.3 | +30.8% | +25.2% | -4.3% |
| Long | 5 | 131.8 | 132.4 | 139.0 | +0.5% | +5.5% | +5.0% |
| Repeated | 5 | 153.9 | 144.0 | 150.1 | -6.4% | -2.5% | +4.2% |
| Code | 5 | 146.1 | 152.3 | 153.3 | +4.2% | +4.9% | +0.7% |
| Portuguese | 5 | 131.6 | 135.4 | 134.3 | +2.9% | +2.1% | -0.8% |
| New input 512 | 5 | 127.2 | 129.4 | 130.1 | +1.7% | +2.3% | +0.5% |
| New input 2,048 | 5 | 145.3 | 143.9 | 142.8 | -1.0% | -1.7% | -0.8% |
| Verifiable answers | 8 | 58.2 | 63.1 | 76.2 | +8.5% | +30.8% | +20.6% |
| JSON 60, pooled | 15 | 205.9 | 203.1 | 204.3 | -1.4% | -0.8% | +0.6% |
| General JSON | 5 | 200.8 | 203.1 | 204.3 | +1.1% | +1.7% | +0.6% |
| Stationery JSON | 5 | 210.5 | 211.2 | 211.0 | +0.3% | +0.2% | -0.1% |
| Tools JSON | 5 | 205.4 | 200.0 | 202.0 | -2.6% | -1.7% | +1.0% |

Combined changes were +14.6% for B vs. A, +14.9% for C vs. A and +0.2% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 43.42 | 8.46 | 10.30 | 10.55 | 7.20 | 4406 | 96.1% | 0 | 0 |
| B1 | 47.45 | 10.56 | 7.53 | 10.58 | 9.15 | 4416 | 96.5% | 0 | 0 |
| C1 | 43.39 | 10.56 | 7.67 | 10.57 | 9.16 | 4413 | 96.6% | 0 | 18573943 |

### Round 2

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 5 | 120.5 | 116.8 | 127.6 | -3.1% | +5.9% | +9.2% |
| Long | 5 | 143.2 | 128.0 | 134.8 | -10.6% | -5.9% | +5.3% |
| Repeated | 5 | 135.5 | 109.2 | 174.3 | -19.4% | +28.6% | +59.6% |
| Code | 5 | 147.1 | 153.1 | 154.6 | +4.1% | +5.1% | +1.0% |
| Portuguese | 5 | 130.2 | 134.6 | 134.3 | +3.4% | +3.1% | -0.2% |
| New input 512 | 5 | 127.8 | 130.2 | 132.5 | +1.9% | +3.7% | +1.8% |
| New input 2,048 | 5 | 142.0 | 143.5 | 144.0 | +1.1% | +1.4% | +0.3% |
| Verifiable answers | 8 | 53.8 | 65.1 | 60.9 | +21.1% | +13.3% | -6.5% |
| JSON 60, pooled | 15 | 200.3 | 204.1 | 201.5 | +1.9% | +0.6% | -1.3% |
| General JSON | 5 | 200.3 | 202.6 | 201.3 | +1.1% | +0.5% | -0.6% |
| Stationery JSON | 5 | 207.1 | 206.1 | 204.2 | -0.5% | -1.4% | -0.9% |
| Tools JSON | 5 | 200.1 | 203.4 | 200.1 | +1.6% | 0.0% | -1.6% |

Combined changes were -6.9% for B vs. A, -0.2% for C vs. A and +7.3% for C vs. B.

| Run | Startup s | RAM RSS GiB | Min. free RAM GiB | VRAM GiB | Experts in RAM GiB | GPU slots | GPU cache hit rate | Block reads | CUDA entries |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 45.00 | 8.46 | 9.50 | 10.55 | 7.20 | 4406 | 95.7% | 0 | 0 |
| B2 | 46.48 | 10.59 | 8.13 | 10.55 | 9.18 | 4391 | 96.4% | 0 | 0 |
| C2 | 41.87 | 10.58 | 8.25 | 10.57 | 9.16 | 4413 | 96.4% | 0 | 18716776 |

### Pooled samples

| Scenario | n per engine | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Short | 10 | 107.7 | 119.3 | 127.5 | +10.8% | +18.4% | +6.9% |
| Long | 10 | 140.9 | 130.2 | 136.9 | -7.6% | -2.9% | +5.1% |
| Repeated | 10 | 144.4 | 124.7 | 164.4 | -13.7% | +13.8% | +31.8% |
| Code | 10 | 146.1 | 152.8 | 154.5 | +4.6% | +5.7% | +1.1% |
| Portuguese | 10 | 130.9 | 135.0 | 134.3 | +3.2% | +2.6% | -0.5% |
| New input 512 | 10 | 127.2 | 129.9 | 131.3 | +2.1% | +3.2% | +1.1% |
| New input 2,048 | 10 | 143.8 | 143.7 | 143.4 | -0.1% | -0.3% | -0.2% |
| Verifiable answers | 16 | 54.4 | 64.0 | 67.3 | +17.8% | +23.8% | +5.1% |
| JSON 60, pooled | 30 | 202.4 | 203.8 | 203.3 | +0.7% | +0.4% | -0.2% |
| General JSON | 10 | 200.6 | 202.6 | 201.4 | +1.0% | +0.4% | -0.6% |
| Stationery JSON | 10 | 210.3 | 208.2 | 207.7 | -1.0% | -1.2% | -0.3% |
| Tools JSON | 10 | 200.8 | 200.3 | 200.3 | -0.2% | -0.2% | 0.0% |

Combined changes were +1.2% for B vs. A, +7.2% for C vs. A and +6.0% for C vs. B.

| Engine | Scenario | Prefill tok/s | TTFT ms | Time ms | P95 ms | End-to-end tok/s | MTP acceptance | Correct |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Short | 258.9 | 235 | 1422 | 2163 | 90.4 | 45.8% | — |
| B | Short | 245.8 | 252 | 1331 | 2352 | 96.2 | 46.0% | — |
| C | Short | 252.9 | 242 | 1245 | 1816 | 102.8 | 46.3% | — |
| A | Long | 675.1 | 4192 | 5086 | 6819 | 25.2 | 57.5% | — |
| B | Long | 1379.1 | 2062 | 3040 | 3551 | 42.1 | 55.7% | — |
| C | Long | 1358.2 | 2064 | 3000 | 3527 | 42.7 | 54.9% | — |
| A | Repeated | 190.9 | 38 | 474 | 593 | 135.3 | 67.3% | — |
| B | Repeated | 185.9 | 40 | 546 | 808 | 117.9 | 73.2% | — |
| C | Repeated | 175.8 | 40 | 422 | 702 | 151.8 | 72.0% | — |
| A | Code | 182.6 | 317 | 7309 | 7574 | 140.1 | 81.8% | — |
| B | Code | 172.9 | 334 | 7024 | 8393 | 145.8 | 82.1% | — |
| C | Code | 173.9 | 332 | 6942 | 7023 | 147.5 | 82.9% | — |
| A | Portuguese | 152.8 | 392 | 8092 | 10930 | 124.0 | 49.5% | — |
| B | Portuguese | 154.2 | 389 | 7652 | 8946 | 128.5 | 51.2% | — |
| C | Portuguese | 156.9 | 381 | 7851 | 7968 | 127.6 | 50.8% | — |
| A | New input 512 | 187.1 | 289 | 4300 | 5214 | 119.1 | 47.9% | — |
| B | New input 512 | 182.9 | 295 | 4221 | 4486 | 121.3 | 47.8% | — |
| C | New input 512 | 186.0 | 292 | 4177 | 4293 | 122.6 | 48.0% | — |
| A | New input 2,048 | 223.6 | 239 | 14469 | 15992 | 141.5 | 51.9% | — |
| B | New input 2,048 | 211.4 | 251 | 14485 | 14962 | 141.4 | 51.1% | — |
| C | New input 2,048 | 213.6 | 252 | 14519 | 16220 | 141.1 | 51.8% | — |
| A | Verifiable answers | 232.6 | 240 | 289 | 342 | 11.1 | 36.4% | 14/16 |
| B | Verifiable answers | 226.4 | 250 | 291 | 338 | 11.4 | 41.9% | 14/16 |
| C | Verifiable answers | 238.4 | 250 | 291 | 628 | 11.6 | 45.9% | 14/16 |
| A | JSON 60, pooled | 219.0 | 270 | 12528 | 13950 | 197.5 | 85.3% | 30/30 |
| B | JSON 60, pooled | 204.3 | 284 | 12554 | 13537 | 199.3 | 84.8% | 30/30 |
| C | JSON 60, pooled | 209.8 | 279 | 12584 | 14148 | 198.7 | 85.1% | 30/30 |
| A | General JSON | 175.4 | 320 | 12254 | 12624 | 195.7 | 86.5% | 10/10 |
| B | General JSON | 171.4 | 329 | 12482 | 12729 | 197.5 | 86.6% | 10/10 |
| C | General JSON | 172.4 | 327 | 12312 | 14148 | 196.5 | 86.8% | 10/10 |
| A | Stationery JSON | 227.3 | 262 | 12410 | 13962 | 205.2 | 85.9% | 10/10 |
| B | Stationery JSON | 213.9 | 277 | 12402 | 12775 | 203.8 | 85.4% | 10/10 |
| C | Stationery JSON | 213.7 | 276 | 12134 | 12765 | 203.3 | 86.0% | 10/10 |
| A | Tools JSON | 219.0 | 269 | 13020 | 13950 | 197.0 | 83.7% | 10/10 |
| B | Tools JSON | 203.8 | 285 | 13196 | 15232 | 196.1 | 82.6% | 10/10 |
| C | Tools JSON | 209.8 | 276 | 13130 | 15475 | 196.4 | 82.6% | 10/10 |



<a id="pacote-e-testes"></a>

## Package and tests

The local Windows x64 ZIP (`MLX-Pilot-0.1.7-Windows-x64-Motores-local.zip`) contains 518,775,590 bytes. Every entry passed CRC verification. The archive includes the specialized Strata executable, five DLLs and six license notices in `engine-kit`. It excludes GGUFs, databases, personal settings and `node.exe`. The distribution still includes the legacy JavaScript diagnostic utilities. The panel uses the native build process. There was no publication, push or replacement of the installed app.

| Artifact | SHA-256 |
|---|---|
| ZIP | `ffa174f6e09aa9baee49c23314ce3520da23024fbee5676602b570e28ae30700` |
| Tauri release executable, in the ZIP and extracted folder | `be5f7861b4ddfd7db93ebbdc613205aca6d5de24f427efc5887fe821a683c0fb` |
| Local evidence (`evidencias-motores.zip`) | `103f6ea8802aa3f65fc783b9520d97c8ea0eed79f87b46428e9d41d772da532e` |

For a separate installation, extract the entire ZIP into a writable folder and open `mlx-ollama-desktop.exe` with WebView2 available. By default the portable edition creates its own `MLX-Pilot-Data` directory. Building an engine requires a compatible Strata installation, Q3_K and its prepared derivatives in that data root. The ZIP alone does not include the model.

To access the reference installation with the locally extracted executable, first close the previous desktop app and stop Strata sessions. Adjust the paths in this PowerShell example for the original installation and the new folder before running it. You can skip these settings when using the ZIP with separate data. The app may save normal changes in that root. The package trial used an isolated root.

```powershell
$env:APP_SETTINGS_PATH = 'C:\MLX-Pilot\MLX-Pilot-Data\settings.json'
$env:APP_MODELS_DIR = 'C:\MLX-Pilot\MLX-Pilot-Data\models'
& 'C:\MLX-Pilot-Novo\mlx-ollama-desktop.exe'
```

### Delivery checks

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` and fmt for the Tauri manifest | Passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` and Clippy for the Tauri release build | Passed |
| `cargo test --workspace --locked --no-fail-fast -j3` with the kit | 719 passed, zero failures, 4 skipped by default |
| Physical tests run individually | 3 of the 4 above passed individually. They covered GPU identification, the Chat and Agent provider lifecycle, and replaying the finalists. The OCR test was omitted because it required a labeled image and a download. |
| Tauri release build | 1 IPC access boundary test passed |
| UI and regression in `apps/desktop-ui/e2e` | 132 passed, zero failures. Includes DOM and automated Edge tests with test IPC. |
| Packager `test_package_portable.py` | 7 passed |
| `cargo tauri build --no-bundle` and Windows portable packaging | Release build completed without an MSI or NSIS installer. |
| Extracted app with real Tauri, WebView2 and daemon | 4K and 8K campaigns from the panel, clean exit and successful restart. The window appeared in 2.539 s and 2.222 s. Both campaigns appeared in history after reopening. No jobs started automatically. |
| Preservation | The final profile hash matched the initial hash. Neither the original nor the test database contained an active binding. |

To verify the result without loading the GPU, extract the evidence ZIP and run `py -3 -B verificar.py`. The local check passed for file hashes and all nine starts per condition. The script recounts entries in the log, compares prompts, lengths and caches across the three arms and both environments, then recomputes the medians. Inspect `portatil-4k/report.json`, `C1.log`, `C2.log`, `auditoria-256.json` and `desktop/full-end.png` within the archive. The local package contains technical hardware data. The evidence ZIP neither installs CUDA code nor validates a new recommendation.

### Reproducing the build

The [native kit build instructions](../crates/engine-builder/native/README.md) specify the source, Strata revision, tools and licenses. On the test machine, `output/engine-lab/kit-v2` is the complete kit. The Rust build pins its hashes. The portable staging folder contains the helper files and llama.cpp from the Windows distribution. To repeat the build using that folder, start in the repository root with the kit verified and the usual desktop prerequisites installed. Choose a new output filename.

```powershell
$env:MLX_ENGINE_KIT = (Resolve-Path 'output/engine-lab/kit-v2').Path
Push-Location apps/desktop-ui
try {
    cargo tauri build --no-bundle
    if ($LASTEXITCODE) { throw 'Falha na compilação Tauri' }
} finally { Pop-Location }
Copy-Item -LiteralPath apps/desktop-ui/src-tauri/target/release/mlx-ollama-desktop.exe -Destination output/engine-lab/staging-portable
py -3 -B scripts/release-gate/package-portable.py windows output/engine-lab/staging-portable output/MLX-Pilot-rebuild.zip --engine-kit "$env:MLX_ENGINE_KIT"
```

The kit is optional for ordinary builds. Specialization is unavailable when a build lacks the hashes or the required valid files beside the executable. The app continues to use installed backends.


### Test storage and hardware replay

After validation, we checked four derived weight files created exclusively for the lab against the originals using SHA-256, then removed them from the test copy. They accounted for 18,517,362,496 bytes of duplicates. We archived the profile marker. The `output/engine-lab/portable-test/state` directory is a record of the test and cannot serve as a ready installation. For a new comparison, use the panel with a prepared installation or create another private copy with Strata, the profile and all derivatives. The source weights remained intact.

The physical test `replay_desktop_finalists_without_webview` requires a complete 4K report obtained from that copy. The variables `MLX_ENGINE_TEST_DATA`, `MLX_ENGINE_TEST_MODELS` and `MLX_ENGINE_TEST_RUN` identify the isolated root with `prepared.sha256`, the catalog and the campaign UUID respectively. Use the release test binary of `mlx-ollama-daemon` with the same `engine-kit` beside it. The private activation test additionally needs `MLX_ENGINE_TEST_MODEL`. Use only disposable data. This test deliberately changes and corrupts an object in that root to exercise fallback.

<a id="arquivos-modificados"></a>

## Changed files

| Area | Files relative to the repository root | Responsibility |
|---|---|---|
| Workspace | `Cargo.toml`, `Cargo.lock` | Crate registration and dependency resolution |
| Model reader | `crates/core/src/lib.rs`, `crates/core/src/gguf.rs`, `crates/providers/llamacpp/src/metadata.rs` | Shared GGUF reading and reuse in the existing provider |
| Builder | `crates/engine-builder/Cargo.toml`, `build.rs` and `src/{lib,compiler,inventory,bench,bench_tests}.rs` in that crate | Contracts, kit hashes, compilation, corpus and evaluation |
| Inventory | `crates/engine-builder/src/inventory/{gguf,windows,tests}.rs` | Model inspection, devices, memory and tests |
| CUDA source and native integration | `crates/engine-builder/native/{q3_down.cu,mlx_pilot.hpp,mlx_pilot.cpp,strata.patch,test_q3.cpp,README.md}` | Kernel implementation, loading, dispatch, auditing, GPU test and instructions |
| Daemon conventions and entry point | `crates/daemon/Cargo.toml`, `crates/daemon/src/{lib,strata,strata_runtime}.rs`, `crates/daemon/examples/engine_lab.rs` | Shared service, private session, text integration, mutual exclusion, fallback and lab client |
| Campaigns | `crates/daemon/src/engines/{mod,campaign,trial,selection,store,store_tests,lifecycle_tests}.rs` | Commands, measurement, state, object protection, application, restoration and hardware tests |
| Tauri | `apps/desktop-ui/src-tauri/Cargo.lock`, `apps/desktop-ui/src-tauri/src/main.rs` | Local IPC and compiler process entry point |
| UI | `apps/desktop-ui/ui/{app.js,index.html,locale-catalog.js,engines.js,engines.css}` | Navigation, dedicated panel, progress, results, history, actions and translations |
| UI tests | `apps/desktop-ui/e2e/{engines.test.js,agent-workspace-ui.test.js}` | Panel workflows and navigation regression |
| Distribution | `scripts/release-gate/package-portable.py`, `scripts/release-gate/test_package_portable.py` | Validation and optional inclusion of the Windows kit in the portable edition |
| Report | `docs/resultado-motores-de-inferencia.md` | Configuration, measurements, decision, limitations and reproduction |

Build files, local binaries and results generated under `output` remain separate from the sources. The previous plan stayed intact. Specialization remained disabled by default. For further performance investigation, the first useful control would be to hold expert residency constant and repeat A, B, C and D under the same memory conditions before testing another projection.
