#!/bin/sh
# Builds the bundled engine (llama.cpp v1.1.0) for this Mac. Needs cmake.
set -eu
cd "$(dirname "$0")/.."
mkdir -p engine src-tauri/binaries
[ -d engine/llama.cpp ] || git clone --branch v1.1.0 --depth 1 https://github.com/ggml-org/llama.cpp engine/llama.cpp
target=$(rustc --print host-tuple)
cmake -S engine/llama.cpp -B engine/llama.cpp/build -DCMAKE_OSX_ARCHITECTURES="$(uname -m)" -DBUILD_SHARED_LIBS=OFF \
  -DGGML_NATIVE=OFF -DLLAMA_OPENSSL=OFF -DLLAMA_CURL=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build engine/llama.cpp/build --target llama-server -j 4
cp engine/llama.cpp/build/bin/llama-server "src-tauri/binaries/llama-server-$target"
