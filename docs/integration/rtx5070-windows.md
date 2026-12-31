# Windows and Apple Silicon integration

[Português (Brasil)](rtx5070-windows.pt-BR.md) · [Independent CUDA protocol](rtx5070-synthetic.md)

26 December 2026 · Historical record of the 0.2.0 release candidate. The team verified the independent Windows audit. The figures below identify the controls. See the [27 December hardware revalidation](rtx5070-revalidation.md) for later results with a full expert arena. No new policy became a default.

## History and isolation

The integration worktree started at [daaa582](https://github.com/MLX-Pilot/MLX-Pilot/commit/daaa58251c73b2e7807fe1905b5217cbe341aee4). The build tested on Mac hardware corresponds to [5bccd31](https://github.com/MLX-Pilot/MLX-Pilot/commit/5bccd312f51aa48a45ece29fccacef7157d8df11). All six remote references checked were already ancestors of the Mac delivery.

| Reference | Short SHA | Contents |
|---|---|---|
| main | e283f62 | ammonia 4.2.7 in both affected lockfiles |
| feat/muse-qwen-m4 | 2268ce9 | Rust client, protocol and Mac results |
| fix/strata-metal-cache | 50465ab | Cache and arena admission checks |
| fix/adaptive-engine-memory | e1e1723 | Adaptive memory |
| docs/prompt-qwen4-mac-m4 | 562b554 | Original 53-request plan |
| integration/m4-engine-memory-next | daaa582 | Mac integration and evidence |
| integration/rtx5070-snapshot | 2672b71 | Windows work split into lab, provisioning and calibration |
| integration/rtx5070-local-next | 9eb2c3c (merge) | Integration followed by fixes and validation for this candidate |

The original checkout had only one local branch, main. The independent handoff and the local mlx-pilot-local-research skill guided the provenance review. The private archive from the second session contained 34 items, including a manifest with 33 hashes. Integrity checks and three verification tools reproduced all five CSV files byte for byte. All 70 paths matched snapshot 2672b71. At 4092ed1, 52 files were identical and 18 had been adapted. None were missing or had reverted to the base. All 29 new files remained intact. The next revision also adjusted ranking identification. The team left the existing patch in place. The distribution excludes private attachments.

The separate legacy repository had 19 local branches and a documentation stash. The review found two older objects, cac0d41 and dabf056, covering ID normalization and telemetry cleanup. There was no evidence of a gain worth incorporating. The Magnitude provider had been reverted. The 11 recovered experimental scripts covered Compact-v3, prefill measurement, MTP, PCIe and CUDA testing. They relied on private paths and lab inputs. The team reused protocols, checks and parameters without installing scripts that write into the research tree.

The intermediate copy retained a 41-file diff and 29 selected new files covering WSP studies, version comparisons, numeric CSV data without response text, commands, tests, tuning and a build patch. The team combined the changes on the shared base and reconciled each subsystem. The implementation keeps the visible-text evaluator and canonical continuation history. The runner requires a fixed budget for q53.

The eight other checkouts remained untouched. Five at e65c353, 7b99817, 40e46dd, efb6eed and 8a68e36 were ancestors of main. The June checkouts at dec82b4, e7b1b3f and f16329a contained independent UI and lint work. Stash 1243aa6 covered sysinfo and checkpoints. Earlier Strata and v0.1.5 copies and the prefill and reasoning patches already had equivalents in the history. Weights, compiled engines, sessions, caches, private profiles, supporting experimental sources and raw data stayed on the PC.

## Which experiment exceeded 4,000 tokens per second?

The local kernel-5070 campaign comprised 12 sessions of 43 requests, totaling 516 requests. Each variant had three starts in the orders ABCD, DCBA and DACB. The table shows medians across 36 warmed long requests per variant. Each request used 2,774 to 3,760 fresh tokens and generated 128 tokens with reasoning disabled. Prefill divides new tokens by native input processing time. Decode divides all generated tokens by native generation time. TTFT measures time to the first CLI token. Each variant answered the same 13 accuracy questions three times.

| Historical control | Prefill tok/s | Decode tok/s | TTFT ms | Correct |
|---|---:|---:|---:|---:|
| A · official | 4,649.87 | 166.07 | 715.75 | 35/39 |
| B · local without module | 4,673.41 | 170.08 | 705.77 | 31/39 |
| C · CUDA 128 | 4,592.26 | 158.25 | 723.65 | 35/39 |
| D · CUDA 256 | 4,557.80 | 164.00 | 733 | 33/39 |

The PC ran Windows 11 on an i5-11400F with 32 GiB of RAM, an RTX 5070, driver 621.01 and PCIe x16. Strata 0.2.37 used Control and q4_lite CUDA 13 version 0.1.89, official revision eeafb7efee3c. The local variant applied the patch to 7c98495. The model was Qwen4-35B-A3B GSQ-RCO Q3_K with PLE Q8_0, a prepared 40-layer trunk and native MTP layer. Settings included context and chunk size 4,096, INT8 KV, W8A8 enabled, CPU limit 1,024, layer-major disabled, MTP 4 at minimum probability 0.65, PCIe 0.55, ADAPT_FETCH 2, temperature zero and seed 42. The run reserved 1,024 MiB of VRAM and 6 GiB of RAM with expert-cache 3000. The engine reported 4,343 slots, 1,504 borrowed for prefill and 11.77 GiB of experts in pinned RAM, with zero expert file reads on measured prompts.

The official build generated a 2,048-token essay at a median 158.61 tok/s. The first shopping continuation reused 160 tokens and stayed outside the prefill group. In a separate application calibration, profile 9 recorded 4,253.3 input tok/s and 158.3 generation tok/s across five prompts. Residency changed and screening ended in `no_gain`. The prior manual settings remained at prefill 1,024, MTP enabled and 1,024 MiB reserved. The [22 December measurements](../strata-0.2.37-rtx5070.md) also show CUDA failures with layer-major enabled.

### Historical PCIe and prefill campaign on 22 December

In the Q3_K version comparison on 0.2.32, the baseline of 661.24 input tok/s and 152.88 generation tok/s rose to 1,642.06 and 164.93 with a 4,096-token chunk and CPU contribution capped at 1,024. The next experiment used the optimized control in a separate series and recorded the figures below.

The PCIe series used two processes per option and 24 warmed long inputs. Six texts repeated, with zero tokens reused by the engine. Inputs ranged from 2,774 to 3,760 tokens and outputs contained 128 tokens with reasoning disabled. The seven arms, including Compact-v3 with DFlash2, totaled 551,488 fresh tokens across 168 measurements. The table shows the relevant Q3_K controls. Content scores came from a separate Low-effort test capped at 512 generated tokens. The 36 cases varied a subset of the 240.

| Historical · 4K | Prefill tok/s | Decode tok/s | TTFT ms | Total ms | Content /240 | Long /36 |
|---|---:|---:|---:|---:|---:|---:|
| 0.2.32 MTP 3 optimized | 1,693.08 | 166.38 | 1,873 | 2,612 | 210 | 33 |
| 0.2.37 MTP 3 without W8A8 | 4,416.37 | 176.82 | 751 | 1,466 | 204 | 32 |
| 0.2.37 MTP 3 with W8A8 | 4,763.96 | 167.52 | 694 | 1,429 | 203 | 29 |
| 0.2.37 MTP 4 without W8A8 | 4,421.60 | 170.73 | 752 | 1,476 | 212 | 32 |
| 0.2.37 MTP 4 with W8A8 | 4,753.28 | 174.99 | 705 | 1,416 | 209 | 29 |

The 0.2.32 control used CUDA 0.1.81 and automatic PCIe tuning. The 0.2.37 candidates used official CUDA 0.1.89, `--pcie-frac 0.55`, `STRATA_PREFILL_LAYER_MAJOR=0` and effective fetch 2, with `--spec 3 --spec-min-p 0.5` or `--spec 4 --spec-min-p 0.65`. All used INT8 KV, context and prefill 4,096, `--conversation-cache-mib 0`, `--expert-cache auto`, 1,024 MiB of reserved VRAM, 6 GiB of headroom, zero arena wait, a CPU cap of 1,024 and uniform ranking. The W8A8 arms used an 11.77 GiB expert arena. A separate ablation on the same engine with MTP 3 and W8A8 recorded 1,847.15 tok/s on the exact path and 4,575.53 with fused kernels. This provides no evidence of a gain from Pilot's optional CUDA module.

Builder profile 7 used MTP 3, W8A8, PCIe 55%, CPU cap 1,024, fetch 0, a calibrated ranking, 4,526 slots and 7.61 GiB of partial residency. Five long inputs yielded medians of 4,850.50 prefill tok/s, 162.20 decode tok/s and 598 ms TTFT. The block counter stayed at zero. Insufficient MB data prevented ruling out file access. The profile failed one purchase question, the baseline used a different memory regime and calibration ended in `no_gain`. Profile numbering depends on fetch. Identify each arm by its parameters.

### Hardware diagnostics from this session

The full control requires at least 21,600 MiB of free RAM, 27,000 MiB of available commit and 10,500 MiB of free VRAM. The machine fell short on RAM. The first diagnostic CLI attempt stopped during loading with 3,067 MiB free. The second, with an 8 GiB reserve and automatic cache, stopped after 41/43 requests when available commit fell to 1,374 MiB during builds. The 12 long requests recorded 3,494.1 prefill tok/s, 60.93 decode tok/s, TTFT of 994.9 ms and total time of 3,082.4 ms. Partial residency of 7.68 GiB and 3,590 block reads changed the memory regime. The 811 acceptances across 1,210 proposals are aggregate counts. The incomplete diagnostic cannot establish an integration regression.

Daemon run M2 at 48b8073 confirmed Control 0.2.37, CUDA 0.1.89, Q3_K, MTP 3, minimum 0.5, INT8 KV, context 4,096, chunk size 1,024 and a VRAM reserve of 1,024 MiB. With a copy of the manual profile and 12 GiB of headroom, startup took 146.20 s including verification and preparation. Six q53 requests produced 512 tokens. Each of three repeats reused 36 tokens. The engine accepted 228 of 397 proposals including 0/2 from suffix drafting. The single long request had 2,774 fresh tokens, 128 outputs, 830.7 prefill tok/s, 65.7 decode tok/s, first text at 3,375 ms and total time of 5,313 ms. The engine used mmap and recorded 35,936.3 MB accessed with zero blocks. That figure measures logical file access and may include OS cache hits. The session ended in `stopped`.

In M2 and Q1, Control migrated the uniform ranking to the calibrated ranking before reaching `ready`. Both final copies matched the distributed STRP. This did not demonstrate learning. The original data remained unchanged. Since 4092ed1, Builder recognizes MB read even with a zero block count. Revisions 74d7724 and b49099a preserve the existing Windows ranking from setup onward and include its SHA-256 in comparisons and drafting decisions. The manual profile retains priority.

With Strata running directly through Control, Q1 stopped after five requests with 2,815 MiB free RAM. A subsequent check found a changed ranking hash and aborted before loading. Q3 used an isolated copy held constant across arms, `--mmap-experts`, `--resident-budget-gib 1`, `STRATA_UNBUFFERED_LOAD=1` and 12 GiB of headroom. The effective budget fell to zero GiB with 4,194 slots and fetch off. The log confirmed 40/40 fused layers, W8A8 and MTP 4 at 0.65. Startup took 37.17 s. The I/O counter reached 204,107 blocks and 323,709.9 logical MB. The monitor recorded peaks of 10,804 MiB VRAM, 23,351 MiB RAM, 43,904 MiB commit and 56 °C.

Q3 completed 53/53 q53 requests, with 49 requests free of reuse and 108 reused tokens across three repeats. Five long inputs produced 640 output tokens. Medians were 825.45 prefill tok/s, 47.5 decode tok/s, 3,392 ms to both first token and first text and 5,718 ms end to end. Excluding warm-up, the engine accepted 3,187/4,481 MTP and 175/278 suffix proposals. Strict scoring recorded 3/24 quality checks, 6/12 routine checks and 0/7 valid JSON outputs. All seven JSON outputs had Markdown fences. Four also differed in content. Of 52 measured cases, 14 ended at the limit, including fixed-length outputs. Only one of 36 scored cases hit the limit. The rates do not qualify the integration to replace the previous profile. M2 and Q3 differ in chunks, ranking, strategy and residency.

### Follow-up with less memory

After builds ended, full-residency admission check F1 recorded 14,108 MiB free RAM, 20,196 MiB available commit and 11,144 MiB free VRAM. P1 also deferred the previous disk-based diagnostic with 20,197 MiB available commit against a required 21,600 MiB. Services from other sessions stayed running.

R1 reduced engine cache allocation by raising the VRAM reserve from 1,024 to 4,096 MiB. Admission for this configuration requires 13,500 MiB free RAM, 19,600 MiB available commit, 10,500 MiB free VRAM and a temperature below 75 °C. Supervision stops the process below 3,072 MiB of free RAM or available commit or at 85 °C. Sampling uses GlobalMemoryStatusEx and NVML every 400 ms. PCIe peaks are instantaneous rates. Page fault counters include soft faults and cannot establish disk paging volume.

To repeat R1, use the prepared 40-layer Q3_K with matching weight, PLE, MTP, tokenizer, executable and STRP hashes from the JSON evidence. Run GEN on the native engine with INT8 KV, `--expert-cache auto`, `--conversation-cache-mib 0`, `--max-context 4096`, `--prefill 4096`, `--vram-reserve-mib 4096`, `--mmap-experts` and `--resident-budget-gib 1`. Set `STRATA_RAM_KEEP_GIB=12`, `STRATA_ARENA_RAM_WAIT_S=0`, `STRATA_PREFILL_CPU_SHARE_MAX=1024`, `STRATA_UNBUFFERED_LOAD=1` and `STRATA_QWEN4_STRP_PROFILE=0`. Use temperature zero, seed 42, top_k 20, top_p 0.95 and reasoning off. Compare the SHA-256 of the compact JSON list of IDs and the output limits before pooling each case.

- A used the optimized 0.2.32 control, MTP 3 at 0.5, automatic PCIe tuning and FP16.
- B used 0.2.37, MTP 3 at 0.5, PCIe 0.55, `STRATA_PREFILL_LAYER_MAJOR=0` and `STRATA_PF_GEMM_W8A8=1`.
- C used B's parameters with MTP 4 and minimum probability 0.65.
- D used B's parameters with `STRATA_ADAPT_FETCH=0`, as in profile 7. The others requested 2. The shared uniform ranking differed from the calibrated ranking in profile 7.

Each process started with a 48-token warm-up followed by three long inputs of 2,774, 3,760 and 2,868 tokens with 128 outputs each, a Portuguese essay, a Python question from [q53](../../scripts/muse-rtx5070/mac/q53/prompts.json) and three short-answer checks. The Python test required the stream to contain only option C and the end token. Short answers used the original grader, which allows some punctuation. The essay had no automated score. Groups were small and I/O pressure differed from historical tests.

Eight processes in ABCDDCBA order completed 72 requests including eight warm-ups. The engine reused no tokens. Each group had six long inputs and 768 tokens generated and delivered across those long requests. The table gives long-request medians except for minimum–maximum ranges and scores. TTFT and time to first visible text matched. MTP and suffix acceptance counts cover all requests after warm-up.

| R1 · native CLI | Prefill tok/s (min–max) | Decode tok/s | TTFT ms | Total ms | Short answers | Strict Python | MTP | Suffix |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A · 0.2.32 optimized | 604.10 (562.79–677.67) | 15.45 | 5,228 | 12,974 | 6/6 | 2/2 | 457/798 | 25/61 |
| B · 0.2.37 MTP 3 | 804.36 (723.73–943.28) | 16.11 | 3,885 | 11,712 | 6/6 | 0/2 | 455/808 | 27/38 |
| C · 0.2.37 MTP 4 | 763.04 (710.66–968.07) | 15.64 | 3,898 | 12,020 | 6/6 | 0/2 | 458/774 | 22/41 |
| D · profile 7 parameters | 768.33 (730.48–957.06) | 16.07 | 3,873 | 11,692 | 6/6 | 1/2 | 438/799 | 22/37 |

Loading took 29.66 to 31.27 s. System peaks reached 9,285 MiB VRAM, 23,262 MiB RAM and 41,488 MiB commit. Maximum temperature was 56 °C. Available commit stayed at or above 5,792 MiB. Each process had 1,944 to 2,012 effective expert slots, 0.00 GiB in RAM and 126,936.5 to 142,896.1 MB of logical file access. The GPU lent 900 to 1,217 slots to prefill. The engine disabled fetch in all processes because of the residency regime. B and D therefore used the same strategy. Their difference cannot measure the effect of fetch. Differences in slot counts with `--expert-cache auto` further limit the comparison.

R1 applies only to this disk-backed configuration. It did not reproduce historical performance with a pinned arena. No arm qualified for a new automatic choice. In q53, Python list slicing passed, but the shared-reference answer was wrong even on content. Extraction by revision included a reversed charge, and the Portuguese grave-accent exercise repeated words outside the blanks. The Portuguese summary preserved the new date, location, registration and remote cancellation. Manual inspection left automated scores unchanged.

### Candidate daemon

Two independent starts of b49099a through the local Pilot API used an isolated manual profile at context 8,192 and then 4,096. On both starts, Control 0.2.37 confirmed CUDA engine 0.1.89, the same Q3_K, MTP 4 at 0.65, W8A8, chunk size 4,096, PCIe 0.55, 4,096 MiB GPU reserve, 12 GiB RAM headroom, unbuffered file access and zero GiB of experts in RAM. The profile and uniform ranking hashes stayed intact. The profile determined the strategy on both starts. The team verified the model and strategy after generation and confirmed shutdown in `stopped` with no active Strata child at the next admission.

| Window | Fresh tokens | Output tokens | Prefill tok/s | Decode tok/s | First text ms | Total ms |
|---|---:|---:|---:|---:|---:|---:|
| 8,192 | 2,774 | 128 | 843.6 | 27.3 | 3,390 | 7,984 |
| 8,192 | 5,526 | 128 | 867.0 | 21.8 | 6,485 | 12,266 |
| 4,096 | 2,774 | 128 | 653.6 | 23.9 | 4,359 | 9,609 |

Each row represents one measurement without reuse. Client TTFT matched first text. The 5,526-token input joined q53 prompts at indices 5 and 7 with a newline. Native and daemon counts matched. Each start also included three repeated requests with 36 cached tokens per request, excluded from the table. The daemon uses the chat route and its own Control session. This test cannot isolate transport overhead relative to GEN.

At 8K, 13 requests yielded 958 generated tokens, 461/719 accepted MTP proposals and 1,945 slots. Startup took 51.125 s including 10.787 s of preparation and 36.344 s of loading. At 4K, six requests yielded 512 generated tokens, 231/389 MTP acceptances and 2,055 slots. Startup took 41.532 s including 4.031 s of preparation and 35.566 s of loading. The 8K window used up to 9,238 MiB VRAM and 41,593 MiB system commit. These consecutive starts may have shared the Windows file cache.

Inspection of five format-constrained 8K cases found two correct multiple-choice selections with markup or extra text. The four Portuguese blanks included extra words. Both JSON responses contained Markdown and content errors. All five failed strict formatting. Throughput alone cannot support a quality claim.

### Drafting with Control 0.2.37

The [confirm plan](../../scripts/muse-rtx5070/runner/src/main.rs) ran six starts in this order — DFlash2, no drafting, MTP, MTP, no drafting, DFlash2. Each had eight requests including warm-up. Each strategy had 14 measured requests, 1,728 generated tokens, no prompt token reuse and four long inputs. The two long texts contained 2,868 and 2,773 input tokens with 128 output tokens each. The team checked request identities and budgets, engine logs, Control metrics and Rust client replay. The tests used the local Control server directly, bypassing the WebView.

All three strategies used the same uniform ranking, INT8 KV, a 4,096-token context and prefill chunk, a 4,096 MiB VRAM reserve, W8A8, PCIe 0.55, unbuffered mmap and zero GiB of residency. MTP used window 4 and a minimum of 0.65. DFlash2 used the Q4_0 selq4 helper, window 6, confidence 0.35, block-input and fallback disabled. The no-drafting check also excluded suffix and chaining. The table gives medians for long requests. Acceptance covers all measured requests with suffix counts separated.

| Strategy | Prefill tok/s | Decode tok/s | TTFT and first text ms | Total ms | Accepted / offered | Suffix | Slots per start |
|---|---:|---:|---:|---:|---:|---:|---:|
| DFlash2 | 745.64 | 18.75 | 3,840 | 10,609 | 723/1,938 | 36/40 | 2,040 and 2,037 |
| No drafting | 788.55 | 27.25 | 3,635 | 8,298 | 0/0 | 0/0 | 2,531 and 2,510 |
| MTP 4 | 739.82 | 21.10 | 3,882 | 9,899 | 744/1,302 | 28/55 | 1,976 and 1,960 |

Without drafting, the GPU held more experts and generation took less time in both orders. This observation applies only to the SSD-backed regime. The plan did not score general quality. In all six starts the JSON request reached its 160-token limit without producing valid JSON. Budgets stayed unchanged. The results do not justify automatic promotion.

## Contracts and distribution

The Metal guard runs only on Apple Silicon. Its calculation separates the initial budget from the arena floor and leaves KV unknown when verification is missing. The oMLX preview remains optional. The [M4 record](m4-validation-2026-12-26.json) shows zero generations for the full campaign. MLX shards were missing and `arena_floor` deferred all four Strata admissions. The oMLX CUDA helper lacked a paired comparison. WSL refused to enumerate distributions and Docker did not expose its Linux service.

Windows x64 keeps Control, the feed and Strata 0.2.37 components separate. Linux x64 and macOS ARM64 retain 0.2.32. The q4_lite package stayed in place because the version announced in [0.2.44](https://github.com/Niko1221/Strata/releases/tag/v0.2.44) applied to other engines. [llama.cpp v1.2.0](https://github.com/ggml-org/llama.cpp/releases/tag/v1.2.0) lacked the package set required to replace b9601. [Ollama 0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26) falls outside the 0.30.x range. MLX 0.33.0, oMLX 0.8.9, Tauri 2.13.1 and Tokio 1.55.0 remained pending dedicated qualification. The application retained Tauri 2.13.0 and Tokio 1.54.2.

The Ollama provisioner compares the five files pinned for 0.30.7 against official sizes and hashes, including cached copies. The WhatsApp bridge uses Baileys 7.3.1. An isolated test verified installation and cache reuse without contacting an account. RustSec 0.23.0 policy passed on all seven lockfiles after the version change, using database bc59f0e1a3b483937cc168f612e1fee83e0216ec without exceptions. Informational notices covered chrono and ttf-parser. All five production npm audits passed. Both DOM suites migrated to jsdom 29.1.1 and parse5 8.1.1 without changing the Studio bundle. Full audits of all five projects reported zero alerts after the two updates. Tests require Node 20.19+ in the 20 series or 22.13+ in the 22 series. Import failed on 20.18.3. CI uses the 22 series.

The direct Qwen3 0.6B test with llama.cpp b9601 Vulkan loaded 29/29 layers on the RTX in two processes. Streaming, cancellation, resumption, concurrency and a tool call passed. Five arithmetic answers were correct and all failed exact formatting. Markdown fenced the JSON. Two CPU starts with Ollama 0.30.7 confirmed streaming, model unloading and shutdown. One tool call and one JSON request passed. Both arithmetic answers gave equations where the task required a single integer. These engine checks did not qualify the desktop.

### Windows tests

Revision 45a5044 separates the identity used to compare prefill from the identity used to apply a result. Only chunk size and VRAM reserve may vary across script arms. Each profile must retain its full identity across repeats. A budget change after memory recovery invalidates the comparison. Engine Builder identifies the baseline before applying test settings in a private session. Manual selection and previous-profile recovery remain available.

The [structured results](rtx5070-validation-2026-12-26.json) include revisions, lockfile hashes and binary identities. The workspace and physical CUDA test cover b49099a. Revision aab2881 pins the CUDA module's line endings to LF to preserve the hash across fresh checkouts. UI suites use the environment updated at 48b8073.

| Local check | Result |
|---|---|
| Cargo workspace with `--locked` | 773 passed, zero failures and four opt-in tests |
| fmt, Clippy on all targets with `-D warnings`, standalone runner | Passed, including 32 runner tests |
| UI and Studio | 139 and 78 passed |
| Inference, Strata and calibration scripts | 110 passed |
| Daemon and workflow integration | Six tests plus smoke coverage of persistence, cycles, webhook, MCP and tools |
| Apple adapter, q53 protocol, WSP and Qwen | 53, 40, 29 and five tests passed |
| Security policy | 24 tests passed |
| Distribution, migration, plugins and presentation | 36 Python and 61 Node tests passed |
| Portable replay | 2,139 earlier records verified with no new inference |

On the first workspace run, a test that launches an invalid executable stalled on a Windows error dialog. The team stopped the test process and reran the entire suite with SetErrorMode in the test process, preserving the error assertion. CUDA hardware identification and the OCR download and offline reuse test passed separately. Replaying finalists requires a complete desktop campaign with the same kit. The available December campaign used kit 0.2.32, which is incompatible with the new runner. The 0.2.37 lab had no equivalent compiled finalists.

Two isolated daemon restarts with llama.cpp b9601 and Qwen3 0.6B returned four correct answers by content. Both arithmetic answers failed strict formatting. The test verified the executable, the model on the command line and child termination after each daemon exited. Ollama 0.30.7 on CPU also ran twice through the daemon. The team checked the model digest and unloading. Both numeric answers were correct but failed strict formatting. Concurrent builds during these functional tests ruled out ranking engines by latency. With Strata 0.2.37, cancellation during loading returned HTTP 503 with an explicit cancellation message and state `stopped`.

### Installer, launch and publication

The desktop crate passed fmt, strict Clippy and the main window's IPC isolation test. The Tauri 2.13.0 build of b49099a produced a 30,635,517-byte NSIS 0.2.0 AMD64 installer. The llama.cpp CPU package passed verification of 31 files. Local extraction checks covered 35 installer files and CRC and SHA-256 verification of 37 portable ZIP entries. Three NSIS marker bytes distinguished the extracted executable from the original. The team assembled the ZIP from the extracted files for inspection without running an upgrade. The executable includes local build paths. These binaries are private and unsuitable for distribution. The pipeline must rebuild them on clean runners.

The previous 0.1.8 portable version failed to launch WebView2 159.0.4402.78 when the graphics process was denied access (0xC0000022). Software rendering in a private profile also failed. The candidate failed at both 48b8073 and b49099a. In the final dump, Crashpad reported “GPU process isn't usable” in gpu_data_manager_impl_private.cc:406. The team could not confirm NTSTATUS on that run. The failure preceded the daemon connection. The isolated window closed and the active 0.1.6 installation remained untouched.

At the time of this record, the remote remained at e283f62 on main and daaa582 on the Mac integration branch. GitHub write access was unavailable. Pending work included publishing the branch, opening the PR, running Runtime release with `publish=false` on all four targets, installation, upgrade, generation through the UI, reopening and verification of the final SHA on main. This candidate had no tag or distribution.
