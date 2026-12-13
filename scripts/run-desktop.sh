#!/usr/bin/env zsh
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
if [ -f "$HOME/.cargo/env" ]; then source "$HOME/.cargo/env"; fi

export APP_LOCAL_PROVIDER="${APP_LOCAL_PROVIDER:-auto}"
export APP_LLAMACPP_AUTO_INSTALL="${APP_LLAMACPP_AUTO_INSTALL:-true}"
export APP_LLAMACPP_AUTO_START="${APP_LLAMACPP_AUTO_START:-true}"
export APP_MLX_AIRLLM_ENABLED="${APP_MLX_AIRLLM_ENABLED:-true}"
export APP_MLX_AIRLLM_THRESHOLD_PERCENT="${APP_MLX_AIRLLM_THRESHOLD_PERCENT:-70}"
export APP_MLX_AIRLLM_SAFE_MODE="${APP_MLX_AIRLLM_SAFE_MODE:-true}"
export APP_MLX_AIRLLM_RUNNER="${APP_MLX_AIRLLM_RUNNER:-$ROOT_DIR/scripts/mlx_airllm_bridge.py}"

if [ -z "${APP_LLAMACPP_SERVER_BINARY:-}" ] && [ -x "$ROOT_DIR/bin/llama-server" ]; then
  export APP_LLAMACPP_SERVER_BINARY="$ROOT_DIR/bin/llama-server"
fi

if [ -z "${APP_MLX_COMMAND:-}" ] && [ -x "$HOME/mlx-env/bin/mlx_lm.generate" ]; then
  export APP_MLX_COMMAND="$HOME/mlx-env/bin/mlx_lm.generate"
  export APP_MLX_AIRLLM_PYTHON_COMMAND="${APP_MLX_AIRLLM_PYTHON_COMMAND:-$HOME/mlx-env/bin/python}"
  export PATH="$HOME/mlx-env/bin:$PATH"
fi

echo "Abrindo app desktop (Tauri)..."
cd "$ROOT_DIR/apps/desktop-ui/src-tauri"
cargo tauri dev
