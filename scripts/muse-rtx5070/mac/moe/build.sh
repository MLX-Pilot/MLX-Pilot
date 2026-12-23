#!/bin/bash
# Rebuild in a new directory outside the Pilot checkout. No model is published.
set -euo pipefail
umask 077
if [[ $# != 2 || $(uname -m) != arm64 || $(uname -s) != Darwin ]]; then
    echo 'Use on arm64 macOS: bash build.sh NEW_WORK_DIR IQ2_XXS.gguf' >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd -P)
tools=$(cd "$here/../../moe" && pwd -P)
root=$(cd "$here/../../../.." && pwd -P)
dense=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$2")
work=$(python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$1")
[[ "$work/" != "$root/"* && -f "$dense" && ! -e "$work" ]]
mkdir "$work"
cd "$work"
mkdir bin logs
export UV_CACHE_DIR="$work/uvcache"
uv venv --python 3.12 tools
uv pip install --python tools/bin/python cmake==4.5.1 ninja==1.13.2
export PATH="$work/tools/bin:$PATH"
curl -fsSL --retry 3 https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/b13514 -o llama.tgz
echo "052deff1c650d0ea3d0399a73dda5355959548998942cc553a5197f000bf0d98  llama.tgz" | shasum -a 256 -c -
echo "e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339  $dense" | shasum -a 256 -c -
tar -xzf llama.tgz
src="$work/llama.cpp-b13514"
lib="$work/build/bin"
cmake -S "$src" -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DGGML_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON -DGGML_ACCELERATE=ON \
    -DGGML_NATIVE=ON -DGGML_OPENMP=OFF -DLLAMA_CURL=OFF -DLLAMA_BUILD_TESTS=OFF \
    -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_SERVER=ON -DLLAMA_BUILD_TOOLS=ON \
    -DLLAMA_BUILD_UI=OFF -DLLAMA_USE_PREBUILT_UI=OFF
cmake --build build --target ggml --parallel 6
flags=(-std=c++20 -O2 -Wall -Wextra -Werror -I"$src/ggml/include" -L"$lib" "-Wl,-rpath,$lib")
clang++ "${flags[@]}" "$here/check-metal.cpp" -lggml -lggml-base -lggml-metal -o check-metal
./check-metal "$dense" > check-stock.jsonl
(
    cd "$src"
    git apply --check "$here/metal-k.patch"
    git apply "$here/metal-k.patch"
    git apply --reverse --check "$here/metal-k.patch"
)
cmake --build build --target ggml --parallel 4
./check-metal "$dense" --extended > check-metal.jsonl
(
    cd "$src"
    git apply --check "$tools/muse.patch"
    git apply "$tools/muse.patch"
    git apply --reverse --check "$tools/muse.patch"
)
cmake --build build --target llama-server llama-perplexity --parallel 6
cp "$tools/capture/capture.cpp" capture.cpp
git apply --check "$here/capture.patch"
git apply "$here/capture.patch"
clang++ "${flags[@]}" -I"$src/include" capture.cpp -lllama -lggml -lggml-base -o bin/capture
for name in pack fit pair distill stable; do
    file="$tools/train/$name.rs"
    if [[ "$name" == pack ]]; then file="$tools/pack.rs"; fi
    rustfmt +1.100.1 --edition 2024 --check "$file"
    rustup run 1.100.1 clippy-driver --edition 2024 -D warnings --emit=metadata "$file" -o "bin/$name.rmeta"
    rustc +1.100.1 --edition=2024 -O -C codegen-units=1 -C target-cpu=native "$file" -o "bin/$name"
    rustc +1.100.1 --edition=2024 --test "$file" -o "bin/$name-test"
    "bin/$name-test" | tee "logs/$name-test.log"
done
python3 "$here/replay.py" --prepare-only --work "$work" --model "$dense"
