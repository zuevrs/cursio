#!/bin/sh
# A stand-in for a Windows resource compiler, for `cargo check` of a shape WITH A WINDOW from a Mac or a Linux machine only (check.sh sets
# RC_x86_64_pc_windows_msvc to this file). gpui-pre's build script (its feature `windows-manifest`, `gpui-pre-0.3.9/build.rs`) embeds a
# manifest with the `embed-resource` crate, which wants rc.exe or llvm-rc and has neither here. embed-resource is told (RC_$TARGET) to
# use this as a "GNU windres": it answers the probe `-V` like windres and writes an empty output file. No Rust code is touched, and
# `cargo check` never links, so an empty resource file is enough. Never use it for a build that is run: README.md says why.
case "$1" in
  -V)
    echo "GNU windres (stub for a cargo check, nothing is compiled)"
    exit 0
    ;;
esac
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output) out="$2"; shift ;;
  esac
  shift
done
[ -n "$out" ] && : > "$out"
exit 0
