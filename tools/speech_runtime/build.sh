#!/bin/sh
# TRANSCRIBE_CPP_DIR=/path/to/transcribe.cpp ./build.sh [directory containing transcribe-cli]
set -eu
: "${TRANSCRIBE_CPP_DIR:?Set TRANSCRIBE_CPP_DIR to a local transcribe.cpp checkout}"
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-"$PWD"}
build=$(mktemp -d "${TMPDIR:-/tmp}/cursio-speech.XXXXXXXX")
trap 'rm -rf "$build"' EXIT
cmake -S "$here" -B "$build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64 \
    -DTRANSCRIBE_METAL=ON -DGGML_METAL_EMBED_LIBRARY=ON -DCMAKE_INSTALL_PREFIX="$out"
cmake --build "$build" --target transcribe-resident --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-4}"
cmake --install "$build"
shasum -a 256 "$out/transcribe-resident"
