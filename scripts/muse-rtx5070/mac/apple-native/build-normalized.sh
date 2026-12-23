#!/bin/bash
# Keep both executables and all Cargo artifacts separate from the first run.
set -euo pipefail
: "${LAB:?set LAB to the absolute path of the external lab}"
export CARGO_TARGET_DIR="$LAB/normalized/target"
exec "$(dirname "$0")/build-dflash.sh" normalized
