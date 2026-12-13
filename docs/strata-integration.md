# Managed Strata inference

## Architecture decision

MLX-Pilot runs the pinned Strata release as an optional sidecar owned by the Rust daemon. The Tauri interface uses the daemon's existing local API. The daemon registers Strata through `ModelProvider`, uses catalog artifacts directly, adapts OpenAI Chat Completions responses and SSE to the existing chat contracts, and routes explicit `strata::` model IDs to the managed engine. The Agent reuses the same provider for tool-enabled inference. Context budgeting, session history, tool execution and fallback remain decisions in MLX-Pilot. [Provider contract](../crates/core/src/lib.rs) · [Provider and routing adapter](../crates/daemon/src/strata.rs) · [Agent architecture](agent_architecture.md)

Upstream builds C++20 model-specific executables and CUDA, HIP, Metal and experimental SYCL targets through CMake. Its Python Control package handles hardware probing, acquisition, run profiles, HTTP and supervision. The engine owns tensor loading and computation, expert caching and offload, KV cache and supported drafting. The desktop monitors those components and provides workflows around them. The inspected CMake targets and release bundles exposed internal libraries and executable contracts. They did not expose a versioned public Strata Rust SDK or a C ABI for embedding inference. [Pinned engine build](https://github.com/Niko1221/Strata/blob/v0.2.29/engine/CMakeLists.txt) · [Source installation](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/SOURCE_INSTALL.md) · [Technical details](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/DETAILS.md)

| Option | Decision and trade-off |
| --- | --- |
| Link against the engine | Rejected. MLX-Pilot would need to bind private engine interfaces, package each native toolchain, and share a process with GPU failures. |
| Own the foreground Strata process | Selected. Upstream selects and prepares the engine for the device. The daemon owns the process, credentials and API adapter. The trade-off is a separate Python control process and HTTP boundary. |
| Connect to a separate Strata instance | Deferred. Useful for operators who manage their own service, but it leaves lifecycle and package verification outside MLX-Pilot. |

## Verified release and notices

Stable Strata tag `v0.2.29` resolves to source commit `3f72fa282604d2405e00a73c928c5076bc0c0df0`. The release's terminal manifest selects Control `0.1.78` for Windows and Linux x64 and `0.1.77` for macOS ARM64. The archive `COMMIT` identifies the platform build source and can differ from the release tag. SHA-256 values were checked against both the release manifest and the downloaded bytes. [Pinned Strata release](https://github.com/Niko1221/Strata/releases/tag/v0.2.29) · [Install manifest](https://github.com/Niko1221/Strata/releases/download/v0.2.29/install-manifest.txt) · [Release checksums](https://github.com/Niko1221/Strata/releases/download/v0.2.29/SHA256SUMS.txt)

| Control archive | Build commit | SHA-256 |
| --- | --- | --- |
| `strata-control-0.1.78-windows-x86_64.zip` | `d0974216df54da94e980d64c046f3c1e2699414b` | `012ab7bbba0b38a5f1fec7d7a5bf902e6d3828bca35d6c20148a8f5cfc59ec0d` |
| `strata-control-0.1.78-linux-x86_64.tar.gz` | `3c18849d1ec6a9d737c05a691b0f339f502da6e5` | `5b240a63b304ef15f5d02eb7997ff4a3a58aaa01675b412de74243d9f169eaa8` |
| `strata-control-0.1.77-macos-arm64.tar.gz` | `c6957016d3345de2c4e1c8121cbf5f11dc6e0250` | `0bc5d71cad5a5a1ec324878bb16538413d9d5725e549c46a070baafdb90f7566` |

MLX-Pilot validates the package length and SHA-256 before extraction. It validates the path and type of archive entries, preserves safe relative Unix links, verifies the Control layout and version, and stages the bundle on the target filesystem before activation. The locally staged release feed and detached signature are pinned independently. The package's upstream verifier validates the signed feed and the hardware-selected engine artifact. There are no shell installers or global PATH changes. The ordinary MLX-Pilot installer does not carry the runtime or weights. [Runtime release pins](../crates/daemon/src/strata_runtime/release.rs) · [Upstream download and signature handling](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/SAFETY.md)

The upstream MIT notice is installed beside the portable Control files. Those archives retain their Python runtime, wheel metadata and third-party notices. The engine packs retain the upstream notices for included native components. Model licenses apply independently. [Third-party attribution](third-party/strata.md) · [Strata MIT license](third-party/Strata-LICENSE.txt)

## Runtime and model contract

Install Strata in MLX-Pilot's runtime settings, open the installed models list, and select Strata for a compatible artifact. The artifact must be in the local model or Hugging Face downloads directory. The compatibility review runs `strata models import PATH --plan --output json`. This is read-only. It reports such evidence as GGUF metadata, a known native model layout, incomplete shard sets and incompatible quantization. A plausible file set remains a warning until the version, hardware and model pass native startup. It does not add a second physical copy of the catalog weights. Strata writes prepared data and run profiles into its private directory. Some formats need separate auxiliary files or additional Strata-generated artifacts. [Pinned terminal CLI](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/TERMINAL.md)

Model startup uses the packaged `setup.py` in Control mode with `--yes --no-start --no-browser`. The daemon runs the resulting profile using the packaged Python interpreter and `strata.py serve`. Its ready-file and authenticated model discovery establish readiness. The sidecar listens on an ephemeral loopback port and the daemon keeps the API key in memory. `--offline` disables remote image fetches and MCP or tool subprocesses. The daemon cancels an active installation or preparation when Stop is requested, asks the server to unload its model on normal stop and reaps the owned child process. An exited process becomes failed and a later explicit start can retry. STDOUT and STDERR are captured in individual run files, and preparation logs stay with the model profile.

On Windows, the daemon launches both Control and its hardware probes without a console. A private Python launcher applies the Windows no-window flag to subprocesses created by Control, including NVIDIA probes during model preparation. It runs outside the verified upstream archive. [Windows launcher](../crates/daemon/src/strata_runtime/windows_no_console.py)

On Windows the daemon also suppresses console windows for subprocesses launched by the packaged Python runtime, including hardware probes. The daemon's GUI and HTTP responses remain the operator-facing controls.

| Upstream API | MLX-Pilot usage |
| --- | --- |
| `GET /health`, `GET /v1/models`, `GET /v1/models/{id}` | Runtime health, model identity and available model capabilities. |
| `POST /v1/chat/completions` | Shared chat request mapping, tool results, and streaming deltas for answer text and reasoning. Usage and finish reason are read from the upstream response. |
| `GET /props`, `GET /status`, `GET /slots`, `GET /metrics`, `GET /metrics/prometheus` | Status, live slot and diagnostic surfaces verified in upstream. The daemon exposes available JSON metrics. |
| `POST /v1/load`, `POST /v1/unload` | Upstream controls for the configured model. The daemon uses unload for its owned runtime. |
| `POST /v1/responses`, `POST /v1/messages` | Upstream alternatives. MLX-Pilot uses OpenAI Chat Completions for this adapter. |

The primary daemon endpoints are `GET /runtime/strata`, `POST /runtime/strata/install`, `POST /runtime/strata/start`, `POST /runtime/strata/stop`, `GET /runtime/strata/metrics` and `GET /runtime/strata/capabilities`. The ordinary `/models`, `/chat`, `/chat/stream` and `/agent` endpoints retain their request shapes. [Pinned server API](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/DETAILS.md#using-it) · [MLX-Pilot runtime routes](../crates/daemon/src/lib.rs)

### Reasoning in Chat

The managed Qwen4 profile leaves effort at the [model default](https://huggingface.co/Qwen/Qwen4-35B-A3B), `high`. Select `off`, `low`, `high` or `xhigh` for one turn with `options.reasoning_effort`. Strata accepts named levels on the request and a boolean template switch for direct answers. Streaming separates `thinking_delta` and `answer_delta`. The hardware smoke test explicitly disables thinking on Strata requests to preserve the direct-answer benchmark.

## Hardware qualification

The smallest native Qwen4 variant for this pinned runtime is Compact with PLE-Q4. Its two required payloads total 23,009,555,440 bytes plus tokenizer and metadata. The available test artifact is the Apache-2.0 snapshot `7075570aadec5c33168c9295521d032bc2b83c48`. The base weights and PLE files have SHA-256 values `57bd0ebba1813cbbc0677803fe63ea35a09bb6131273da765a8a2dde979a4829` and `2d98fe1c307fa80497dfc5e10ac47afddee0154a210f420431fe51831cda2c60`, respectively. Keep the snapshot's tokenizer files beside the pack. [Pinned model files](https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/tree/7075570aadec5c33168c9295521d032bc2b83c48) · [Upstream Qwen4 requirements](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/QWEN4_35B.md)

On the RTX 5070, use current drivers satisfying the pinned CUDA 13 engine requirements. On the Mac Mini M4, use the ARM64 Control package and allow room for the Metal preparation files as well as the model weights and context. In both cases, start with a 4K text profile and verify model identity, a deterministic short answer, SSE, cancellation and a normal stop before measuring longer requests. Run each backend with the same prompt file, generation limit, context, temperature and comparable weights. Collect time to first token from the first content delta and use upstream timing fields for prefill and decode when present. Record the model hash, context, GPU driver, RAM and VRAM and whether the model cache was cold for each run. Hardware validation on one engine or quantization does not establish parity with another.

The runtime currently manages one model at a time. Changing the active model or its context requires stopping the existing instance. A new profile defaults to 4,096 context tokens and one slot. The runtime accepts requests for 4,096 to 131,072 context tokens, subject to the model and machine limits Strata reports. Multimodal input, managed caller-controlled accelerator tuning, automatic retry with exponential backoff, automatic migration of existing external runtimes, and throughput parity across macOS, Linux and Windows require separate implementation or qualification. Strata embeddings are not wired in. A successful plan is evidence of an artifact format the upstream recognizes, and the engine can still reject it at load time.

For Qwen4 35B A3B, see [local drafting calibration](strata-drafting.md) to compare off, MTP and compatible DFlash2 runs for a specific machine, model and context.

### Reproduce the hardware test

Start MLX-Pilot with the model folder visible to the catalog. Run the harness against its local daemon.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model qwen4-35b-a3b/Qwen4-35B-A3B-Compact.strata --context 4096 --repeats 3 --max-tokens 64
```

Repeat with `--context 8192`, `16384` or `32768` and a corresponding `--prompt-file` to exercise longer context. Stop the model between runs. Use `--compare` with a qualified backend model ID and configure the comparator to the same context and generation settings before measuring.

### Windows RTX 5070 results

The managed test used the RTX 5070 with 12 GB VRAM, 32 GB host RAM, CUDA 13 Q4-lite `0.1.77`, Compact with PLE-Q4, one slot and 4,096 context tokens. The app-installed Control was `0.1.78` from release `v0.2.29`. Installation took 32.6 s. The first managed start, including preparation and validation, took 174.2 s. The three measured streams followed one warm-up, under concurrent desktop load.

| Client measurement | P50 | P95 | P99 |
| --- | ---: | ---: | ---: |
| First output | 413 ms | 445 ms | 445 ms |
| Complete response | 5,312 ms | 7,062 ms | 7,062 ms |

Warm decode rates derived from the 64-token responses ranged from 9.52 to 13.08 tokens/s. The Windows smoke also exercised nonstreaming chat, preparation cancellation, active stream disconnect followed by a successful request, tool-call output against the upstream server, and shutdown. The percentiles describe these three samples. Comparable models and longer-context measurements remain to be tested on each backend.

After the console fix, a separate run of the final Windows daemon started the same 4K model in 59.7 s, returned `PING` in 2.1 s and stopped both test listeners. The observer sampled the processes 193 times during startup and inference and detected zero visible test windows.

## Acceptance status

| Area | Evidence and remaining qualification |
| --- | --- |
| Registration, setup, lifecycle and Windows use | The daemon installed the pinned Control, started the signed CUDA engine, served the Compact model, reported health and stopped its process. A Windows subprocess regression exercises console suppression with the packaged Python. |
| Compatibility and shared storage | The pinned upstream planner reviews the file set. The UI saves a choice per catalog entry, and the native test reused the verified files in place. Sharing with Ollama depends on whether both engines expose compatible artifacts. |
| Inference and observations | Chat, incremental SSE, cancellation, token counts, finish reason, local transport and live telemetry were exercised. The client supports OpenAI-style tool calls and JSON-object requests. Multimodal input and arbitrary JSON Schema requests through MLX-Pilot remain open. |
| Recovery and tuning | Start can retry a stopped or failed owner. Install and preparation are cancellable. Context overrides are validated. Automatic restart with exponential backoff, accelerator overrides and external runtime connections remain open. |
| Platforms | Windows x64 with CUDA was exercised. The Linux x64 and macOS ARM64 Control packages were verified against their SHA-256 pins. Native hardware execution on those platforms remains open. |
| Test and source coverage | Runtime installer and lifecycle tests, daemon API tests, desktop E2E tests and the hardware smoke harness accompany the source. Longer contexts, prolonged load and comparative benchmarks require distinct runs. |

Runtime provisioning is in [strata_runtime.rs](../crates/daemon/src/strata_runtime.rs) and [its release module](../crates/daemon/src/strata_runtime/release.rs). Inference, catalog compatibility, preferences, and the daemon adapter are in [strata.rs](../crates/daemon/src/strata.rs). User controls are in [the desktop interface](../apps/desktop-ui/ui/app.js). Reproduction code is in [the hardware smoke harness](../scripts/strata-hardware-smoke.mjs) and [the daemon contract test](../scripts/tests/strata-daemon.test.mjs).
