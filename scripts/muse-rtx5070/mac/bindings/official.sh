#!/bin/bash
# Use the official Swift sources and an already compiled MLX-C SDK.
set -euo pipefail
dir="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$MLX_ROOT" && pwd)"
cd "$1"
lib="$PWD/build"
test -f "$lib/libmlxc.dylib"
mkdir -p swift-official
cd swift-official
fetch() {
    if [ ! -d "$1" ]; then
        mkdir "$1"
        curl -fsSL "https://codeload.github.com/$2/tar.gz/$3" | tar xz --strip-components=1 -C "$1"
    fi
}
fetch swift33 ml-explore/mlx-swift 4838dd67987ffb10bfa75005cdf5f8766171d3e8
fetch swift-numerics apple/swift-numerics 0c0290ff6b24942dadb83a929ffaaa1481df04a2
mkdir -p Cmlx Smoke
cp swift33/Source/Cmlx/include/{module.modulemap,mlx.h} Cmlx/
cp "$dir/package.swift.in" Package.swift
cp "$dir/official.swift" Smoke/main.swift
swift build -j 3 -Xcc -I"$PWD/../src" -Xlinker -L"$lib" \
    -Xlinker -rpath -Xlinker "$lib" -Xlinker -rpath -Xlinker "$root/lib"
