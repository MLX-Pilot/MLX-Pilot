<p align="center">
  <img src="apps/desktop-ui/ui/assets/mlxpilot-banner.svg" alt="MLX Pilot — Orbital Command" width="720" />
</p>

# MLX Pilot development guide

English · [Português (Brasil)](README_DEV.pt-BR.md)

[App documentation](README.md) · [Interface language](README.md#interface-language)

MLX Pilot runs local language models with a multi-provider Rust backend.
- MLX (Apple Silicon)
- Bundled llama.cpp (cross-platform through a daemon-managed `llama-server`)
- Ollama (optional compatibility provider)

It also offers model discovery and downloads and a Tauri desktop interface.

The [Orbital Command visual identity guide](docs/brand-identity.md) covers local fonts and generation of SVGs, PNGs, and native icons.

---

Use the [local inference benchmark guide](docs/benchmark-inferencia.md) to compare two engine builds on the same machine. It includes offline tests and commands for Windows with an RTX 5070 and macOS with an M4. For direct CUDA, use the [synthetic workload and Codex validation commands](docs/integration/rtx5070-synthetic.md).

## Core concepts

### What is a daemon?

A daemon is a background process that waits for requests. In this project, the daemon serves local HTTP at `127.0.0.1:11435` by default and exposes endpoints including `/health`, `/models`, `/chat`, and `/catalog/...`.

### Project layers

1. Backend (Rust)
   - HTTP server with health, model, chat, and catalog endpoints.
   - Dynamic routing to inference providers.

2. Remote catalog
   - Hugging Face integration for search, model details, and downloads.

3. Desktop interface (Tauri)
   - Native application with Chat and Models tabs.

### Cargo workspace

The repository contains a Rust workspace with core, provider, and daemon crates, alongside the desktop app.

---

## Core API and providers

The Rust HTTP daemon exposes these endpoints.

- `GET /health`
- `GET /models`
- `POST /chat`
- `POST /chat/stream`
- `GET /catalog/sources`
- `GET /catalog/models`
- `POST /catalog/downloads`
- `GET /catalog/downloads`
- `GET /catalog/downloads/{job_id}`

The MLX provider runs local models through its CLI, `mlx_lm.generate` by default.
The bundled llama.cpp provider uses a daemon-managed `llama-server`.
The optional Ollama provider connects on demand. The Tauri desktop app serves a static frontend.

### On-demand providers

`GET /health`, `GET /runtime/startup`, `GET /models`, `GET /models/all` and `GET /agent/providers` read state without connecting to Ollama. The daemon can report `daemon_ready: true` with `provider_ready: false`. At startup, `app_ready` allows the interface to open while the engines are `idle`. The model list includes local files and cached Ollama entries. A listed model may still need loading and warmup.

Both POST routes require a JSON body with a single target `provider` (`llamacpp`, `mlx` or `ollama`). Each returns a snapshot. Read the selected entry in `providers` until its preparation ends. Use the actual daemon port.

| Operation | Route | Example body |
|---|---|---|
| Prepare the llama.cpp executable before the first request | `POST /runtime/startup/retry` | `{"provider":"llamacpp"}` |
| Connect to the configured Ollama runtime | `POST /runtime/startup/retry` | `{"provider":"ollama"}` |
| Authorize this managed installation | `POST /runtime/startup/retry` | `{"provider":"ollama","install":true}` |
| Cancel preparation of that provider | `POST /runtime/startup/cancel` | `{"provider":"ollama"}` |

Ollama is optional. If the provider reports `install_required`, present `install_version`, `install_size_bytes` (when available) and `install_path` for approval before sending `install:true`. An unavailable external endpoint stays selected. Explicit Ollama requests do not switch engines on failure.

Read `reasoning_levels` and `reasoning_default` from `GET /models` or `GET /models/all` for each local model. Send one advertised value as `options.reasoning_effort` to `/chat` or `/chat/stream`. Omit it for the engine default. The legacy boolean `options.thinking` must be used alone. The daemon rejects unsupported effort levels before inference. See the [model and engine profiles](crates/daemon/src/reasoning.rs).

For a local GGUF, copy its exact `id` from `GET /models`. In automatic mode, llama.cpp IDs start with `llama::`. The first request prepares the engine and loads that model. Use `POST /chat` for one JSON response or send the same body to `POST /chat/stream` for incremental NDJSON.

```bash
curl -N http://127.0.0.1:11435/chat/stream \
  -H 'Content-Type: application/json' \
  -d '{"model_id":"llama::example.gguf","messages":[{"role":"user","content":"Say hello."}]}'
```

The daemon translates llama.cpp SSE into newline-delimited events. Keep `thinking_delta` separate from `answer_delta`. Check the HTTP status before reading and require a successful `done` event. Treat `error` or premature EOF as interruption. Closing the stream cancels the individual request. The desktop uses **Stop generation** or **Ctrl+.**, saves a nonempty partial answer once with `metadata_json.chat_interrupted=true`, and never resubmits that prompt automatically.

---

## Repository structure

```text
mlx-ollama-pilot/
|-- Cargo.toml
|-- crates/
|   |-- core/
|   |-- providers/
|   |   |-- mlx/
|   |   |-- llamacpp/
|   |   '-- ollama/
|   '-- daemon/
|-- apps/
|   '-- desktop-ui/
|       |-- ui/
|       '-- src-tauri/
'-- scripts/
```

| Path | Responsibility |
|---|---|
| `crates/core` | Domain contracts, including types, errors, and the `ModelProvider` trait. |
| `crates/providers/mlx` | MLX provider. |
| `crates/providers/llamacpp` | Bundled llama.cpp provider. |
| `crates/providers/ollama` | Ollama provider. |
| `crates/daemon` | Main HTTP server. |
| `apps/desktop-ui` | Tauri desktop app and frontend. |
| `scripts` | Convenience scripts for macOS and Linux (`run-desktop.sh` and `stop-daemon.sh`). |

---

## Requirements

### General requirements

- Rust 1.100.1 via `rustup` (the version used to build 0.1.5)
- For MLX, Python with `mlx-lm` in the daemon's environment
- Local models

### Windows

Install Rust and Visual Studio Build Tools.

```powershell
winget install -e --id Rustlang.Rustup
winget install -e --id Microsoft.VisualStudio.2022.BuildTools
```

Select the following components in the Visual Studio Build Tools installer.

- `Desktop development with C++`
- `MSVC v143`
- `Windows 10/11 SDK`

Verify the installation.

```powershell
rustup --version
cargo --version
```

If `cargo` is missing from PATH, add the Cargo binaries.

```powershell
$env:Path += ";$env:USERPROFILE\.cargo\bin"
cargo --version
```

Install the Tauri CLI.

```powershell
cargo install tauri-cli --locked
```

### macOS/Linux

- Rust 1.100.1 via `rustup` (the version used to build 0.1.5)
- Native system build tools

---

## Run from source

### Daemon only

```bash
cargo run -p mlx-ollama-daemon
```

### Desktop with the embedded daemon

From the repository root, launch Tauri in one terminal.

```sh
cd apps/desktop-ui/src-tauri
cargo tauri dev
```

The desktop starts its own daemon, normally on port 11435. To use a separate daemon, set `MLX_PILOT_DISABLE_EMBEDDED_DAEMON=1` before opening Tauri. Use the command above to test on-demand startup. The legacy `scripts/run-desktop.sh` helper can install dependencies and restart a daemon.

---

## Build a release

### Daemon

```bash
cargo build -p mlx-ollama-daemon --release
```

### Windows engine

The Windows release workflow stages the **b9601 CPU** build of llama.cpp. To produce a Vulkan installer locally, run the following from the repository root in PowerShell before running the Tauri build.

```powershell
.\scripts\fetch-llama-engine.ps1 -Variant vulkan
```

Use `.\scripts\fetch-llama-engine.ps1 -Variant vulkan -Force` only when deliberately replacing a different or incomplete engine in `apps/desktop-ui/src-tauri/binaries/llamacpp`. For CI parity, select `-Variant cpu`. The script checks SHA-256 for the release archive and license and checks that required DLLs are present. Rebuild the installer after changing variants. Verify GPU use with an inference run and server logs showing the selected device and offloaded layers. The CPU build cannot establish GPU performance.

### Desktop (Tauri)

```bash
cd apps/desktop-ui/src-tauri
cargo tauri build
```

The build writes these artifacts.

- Daemon (Windows): `target\release\mlx-ollama-daemon.exe`
- Daemon (Unix): `target/release/mlx-ollama-daemon`
- Bundle desktop: `apps/desktop-ui/src-tauri/target/release/bundle/...` (such as `.msi`, `.exe`, `.dmg`, `.deb`, and `.AppImage`)

---

## Distribution and validation

The [latest release](https://github.com/MLX-Pilot/MLX-Pilot/releases/latest) includes installers and portable archives for Windows x64, macOS Apple Silicon and Debian/Ubuntu amd64 and arm64, plus SHA-256 checksums. Reports and recordings are available as [release workflow artifacts](https://github.com/MLX-Pilot/MLX-Pilot/actions/workflows/runtime-release.yml).

To reproduce validation, see the [release gate guide](scripts/release-gate/README.md) and [release gate report](docs/release-gate-report.md).

---

## Daemon environment variables

| Variable | Default | Description |
|---|---|---|
| `APP_BIND_ADDR` | `127.0.0.1:11435` | Daemon address and port |
| `APP_LOCAL_PROVIDER` | `auto` | `auto`, `mlx`, `llamacpp`, or `ollama` |
| `APP_MODELS_DIR` | `~/mlx-pilot-models` | Local model directory |
| `APP_MLX_COMMAND` | `mlx_lm.generate` | MLX command, preferring the `~/mlx-env` environment |
| `APP_MLX_PREFIX_ARGS` | empty | Arguments before the model and prompt |
| `APP_MLX_SUFFIX_ARGS` | empty | Arguments after the prompt |
| `APP_MLX_TIMEOUT_SECS` | `900` | Inference timeout in seconds |
| `APP_LLAMACPP_SERVER_BINARY` | `llama-server` | llama.cpp server binary |
| `APP_LLAMACPP_BASE_URL` | `http://127.0.0.1:11439` | llama.cpp server URL |
| `APP_LLAMACPP_AUTO_START` | `true` | Allows `llama-server` to start on an inference request |
| `APP_LLAMACPP_AUTO_INSTALL` | `true` | Allows provisioning on demand. Desktop disables this by default when it finds the bundled binary |
| `APP_LLAMACPP_CONTEXT_SIZE` | `16384` | Context window |
| `APP_LLAMACPP_GPU_LAYERS` | `999` | Layers on the GPU |
| `APP_LLAMACPP_EXTRA_ARGS` | empty | On Windows with a single NVIDIA Vulkan GPU, the managed engine uses batches of 64 and disables CoopMat2 for faster cancellation. This can slow prompt processing. Explicit batch or device options bypass this tuning. Use `-b 2048 -ub 512` for the b9601 batch defaults |
| `APP_OLLAMA_BASE_URL` | `http://127.0.0.1:11438` | Managed endpoint. Saved profiles keep their configured URL |
| `APP_OLLAMA_AUTO_START` | `true` | Allows the managed process to start on demand. Set to `false` for an external server |
| `APP_OLLAMA_AUTO_INSTALL` | `true` | Allows a managed installation after explicit approval |
| `APP_REMOTE_DOWNLOADS_DIR` | `APP_MODELS_DIR` | Catalog download directory |
| `APP_HF_API_BASE` | `https://huggingface.co` | Hugging Face API base URL |
| `APP_HF_PYTHON` | venv or `python3` | Python interpreter for Hugging Face tooling |
| `APP_HF_TOKEN` | empty | Hugging Face token for private or gated models |
| `APP_CATALOG_SEARCH_LIMIT` | `18` | Search result limit |
| `APP_CATALOG_DOWNLOAD_TIMEOUT_SECS` | `21600` | Download timeout in seconds |

---

## Test the API

With the daemon running, check its health and list models.

```bash
curl http://127.0.0.1:11435/health
curl http://127.0.0.1:11435/models
```

Send a chat request.

```bash
curl -X POST http://127.0.0.1:11435/chat \
  -H 'Content-Type: application/json' \
  -d '{
    "model_id": "Qwen3-Coder-30B-A3B-Instruct-MLX-4bit",
    "messages": [{"role":"user", "content":"Explique recursao em uma frase."}],
    "options": {"temperature":0.2, "max_tokens":128}
  }'
```

---

## Verify the offline presentation

The **Offline Presentation** job in `.github/workflows/rust.yml` runs on pushes and pull requests to `main` using Node.js 22. To reproduce it, run the checks from the repository root.

```bash
node docs/apresentacao-plugins/verify.mjs
node --test scripts/tests/presentation-verifier.test.mjs
```

The checks run without npm dependencies, a build, or a running app. The verifier checks local assets, offline executable references, and VTT captions, and exits with a nonzero status on failure. Tests use temporary copies to cover a valid bundle, a missing MP4, a remote script, and invalid caption timing. For visual review and playback, see the [presentation guide](docs/apresentacao-plugins/README.md).

---

## Quick reference

The [release gate guide](scripts/release-gate/README.md) covers authorization, networking, documents, WASM, and the plugin bridge. Run `node scripts/release-gate/plugin-security-smoke.mjs` to exercise the plugin security block against an isolated daemon. The full gate evaluates release readiness.

- Backend: `crates/daemon`
- Providers: `crates/providers/*`
- Desktop UI: `apps/desktop-ui`
- Windows development: two terminals (`cargo run` + `cargo tauri dev`)
- Distribution: `cargo tauri build` and publish installers.
