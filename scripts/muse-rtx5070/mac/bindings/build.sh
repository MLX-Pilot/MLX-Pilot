#!/bin/bash
# MLX-C main at the pinned commit links the same MLX SDK as the full Rust/C++ experiment.
set -euo pipefail
: "${MLX_ROOT:?point MLX_ROOT at MLX 0.32.5 with lib/ and include/}"
dir="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$MLX_ROOT" && pwd)"
mkdir -p "$1"
cd "$1"
rev=3a6834635226a4c3d72135ade8a5cbc8fd2cfd76
if [ ! -d src ]; then
    curl -fLsS "https://codeload.github.com/ml-explore/mlx-c/tar.gz/$rev" -o mlx-c.tgz
    mkdir src
    tar xzf mlx-c.tgz -C src --strip-components 1
fi
cat > MLXConfig.cmake <<'CMAKE'
add_library(mlx SHARED IMPORTED)
set_target_properties(mlx PROPERTIES IMPORTED_LOCATION "${SDK}/lib/libmlx.dylib"
    INTERFACE_INCLUDE_DIRECTORIES "${SDK}/include")
CMAKE
cmake -S src -B build -DMLX_DIR="$PWD" -DSDK="$root" -DMLX_C_USE_SYSTEM_MLX=ON \
    -DMLX_C_BUILD_EXAMPLES=OFF -DBUILD_SHARED_LIBS=ON -DCMAKE_BUILD_TYPE=Release
cmake --build build --parallel 4
rustc --edition 2021 -D warnings -O "$dir/smoke.rs" -L native=build -l dylib=mlxc \
    -C link-arg=-Wl,-rpath,"$PWD/build" -C link-arg=-Wl,-rpath,"$root/lib" -o rust-smoke
swiftc -O -I src -import-objc-header "$dir/bridge.h" "$dir/smoke.swift" \
    -L build -lmlxc -Xlinker -rpath -Xlinker "$PWD/build" -Xlinker -rpath -Xlinker "$root/lib" -o swift-smoke
