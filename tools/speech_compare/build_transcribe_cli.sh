#!/bin/sh
# Build from a local checkout only. The package check never runs the binary.
set -eu
root=$(CDPATH= cd "$(dirname "$0")/../.." && pwd)
pins=$root/tools/speech_compare/pins.json
src=
build=
jobs=6
check=no
program=
usage() {
    echo "usage: $0 [--src DIR | SRC] [--build DIR] [--jobs N] [--check-only [PROGRAM]]" >&2
    exit 2
}
while [ "$#" -gt 0 ]; do
    case "$1" in
        --src|--build|--jobs)
            [ -n "${2:-}" ] || usage
            case "$1" in
                --src) src=$2 ;;
                --build) build=$2 ;;
                --jobs) jobs=$2 ;;
            esac
            shift ;;
        --check-only)
            check=yes
            case "${2:-}" in ''|-*) ;; *) program=$2; shift ;; esac ;;
        -*) usage ;;
        *) [ -z "$src" ] || usage; src=$1 ;;
    esac
    shift
done
case "$jobs" in ''|*[!0-9]*|0*) usage ;; esac
if [ "$check" = no ]; then
    [ -n "$src" ] || usage
    src=$(CDPATH= cd "$src" && pwd -P)
    expected=$(plutil -extract engine.commit raw -o - "$pins")
    actual=$(git -C "$src" rev-parse --verify HEAD)
    if [ "$actual" != "$expected" ]; then
        echo "transcribe.cpp requires $expected, found $actual" >&2
        exit 1
    fi
    git -C "$src" diff --quiet HEAD -- || { echo "transcribe.cpp has local changes" >&2; exit 1; }
    build=${build:-"$src/build"}
    cmake -S "$src" -B "$build" -DCMAKE_BUILD_TYPE=Release -DTRANSCRIBE_METAL=ON \
        -DGGML_METAL_EMBED_LIBRARY=ON -DTRANSCRIBE_BUILD_EXAMPLES=ON \
        -DTRANSCRIBE_BUILD_TESTS=OFF -DGGML_NATIVE=OFF
    cmake --build "$build" -j "$jobs" --target transcribe-cli
elif [ -z "$program" ] && [ -z "$build" ] && [ -z "$src" ]; then
    program=${CURSIO_SPEECH_PROGRAM:-}
    [ -n "$program" ] || usage
fi
program=${program:-"${build:-$src/build}/bin/transcribe-cli"}
case "$program" in /*) ;; *) program=$PWD/$program ;; esac
sh "$root/release/speech_package.sh" check "$program"
quoted=$(printf %s "$program" | sed "s/'/'\\\\''/g")
printf "CURSIO_SPEECH_PROGRAM='%s' ./bundle.sh\n" "$quoted"
