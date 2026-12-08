# Local Runtime Doctor

English · [Português (Brasil)](local-runtime-doctor.pt-BR.md)

The daemon exposes native diagnostics through `GET /runtime/doctor` and `POST /runtime/doctor`.

## What the doctor checks

- Operating system, architecture, and GPU
- Health and version of Ollama, MLX, llama.cpp, and Python
- Available local models
- Recommended active backend and fallback order
- A smoke test of the active backend

The doctor returns JSON and saves a snapshot at `%TEMP%/mlx-pilot-runtime-doctor-report.json` on Windows or `${TMPDIR:-/tmp}/mlx-pilot-runtime-doctor-report.json` on macOS and Linux.

## Fallback behavior

### macOS on Apple Silicon

1. `mlx`
2. `llama.cpp`
3. `ollama`
4. `cpu`

### Windows and non-Apple Linux hosts

1. `llama.cpp`
2. `ollama`
3. `cpu`

Automatic backend selection on Windows excludes MLX.

## Optional POST body

`POST /runtime/doctor` accepts the following fields.

```json
{
  "apply_fixes": true,
  "allow_updates": false,
  "run_validation": true,
  "validation_model": "qwen3.5:9b"
}
```

## Automatic fixes

- Starts Ollama when it is installed but offline.
- Normalizes the AirLLM Python command to `py` on Windows.
- Excludes the former implicit MLX fallback on unsupported hosts.
- Repairs llama.cpp auto-installation in the Windows provider.

## Required Ollama compatibility

MLX Pilot installs Ollama **0.30.7** and accepts stable servers **from 0.30.0 up to, but excluding, 0.31.0**. When changing the approved version in `crates/providers/ollama/src/runtime.rs`, review the compatibility bounds and provider tests.

The provider calls `GET /api/version` before listing or deleting models and before generating responses, including streaming. The check applies to manually configured URLs and previously ready connections. Unsupported versions, prereleases, and invalid version responses are rejected. The operator of a manually configured endpoint handles its updates.

With the default `APP_OLLAMA_AUTO_INSTALL=true` and `APP_OLLAMA_AUTO_START=true`, the managed runtime replaces an incompatible system installation with the approved package. Packages are TGZ on macOS, TAR.ZST on Linux, and ZIP on Windows, with builds for ARM64 and x86-64. Extraction preserves libraries and executable permissions. The daemon verifies version 0.30.7 before activating a package. An interrupted install preserves the active manifest.

The runtime uses `APP_OLLAMA_RUNTIME_ROOT` or the default data directory (`~/.local/share/mlx-pilot/runtime/ollama` on macOS and Linux). `OLLAMA_MODELS` controls the model directory. The managed installation leaves the global executable on PATH and external servers alone.

`/runtime/startup` reports the detected version, provider readiness, and the reason for a failure. The runtime's `runtime-state.json` also records `required_version` and `installed_version`. Compatibility checks apply even with automatic installation disabled.

## Manual commands

### Ollama

```powershell
ollama --version
ollama list
ollama run qwen3.5:9b "Reply with exactly OK."
```

### llama.cpp on Windows

```powershell
winget install --id ggml.llama.cpp -e
```

### Windows Python alias

Use `py` while the Microsoft Store alias intercepts `python`.

### MLX dynamic libraries on macOS

If the doctor reports `dyld` or `dlopen` failures, verify the active Python interpreter and reinstall these packages.

```bash
python3 -m pip install --upgrade --force-reinstall mlx mlx-lm
```
