<p align="center">
  <img src="apps/desktop-ui/ui/assets/mlxpilot-banner.svg" alt="MLX Pilot — Orbital Command" width="720" />
</p>

# MLX Pilot development guide

English · [Português (Brasil)](README_DEV.pt-BR.md)

[App documentation](README.md) · [Interface language](README.md#interface-language)

MLX Pilot runs local language models with a multi-provider Rust backend.
- MLX (Apple Silicon)
- Bundled llama.cpp (cross-platform through a daemon-managed `llama-server`)
- Ollama (compatibility provider)

It also offers model discovery and downloads and a Tauri desktop interface.

The [Orbital Command visual identity guide](docs/brand-identity.md) covers local fonts and generation of SVGs, PNGs, and native icons.

---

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
   - Native application with Chat and Discover Models tabs.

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

The MLX provider runs local models through its CLI, `python3 -m mlx_lm.generate` by default.
The bundled llama.cpp provider uses a daemon-managed `llama-server`.
An Ollama compatibility provider and a Tauri desktop interface with a static frontend are also included.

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
- Optional helper scripts `scripts/run-desktop.sh` and `scripts/stop-daemon.sh`

---

## Run from source

### Daemon only

```bash
cargo run -p mlx-ollama-daemon
```

### Daemon and desktop

#### Windows (PowerShell)

In the first terminal, start the daemon.

```powershell
cd g:\ai\mlx-ollama-pilot
cargo run -p mlx-ollama-daemon
```

In the second terminal, start the desktop app.

```powershell
cd g:\ai\mlx-ollama-pilot\apps\desktop-ui\src-tauri
cargo tauri dev
```

In the **Developer Command Prompt for VS 2022** (`cmd`), use these commands in separate terminals.

```cmd
cd /d g:\ai\mlx-ollama-pilot
cargo run -p mlx-ollama-daemon
```

```cmd
cd /d g:\ai\mlx-ollama-pilot\apps\desktop-ui\src-tauri
cargo tauri dev
```

In `cmd`, use `cd /d ...` to change drives as well as directories, or switch drives with `g:` first.

#### macOS/Linux

```bash
./scripts/run-desktop.sh
```

To stop the daemon, run the shutdown script.

```bash
./scripts/stop-daemon.sh
```

---

## Build a release

### Daemon

```bash
cargo build -p mlx-ollama-daemon --release
```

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
| `APP_MODELS_DIR` | `/Users/kaike/models` | Local model directory |
| `APP_MLX_COMMAND` | `python3` | Base inference command |
| `APP_MLX_PREFIX_ARGS` | `-m mlx_lm.generate` | Arguments before the model and prompt |
| `APP_MLX_SUFFIX_ARGS` | empty | Arguments after the prompt |
| `APP_MLX_TIMEOUT_SECS` | `900` | Inference timeout in seconds |
| `APP_LLAMACPP_SERVER_BINARY` | `llama-server` | llama.cpp server binary |
| `APP_LLAMACPP_BASE_URL` | `http://127.0.0.1:11439` | llama.cpp server URL |
| `APP_LLAMACPP_AUTO_START` | `true` | Automatically starts `llama-server` |
| `APP_LLAMACPP_AUTO_INSTALL` | `true` | Attempts to install llama.cpp automatically |
| `APP_LLAMACPP_CONTEXT_SIZE` | `16384` | Context window |
| `APP_LLAMACPP_GPU_LAYERS` | `999` | Layers on the GPU |
| `APP_OLLAMA_BASE_URL` | `http://127.0.0.1:11434` | Ollama URL |
| `APP_REMOTE_DOWNLOADS_DIR` | `/Users/kaike/models` | Catalog download directory |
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
