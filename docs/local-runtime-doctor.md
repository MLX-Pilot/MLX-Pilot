# Local Runtime Doctor

English · [Português (Brasil)](local-runtime-doctor.pt-BR.md)

The daemon exposes native diagnostics through `GET /runtime/doctor` and `POST /runtime/doctor`. These explicit checks can run commands, contact services and perform inference. For passive checks on startup, use `GET /health` and `GET /runtime/startup`. Engines start in `idle`. See [on-demand providers](../README_DEV.md#on-demand-providers) for targeted preparation and cancellation.

## What the doctor checks

- Operating system, architecture, and GPU
- Health and version of Ollama, MLX, llama.cpp, and Python
- Available local models
- Recommended active backend and fallback order
- A smoke test when the recommended backend is Ollama and a suitable model is available. Check `validation.attempted` and `validation.success`. For llama.cpp, send a GGUF chat request separately.

The doctor returns JSON and saves a snapshot at `%TEMP%/mlx-pilot-runtime-doctor-report.json` on Windows or `${TMPDIR:-/tmp}/mlx-pilot-runtime-doctor-report.json` on macOS and Linux.

## Diagnostic recommendation

The doctor suggests a backend based on the models and healthy runtimes it finds. An explicit chat provider remains selected even if that request fails. The following lists describe the usual diagnostic preferences.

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

The `run_validation` default is `true`. Set it to `false` to skip the inference check. Other diagnostic probes will still run.

## Explicit fixes

With `apply_fixes: true`, the doctor can try to start an installed Ollama if the configured endpoint is offline and the profile allows startup. Use the targeted startup routes for installation approval. The doctor also reports Python alias problems on Windows and checks the available llama.cpp executable.

## Compatibility when using Ollama

Ollama is optional. The managed installer targets **0.30.7**. The provider accepts stable servers **from 0.30.0 up to, but excluding, 0.31.0**. When changing the approved version in `crates/providers/ollama/src/runtime.rs`, review the compatibility bounds and provider tests.

The provider checks `GET /api/version` when it accesses the live service, including for generation and streaming. The desktop model list uses cached entries and does not connect to the service on startup. The check applies to manually configured URLs and previously ready connections. Unsupported versions, prereleases, and invalid version responses are rejected. The operator of a manually configured endpoint handles its updates.

Use **Models → Engines → Connect Ollama** or send `{"provider":"ollama"}` to `POST /runtime/startup/retry`. If the managed provider reports `install_required`, review the package details and confirm **Install Ollama**. For an API client, send `{"provider":"ollama","install":true}` to that same route only after approval. The default `APP_OLLAMA_AUTO_INSTALL=true` allows this operation. `APP_OLLAMA_AUTO_START=false` uses the configured server as an external endpoint.

Packages are TGZ on macOS, TAR.ZST on Linux, and ZIP on Windows, with builds for ARM64 and x86-64. Extraction preserves libraries and executable permissions. The daemon verifies version 0.30.7 before activating a package. An interrupted install preserves the active manifest.

The runtime uses `APP_OLLAMA_RUNTIME_ROOT` or the default data directory (`~/.local/share/mlx-pilot/runtime/ollama` on macOS and Linux). `OLLAMA_MODELS` controls the model directory. The managed installation leaves the global executable on PATH and external servers alone.

`/runtime/startup` reports the detected version, provider readiness, and the reason for a failure. The runtime's `runtime-state.json` also records `required_version` and `installed_version`. Compatibility checks apply even with automatic installation disabled.

## Manual commands

### Ollama

For an installed CLI, set `OLLAMA_HOST` in the current shell to match your profile. This example uses the managed endpoint.

```powershell
$env:OLLAMA_HOST = "http://127.0.0.1:11438"
ollama --version
ollama list
ollama run qwen3.5:9b "Reply with exactly OK."
```

### llama.cpp on Windows

The desktop can use its private `llama-server`. For source builds, see [Windows engine](../README_DEV.md#windows-engine). The standard CPU package and an explicitly staged Vulkan package use different DLLs. Check the live server logs for actual GPU offload.

### Windows Python alias

Use `py` while the Microsoft Store alias intercepts `python`.

### MLX dynamic libraries on macOS

If the doctor reports `dyld` or `dlopen` failures, verify the active Python interpreter and reinstall these packages.

```bash
python3 -m pip install --upgrade --force-reinstall mlx mlx-lm
```
