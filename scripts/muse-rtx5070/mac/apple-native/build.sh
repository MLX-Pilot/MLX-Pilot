#!/bin/bash
# Out-of-workspace build. MLX_ROOT must contain include/mlx and lib/libmlx.dylib.
set -euo pipefail
umask 077
cd "$(dirname "$0")"
: "${MLX_ROOT:?set MLX_ROOT to an MLX installation}"
: "${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR to an absolute path outside the repo}"
[[ $CARGO_TARGET_DIR == /* ]] || { echo 'Use an absolute target directory' >&2; exit 2; }
target=$(dirname "$CARGO_TARGET_DIR")
# Keep native deployment independent of the tools that installed the SDK.
mkdir -p "$target/lib"
for asset in libmlx.dylib libjaccl.dylib mlx.metallib; do
    src="$MLX_ROOT/lib/$asset"
    dst="$target/lib/$asset"
    if [[ -e $dst ]]; then
        cmp "$src" "$dst"
    else
        cp -c "$src" "$dst" || cp "$src" "$dst"
    fi
done
cargo fmt --all --check
cargo build --locked --release --features fixture
cp "$CARGO_TARGET_DIR/release/muse-native" "$target/muse-fixture"
cargo build --locked --release
cp "$CARGO_TARGET_DIR/release/muse-native" "$target/muse-native"
DYLD_LIBRARY_PATH="$target/lib" cargo test --locked --release
cargo clippy --locked --release --all-targets -- -D warnings
otool -L "$target/muse-native"
