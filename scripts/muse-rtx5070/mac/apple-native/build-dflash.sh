#!/bin/bash
# Isolated opt-in build. A feature build never replaces the measured dense CLI.
set -euo pipefail
umask 077
cd "$(dirname "$0")"
: "${MLX_ROOT:?set MLX_ROOT to an MLX installation}"
: "${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR to an absolute path outside the repo}"
[[ $CARGO_TARGET_DIR == /* ]] || { echo 'Use an absolute target directory' >&2; exit 2; }
target=$(dirname "$CARGO_TARGET_DIR")
[[ ! -e $target/muse-native ]] || { echo 'Use a separate DFlash2 directory' >&2; exit 2; }
feature=${1:-dflash}
case "$feature" in
    dflash) [[ $(basename "$target") != normalized ]] ;;
    normalized) [[ $(basename "$target") == normalized ]] ;;
    *) echo "Unknown DFlash2 feature: $feature" >&2; exit 2 ;;
esac || { echo 'Reserve normalized/ for the normalization experiment' >&2; exit 2; }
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
cargo build --locked --release --features "$feature,fixture"
cp "$CARGO_TARGET_DIR/release/muse-native" "$target/muse-dflash-fixture"
DYLD_LIBRARY_PATH="$target/lib" cargo test --locked --release --features "$feature,fixture" -- --test-threads=1
cargo clippy --locked --release --features "$feature,fixture" --all-targets -- -D warnings
cargo build --locked --release --features "$feature"
cp "$CARGO_TARGET_DIR/release/muse-native" "$target/muse-dflash"
cargo clippy --locked --release --features "$feature" --all-targets -- -D warnings
otool -L "$target/muse-dflash"
