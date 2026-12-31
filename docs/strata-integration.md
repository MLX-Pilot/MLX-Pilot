# Managed Strata inference

[Português (Brasil)](strata-integration.pt-BR.md) · [Independent CUDA benchmark](integration/rtx5070-synthetic.md) · [Historical prefill results](integration/rtx5070-prefill.md)

## Architecture decision

MLX-Pilot runs the pinned Strata release as an optional sidecar owned by the Rust daemon. The Tauri interface uses the daemon's existing local API. The daemon registers Strata through `ModelProvider`, uses catalog artifacts directly, adapts OpenAI Chat Completions responses and SSE to the existing chat contracts, and routes explicit `strata::` model IDs to the managed engine. The Agent reuses the same provider for tool-enabled inference. Context budgeting, session history, tool execution and fallback remain decisions in MLX-Pilot. [Provider contract](../crates/core/src/lib.rs) · [Provider and routing adapter](../crates/daemon/src/strata.rs) · [Agent architecture](agent_architecture.md)

Upstream builds C++20 model-specific executables and CUDA, HIP, Metal and experimental SYCL targets through CMake. Its Python Control package handles hardware probing, acquisition, run profiles, HTTP and supervision. The engine owns tensor loading and computation, expert caching and offload, KV cache and supported drafting. The desktop monitors those components and provides workflows around them. The inspected CMake targets and release bundles exposed internal libraries and executable contracts. They did not expose a versioned public Strata Rust SDK or a C ABI for embedding inference. [Pinned engine build](https://github.com/Niko1221/Strata/blob/v0.2.37/engine/CMakeLists.txt) · [Source installation](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/SOURCE_INSTALL.md) · [Technical details](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/DETAILS.md)

| Option | Decision and trade-off |
| --- | --- |
| Link against the engine | Rejected. MLX-Pilot would need to bind private engine interfaces, package each native toolchain, and share a process with GPU failures. |
| Own the foreground Strata process | Selected. Upstream selects and prepares the engine for the device. The daemon owns the process, credentials and API adapter. The trade-off is a separate Python control process and HTTP boundary. |
| Connect to a separate Strata instance | Deferred. Useful for operators who manage their own service, but it leaves lifecycle and package verification outside MLX-Pilot. |

## Verified release and notices

Windows x64 pins [Strata v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37), Control 0.1.89 and the corresponding signed feed. Linux x64 and macOS ARM64 retain [Strata v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) and Control 0.1.82. The Metal startup estimator targets engine 0.1.81. The Mac Control archive must report commit `99c01cf004ee0a05b36e8a26722b5b5bb1c3888c`.

The daemon [pins the size and SHA-256](../crates/daemon/src/strata_runtime/release.rs) of each archive and both files of the corresponding signed feed.

| Control archive | Bytes | SHA-256 |
| --- | ---: | --- |
| `strata-control-0.1.89-windows-x86_64.zip` | 64,031,496 | `602ee382f29b16cde739b5c5712222337a727c2994481b2fdb2a993a894f128a` |
| `strata-control-0.1.82-linux-x86_64.tar.gz` | 96,800,748 | `3a10b3950841a2cee7ac68306800225d0998bb2e80418929f0db58f047f2b3fa` |
| `strata-control-0.1.82-macos-arm64.tar.gz` | 43,972,019 | `74275599041b377ea519690dbffa21db7af752bc23e0f4a12238e056403adf71` |

Before extraction, the daemon verifies each archive's length and SHA-256. It checks archive paths and file types, preserves safe relative Unix links and stages Control on the target filesystem. Every platform requires the pinned `VERSION`, Python interpreter and entry points. Windows and Linux also check the component, version and target in `BUNDLE.json`. The macOS archive omits that file, so the daemon checks `COMMIT` instead.

The daemon also checks the size and SHA-256 of the feed and [detached signature](https://github.com/Niko1221/Strata/releases/download/v0.2.37/strata-feed.json.sig). Control verifies the signature before resolving package URLs. On a Windows RTX 5070 with a compatible driver, the pinned feed selects `strata-q4-lite-0.1.89-windows-x86_64-cuda-cuda13.tar.gz` for Qwen4. The component contains the main `strata.exe` engine. The MLX-Pilot installer leaves runtime and model acquisition to the daemon and preserves the global `PATH`. [Upstream verification](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/SAFETY.md)

**Updates are manual.** Installing or starting Strata from MLX-Pilot provisions only the pinned release for this platform, even if a newer version is available on GitHub. On Windows x64, Control, feed and engine use `control-v0.2.37`, `feed-v0.2.37` and `components-v0.2.37` under the managed Strata directory. Earlier releases stay in separate directories. Leave these directories under daemon control. A separate `strata update` command is unnecessary.

For a future upgrade, review the new release, verify the Control archives, feed, signature and engine versions, update the pins and tests together, then build and qualify the daemon in an isolated data directory. Repeat hardware calibration before applying a new recommendation. Check `GET /runtime/strata` after installation for `version: "v0.2.37"` on Windows x64 and `v0.2.32` on Linux x64 and macOS ARM64.

The upstream MIT notice is installed beside the portable Control files. Those archives retain their Python runtime, wheel metadata and third-party notices. The engine packs retain the upstream notices for included native components. Model licenses apply independently. [Third-party attribution](third-party/strata.md) · [Strata MIT license](third-party/Strata-LICENSE.txt)

## Runtime and model contract

Install Strata in MLX-Pilot's runtime settings, open the installed models list, and select Strata for a compatible artifact. The artifact must be in the local model or Hugging Face downloads directory. The standard compatibility review runs `strata models import PATH --plan --output json`. This is read-only. It reports such evidence as GGUF metadata, a known native model layout, incomplete shard sets and incompatible quantization. A plausible file set remains a warning until the version, hardware and model pass native startup. It does not add a second physical copy of the catalog weights. Strata writes prepared data and run profiles into its private directory. Some formats need separate auxiliary files or additional Strata-generated artifacts. [Pinned terminal CLI](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/TERMINAL.md)

Model startup uses the packaged `setup.py` in Control mode with `--yes --no-start --no-browser`. The daemon runs the resulting profile using the packaged Python interpreter and `strata.py serve`. Its ready-file and authenticated model discovery establish readiness. The sidecar listens on an ephemeral loopback port and the daemon keeps the API key in memory. `--offline` disables remote image fetches and MCP or tool subprocesses. The daemon cancels an active installation or preparation when Stop is requested, asks the server to unload its model on normal stop and reaps the owned child process. An exited process becomes failed and a later explicit start can retry. STDOUT and STDERR are captured in individual run files, and preparation logs stay with the model profile.

The [Control launcher](../crates/daemon/src/strata_runtime/control_launcher.py) runs outside the verified archive. It rejects other feed sources during setup and CLI use. After Control verifies the cached feed, the launcher resolves relative asset URLs against the exact release. On Windows it also keeps hardware probes and other Control subprocesses from opening console windows.

| Upstream API | MLX-Pilot usage |
| --- | --- |
| `GET /health`, `GET /v1/models`, `GET /v1/models/{id}` | Runtime health, model identity and available model capabilities. |
| `POST /v1/chat/completions` | Shared chat request mapping, tool results, and streaming deltas for answer text and reasoning. Usage and finish reason are read from the upstream response. |
| `GET /props`, `GET /status`, `GET /slots`, `GET /metrics`, `GET /metrics/prometheus` | Status, live slot and diagnostic surfaces verified in upstream. The daemon exposes available JSON metrics. |
| `POST /v1/load`, `POST /v1/unload` | Upstream controls for the configured model. The daemon uses unload for its owned runtime. |
| `POST /v1/responses`, `POST /v1/messages` | Upstream alternatives. MLX-Pilot uses OpenAI Chat Completions for this adapter. |

The primary daemon endpoints are `GET /runtime/strata`, `POST /runtime/strata/install`, `POST /runtime/strata/start`, `POST /runtime/strata/stop`, `GET /runtime/strata/metrics` and `GET /runtime/strata/capabilities`. The ordinary `/models`, `/chat`, `/chat/stream` and `/agent` endpoints retain their request shapes. [Pinned server API](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/DETAILS.md#using-it) · [MLX-Pilot runtime routes](../crates/daemon/src/lib.rs)

### Reasoning in Chat

The managed Qwen4 profile leaves effort at the [model default](https://huggingface.co/Qwen/Qwen4-35B-A3B), `high`. Select `off`, `low`, `high` or `xhigh` for one turn with `options.reasoning_effort`. Strata accepts named levels on the request and a boolean template switch for direct answers. Streaming separates `thinking_delta` and `answer_delta`. The hardware smoke test explicitly disables thinking on Strata requests to preserve the direct-answer benchmark.

## Qwen4-35B-A3B on Windows x64 in v0.2.37

### Weights and disk space

Compact and Balanced v3 use the same local filenames as v2. Control accepts both generations, so upgrading the runtime alone leaves existing weights in place. The v3 model files are 15,262,613,504 bytes for Compact and 24,869,666,816 bytes for Balanced. Compact v3 with PLE-Q4 totals 26,782,839,792 bytes before tokenizer files and preparation. Keep the tokenizer beside the pack and record the model hash before comparing runs. [Control file names, sizes and hashes](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/qwen4_family.py#L1532-L1555)

The four locally recognized [ISTA-DASLab K-quants](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/tree/fb2076cf859b596140ca665b2f51b4d5ed91568d) use the [GGUF descriptions in Control](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/qwen4_family.py#L1836-L1855). The [original v0.2.32 estimates](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) use decimal GB. The standard download includes the model, Q8_0 word table and picture reader. The Q3_K shard includes its MTP layer. Allow additional space for local preparation and context memory.

| Build | Model file | Standard download | RAM + graphics memory | Suggested VRAM |
| --- | ---: | ---: | ---: | ---: |
| `GSQ-RCO-Q3_K_XXS` | 14.46 GB | 37.1 GB | 36.2 GB | 16 GB |
| `GSQ-RCO-Q3_K` | 16.61 GB | 39.3 GB | 38.4 GB | 16–24 GB |
| `GSQ-RCO-Q3_K_XL` | 18.77 GB | 41.4 GB | 40.5 GB | 24 GB |
| `GSQ-RCO-Q4_K_S` | 20.92 GB | 43.6 GB | 42.7 GB | 24 GB or more |

Strata also tested 12 GB cards with some experts streamed from system RAM. Heavy streaming can require about 64 GB of host RAM. The [shared PLE table](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) is 21.76 GB in Q8_0 or 40.96 GB in optional BF16. Choosing BF16 adds about 19.2 GB to a fresh download. If Q8_0 is already installed, reserve the full 40.96 GB for the second table.

### Selecting a local K-quant

1. Keep the first shard under its published name, for example `Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf`. Put the shared `Qwen4-35B-A3B-ngram-Q8_0.gguf` next to it. To use full precision, put `Qwen4-35B-A3B-ngram-BF16.gguf` beside the model in a folder without the Q8 table. Control prefers Q8 when both are present.
2. For images, put the matching `mmproj-Qwen4-35B-A3B-BF16.gguf` or `mmproj-BF16.gguf` in the same directory. The native Vision pack belongs to the .strata models.
3. Select the first shard in the model library and choose Strata. The compatibility preview uses `strata scan --verify size`. At startup, the daemon requires a matching SHA-256 from `strata scan --verify sha` for the selected files. The initial scan can take time because Control reads the other recognized model files in that directory too. Keep unrelated models in separate directories.
4. Check `GET /runtime/strata` for the actual variant, context, PLE and drafting choices. To use the local drafting policy or request DFlash2, see [drafting configuration](strata-drafting.md).

### Apple Silicon startup cache

For managed Qwen4 GGUF profiles with a ranked expert list, MLX-Pilot converts Control's automatic Metal startup cache to a byte budget in the temporary launch profile. The Metal window still chooses its own arena. `GET /runtime/strata` reports the plan under `launch_profile.metal_expert_cache` and, when the current startup log is available, the observed cache and arena under `launch_profile.metal_observed`. See the [policy and M4 validation commands](strata-metal-cache.md) for units, manual overrides and the direct Control benchmark.

### Engine and platform differences

- CUDA, HIP, SYCL and Metal use the [main `strata` engine for Qwen4](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/qwen4_family.py#L407-L410). Upstream still calls the package `strata-q4-lite`.
- On Windows with CUDA, the daemon sets `STRATA_PREFILL_LAYER_MAJOR=0` in each disposable `GSQ-RCO-Q3_K` launch profile. A long prompt exposed a CUDA memory access failure with layer-major prefill on the RTX 5070. The workaround covers reference runs, calibration and ordinary inference. It leaves the saved profile and other variants unchanged.
- The [runtime calibration](../crates/daemon/src/engines/tuning.rs) compares Q3_K launch settings with the official executable and one 4,096-token context. It tests prefill size, GPU memory reserve, CPU participation, PCIe transfer fraction, adaptive expert fetching, W8A8 and MTP depth and confidence. A recommendation requires manual application. Compiling a custom CUDA module is a separate option.
- `STRATA_PCIE_FAST_LINK=1` opts into [Strata's fast-link heuristic](https://github.com/Niko1221/Strata/blob/v0.2.37/engine/include/strata/core/pcie_share_rule.hpp#L65) in the daemon environment. An explicit `--pcie-frac` takes precedence. Keep this setting constant across a calibration run. For DFlash 2 availability, see [local drafting calibration](strata-drafting.md).

### Published benchmarks

For the Windows RTX 5070 with 12 GB, [Strata v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) reports 1,431.2 prefill tokens/s and 111.5 decode tokens/s on its Compact v3 CLI workload with PLE-Q8_0, up from 223.4 and 47.2. These figures apply to those weights and that workload. Measure Q3_K separately with identical prompts, cache conditions and generation settings.

#### Historical v0.2.32 benchmarks

Strata reports 756 decode tokens/s on an RTX 5090 with a pre-release Q3_K_XXS and 10,759 prefill tokens/s on Q4_K_S with a 16K prompt. Its RTX 5070 measurements for Compact v3 improved from 510 to 3,287 prefill tokens/s and from 31.9 to 159.8 decode tokens/s at 4K when switching engines.

On the Radeon AI PRO R9700, Strata reports 109.6 to 150.5 decode tokens/s after a 16K prompt with GSQ-RCO IQ3_S and MTP. With 64 concurrent chats, aggregate throughput rose from 183 to 597 tokens/s. The RX 6700 XT result of 68.4 to 89.7 tokens/s used IQ2_S and a 1K prompt.

In a separate 5,760-token quality test, Compact's top-1 agreement with the BF16 model rose from 89.3% for v2 to 94.6% for v3. These are [upstream measurements](https://github.com/Niko1221/Strata/releases/tag/v0.2.32). The [MLX-Pilot measurements below](#windows-rtx-5070-results) used an earlier engine and Compact v2.

## Hardware qualification

On the RTX 5070, use current drivers satisfying the pinned CUDA 13 engine requirements. On the Mac Mini M4, use the ARM64 Control package and allow room for the Metal preparation files as well as the model weights and context. In both cases, start with a 4K text profile and verify model identity, a deterministic short answer, SSE, cancellation and a normal stop before measuring longer requests. Run each backend with the same prompt file, generation limit, context, temperature and comparable weights. Collect time to first token from the first content delta and use upstream timing fields for prefill and decode when present. Record the model hash, context, GPU driver, RAM and VRAM and whether the model cache was cold for each run. Hardware validation on one engine or quantization does not establish parity with another.

The runtime currently manages one model at a time. Changing the active model or its context requires stopping the existing instance. A new profile defaults to 4,096 context tokens and one slot. The runtime accepts requests for 4,096 to 131,072 context tokens, subject to the model and machine limits Strata reports. Image input requires a verified vision component and a profile that enables it. Automatic retry with exponential backoff, migration of existing external runtimes and throughput parity across macOS, Linux and Windows require separate implementation or qualification. Strata embeddings are not wired in. A successful plan is evidence of an artifact format the upstream recognizes, and the engine can still reject it at load time.

For Qwen4 35B A3B, see [local drafting calibration](strata-drafting.md) to compare off, MTP and compatible DFlash2 runs for a specific machine, model and context.

### Reproduce the hardware test

Start MLX-Pilot with the model folder visible to the catalog. Run the harness against its local daemon.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model qwen4-35b-a3b/Qwen4-35B-A3B-Compact.strata --context 4096 --repeats 3 --max-tokens 64
```

Repeat with `--context 8192`, `16384` or `32768` and a corresponding `--prompt-file` to exercise longer context. Stop the model between runs. Use `--compare` with a qualified backend model ID and configure the comparator to the same context and generation settings before measuring.

### Windows RTX 5070 results

This historical MLX-Pilot test used the RTX 5070 with 12 GB VRAM, 32 GB host RAM, CUDA 13 Q4-lite `0.1.77`, Compact v2 with PLE-Q4, one slot and 4,096 context tokens. The app-installed Control was `0.1.78` from release `v0.2.29`. Installation took 32.6 s. The first managed start, including preparation and validation, took 174.2 s. The three measured streams followed one warm-up, under concurrent desktop load.

The Compact v2 model and PLE-Q4 table totaled 23,009,555,440 bytes before tokenizer files and metadata. The test used the Apache-2.0 snapshot `7075570aadec5c33168c9295521d032bc2b83c48`. The base weights and PLE files have SHA-256 values `57bd0ebba1813cbbc0677803fe63ea35a09bb6131273da765a8a2dde979a4829` and `2d98fe1c307fa80497dfc5e10ac47afddee0154a210f420431fe51831cda2c60`, respectively. [Pinned model files](https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/tree/7075570aadec5c33168c9295521d032bc2b83c48) · [Historical Qwen4 requirements](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/QWEN4_35B.md) · [Further RTX 5070 measurements](strata-performance-rtx5070.md)

| Client measurement | P50 | P95 | P99 |
| --- | ---: | ---: | ---: |
| First output | 413 ms | 445 ms | 445 ms |
| Complete response | 5,312 ms | 7,062 ms | 7,062 ms |

Warm decode rates derived from the 64-token responses ranged from 9.52 to 13.08 tokens/s. The Windows smoke also exercised nonstreaming chat, preparation cancellation, active stream disconnect followed by a successful request, tool-call output against the upstream server, and shutdown. The percentiles describe these three samples. Comparable models and longer-context measurements remain to be tested on each backend.

After the console fix, a separate run of the final Windows daemon started the same 4K model in 59.7 s, returned `PING` in 2.1 s and stopped both test listeners. The observer sampled the processes 193 times during startup and inference and detected zero visible test windows.

## Acceptance status

The inference and lifecycle measurements below refer to v0.2.29. The v0.2.37 checks cover archive integrity, package layout, the signed feed, Windows CLI argument availability and a local Q3_K file scan by size. Qualify inference separately on each target machine.

| Area | Evidence and remaining qualification |
| --- | --- |
| Registration, setup, lifecycle and Windows use | The daemon installed Control 0.1.78, started the signed CUDA engine, served the Compact model, reported health and stopped its process. A Windows subprocess regression exercises console suppression with the packaged Python. |
| Compatibility and shared storage | The pinned upstream planner reviews the file set. The UI saves a choice per catalog entry, and the native test reused the verified files in place. Sharing with Ollama depends on whether both engines expose compatible artifacts. |
| Inference and observations | Chat, incremental SSE, cancellation, token counts, finish reason, local transport and live telemetry were exercised. The client supports OpenAI-style tool calls and JSON-object requests. Qualify Vision and arbitrary JSON Schema requests separately. |
| Recovery and tuning | Start can retry a stopped or failed owner. Install and preparation are cancellable. Context overrides are validated. Automatic restart with exponential backoff, accelerator overrides and external runtime connections remain open. |
| Platforms | Windows x64 with CUDA was exercised with Compact v2. The Windows x64 Control 0.1.89 package matched its SHA-256 pin. Linux and macOS retain the earlier Control. |
| Test and source coverage | Runtime installer and lifecycle tests, daemon API tests, desktop E2E tests and the hardware smoke harness accompany the source. Longer contexts, prolonged load and comparative benchmarks require distinct runs. |

Runtime provisioning is in [strata_runtime.rs](../crates/daemon/src/strata_runtime.rs) and [its release module](../crates/daemon/src/strata_runtime/release.rs). Inference, catalog compatibility, preferences, and the daemon adapter are in [strata.rs](../crates/daemon/src/strata.rs). User controls are in [the desktop interface](../apps/desktop-ui/ui/app.js). Reproduction code is in [the hardware smoke harness](../scripts/strata-hardware-smoke.mjs) and [the daemon contract test](../scripts/tests/strata-daemon.test.mjs).
