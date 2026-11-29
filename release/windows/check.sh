#!/bin/bash
# check.sh: does Cursio still compile for Windows? Run from a Mac or a Linux machine; it starts only rustc, never the app, and needs no
# Windows machine. CI and a person's own run both run THIS script, so they all count the same lines.
#
#   release/windows/check.sh headless     the session server and every `cursio ...` verb (--no-default-features)
#   release/windows/check.sh window       the app with its window, and without the Luau engine (--no-default-features --features gui), with the
#                                         two stand-ins of rc-stub.sh and README.md
#   release/windows/check.sh tests        the test code of the headless shape (--no-default-features --tests)
#   release/windows/check.sh offscreen    the shape the e2e scripts run on, again without the Luau engine (--no-default-features --features
#                                         offscreen), with the same stand-ins; it measures the same as `window` (README.md), so it is run by
#                                         hand and is not a line of CI or of the ratchet
#   release/windows/check.sh count FILE   count an output that was written before: prints `ERRORS FILES STATUS`
#   release/windows/check.sh out-dir      print the folder where the outputs are written (ratchet.sh asks it)
#   release/windows/check.sh --dry-run SHAPE   say what would run, run nothing
#
# What it does: `cargo check --locked --release --target x86_64-pc-windows-msvc --keep-going --message-format short` in the shape, with the
# text of cargo in $WIN_OUT/windows-SHAPE.txt, then it counts the lines that look like `file:line:col: error` and prints ONE line on stdout:
#
#   SHAPE ERRORS FILES        for example `headless 404 68`
#
# It writes `errors=`, `files=` and `status=` to $GITHUB_OUTPUT when that is set, and exits with cargo's own status, so while the tree has
# errors it exits 101: the ratchet (ratchet.sh) is what says whether that is allowed. A cargo that failed with NO counted error (a build
# script, a dependency, a missing standard library) is said on stderr in its own words and is never read as `0 errors`: the exit status is
# cargo's, the one line says `SHAPE FAILED FILES` (a word, not a number), and the output ends with the line `# windows-check: ...
# cargo-exit=N ...` that ratchet.sh reads.
#
# The Windows standard library: with WIN_SYSROOT (a folder that holds lib/rustlib/x86_64-pc-windows-msvc) rustc is given it as its sysroot, which
# needs no `rustup target add` (a sandboxed run may refuse that); without it the toolchain's own copy is used when it has one, and the script says
# which on stderr; with neither it stops with the two ways to get one. Nothing here reaches the network: cargo does what its own settings say
# (CARGO_NET_OFFLINE is the caller's).
#
# The caller's, and never the repository's:
#   CARGO_TARGET_DIR   where cargo builds; an absolute path. It is REQUIRED outside CI and may not be the repository's target/: a Windows
#                      folder there spoils the cache that the Mac build shares. In CI (GITHUB_ACTIONS is set) the default target/ is used.
#   WIN_OUT            where the text goes (default $CARGO_TARGET_DIR/windows-check, so nothing lands in the repository's tree; for any other
#                      WIN_TARGET the folder is windows-check-TARGET, so two targets never write over each other's text)
#   WIN_SYSROOT        see above, with lib/rustlib/ of the target in force
#   WIN_TARGET         the target (default x86_64-pc-windows-msvc; aarch64-pc-windows-msvc, a PC with an Arm chip, is the other one that
#                      deny.toml names: README.md says how its standard library is had and what the number means, `WIN_TARGET=...
#                      WIN_SYSROOT=... check.sh window` measures how far the code is from a native Arm64 build)
#
# bash 3.2 (the one macOS ships) is enough.

set -u

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
TARGET=${WIN_TARGET:-x86_64-pc-windows-msvc}
# What cargo's short format prints for an error that has a place: `src/x.rs:12:5: error[E0432]: ...`. Cargo's own last line
# (`error: could not compile ...`) has no place and is not counted; a warning is not an error.
PATTERN='^[^ ]+:[0-9]+:[0-9]+: error'
# The last line of every output, written when cargo has ended; ratchet.sh reads cargo's status from it.
TRAILER='# windows-check:'

say() { echo "check.sh: $*" >&2; }

die() {
  local code=$1
  shift
  echo "check.sh: $*" >&2
  # On a runner this line also becomes the red note at the top of the job's page.
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error::check.sh: $*"
  exit "$code"
}

usage() {
  sed -n '2,/^set -u/p' "${BASH_SOURCE[0]}" | sed -e '$d' -e 's/^# \{0,1\}//'
}

# Prints `ERRORS FILES STATUS` for an output of this script: the counted lines, the files they name, and cargo's exit status that the last
# line recorded (`none` when it is not there: the run did not end).
count_file() {
  local file=$1 errors files status
  [ -f "$file" ] || die 2 "no output to count: $file"
  errors=$(LC_ALL=C grep -c -E "$PATTERN" "$file")
  files=$(LC_ALL=C grep -E "$PATTERN" "$file" | cut -d: -f1 | sort -u | wc -l | tr -d ' ')
  status=$(LC_ALL=C sed -n "s/^$TRAILER .*cargo-exit=\\([0-9][0-9]*\\).*/\\1/p" "$file" | tail -n 1)
  echo "$errors $files ${status:-none}"
}

# Sets target_dir (where cargo builds) and out_dir (where the text goes), both absolute, or stops and says why.
resolve_dirs() {
  local caller=$PWD
  target_dir=${CARGO_TARGET_DIR:-}
  if [ -z "$target_dir" ]; then
    [ -n "${GITHUB_ACTIONS:-}" ] || die 2 "set CARGO_TARGET_DIR to an absolute folder of your own, never the repository's target/: a Windows target folder in it spoils the cache that the Mac build shares"
    target_dir=$root/target
  else
    case "$target_dir" in
      /*) ;;
      *) target_dir=$caller/$target_dir ;;
    esac
    if [ -z "${GITHUB_ACTIONS:-}" ] && [ "${target_dir%/}" = "$root/target" ]; then
      die 2 "CARGO_TARGET_DIR is the repository's own target/: give the Windows check a folder of its own, a Windows target folder in it spoils the cache that the Mac build shares"
    fi
  fi
  # The first target keeps the folder it always had. Another target's text goes to a folder with its name: the files are named by the shape
  # alone, and ratchet.sh reads them for the numbers of x86_64-pc-windows-msvc, so a run for the other target in the same CARGO_TARGET_DIR
  # must not write over them.
  local own=windows-check
  [ "$TARGET" = x86_64-pc-windows-msvc ] || own=windows-check-$TARGET
  out_dir=${WIN_OUT:-$target_dir/$own}
  case "$out_dir" in
    /*) ;;
    *) out_dir=$caller/$out_dir ;;
  esac
}

dry=0
case "${1:-}" in
  -h | --help | help | '') usage; [ -n "${1:-}" ] && exit 0; exit 2 ;;
  count)
    [ $# -eq 2 ] || die 2 "usage: check.sh count FILE"
    count_file "$2"
    exit 0
    ;;
  out-dir)
    resolve_dirs
    echo "$out_dir"
    exit 0
    ;;
  --dry-run)
    dry=1
    shift
    ;;
esac

SHAPE=${1:-}
[ $# -eq 1 ] || die 2 "usage: check.sh headless|window|tests|offscreen   (check.sh --help says the rest)"

# The shape: cargo's features, and whether the two stand-ins are needed (the window's build scripts and its renderer). The two shapes with a
# window leave the Luau engine out: `luau` is a default feature (Cargo.toml), so the defaults are off and the window is asked for by name. The
# engine is C++, its build script asks the C++ compiler of the target for the headers of Windows, and a Mac or a Linux machine has none: the
# check would stop there with no error of ours to count (README.md says what the shapes no longer read).
features=()
stubs=0
case "$SHAPE" in
  headless) features=(--no-default-features) ;;
  window)
    features=(--no-default-features --features gui)
    stubs=1
    ;;
  tests) features=(--no-default-features --tests) ;;
  offscreen)
    features=(--no-default-features --features offscreen)
    stubs=1
    ;;
  *) die 2 "unknown shape '$SHAPE': it is headless, window, tests or offscreen" ;;
esac

# Where cargo builds and where the text goes.
resolve_dirs
out=$out_dir/windows-$SHAPE.txt

# The Windows standard library: a sysroot of its own, or the toolchain's.
rustflags=${RUSTFLAGS:-}
if [ -n "${WIN_SYSROOT:-}" ]; then
  [ -d "$WIN_SYSROOT/lib/rustlib/$TARGET" ] || die 2 "WIN_SYSROOT is $WIN_SYSROOT, which has no lib/rustlib/$TARGET"
  rustflags="${rustflags:+$rustflags }--sysroot=$WIN_SYSROOT"
  std="the sysroot of WIN_SYSROOT ($WIN_SYSROOT)"
else
  own=$(rustc --print sysroot 2>/dev/null)/lib/rustlib/$TARGET
  [ -d "$own/lib" ] || die 2 "no standard library for $TARGET: run \`rustup target add $TARGET\`, or set WIN_SYSROOT to a folder that holds lib/rustlib/$TARGET (README.md says where to get one)"
  std="the toolchain's own $TARGET"
fi

cmd=(cargo check --locked --release)
[ ${#features[@]} -eq 0 ] || cmd+=("${features[@]}")
cmd+=(--target "$TARGET" --keep-going --message-format short)

stub=$here/rc-stub.sh
if [ "$dry" = 1 ]; then
  echo "shape:      $SHAPE"
  echo "target:     $TARGET"
  echo "std:        $std"
  echo "target dir: $target_dir"
  echo "output:     $out"
  [ -z "$rustflags" ] || echo "RUSTFLAGS:  $rustflags"
  [ "$stubs" = 0 ] || echo "RC_${TARGET//-/_}: $stub"
  [ "$stubs" = 0 ] || echo "CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS: true"
  echo "command:    ${cmd[*]}"
  exit 0
fi

# The two stand-ins that only a CHECK needs, for the shapes with a window: README.md says why each.
if [ "$stubs" = 1 ]; then
  [ -x "$stub" ] || chmod +x "$stub" 2>/dev/null
  [ -x "$stub" ] || die 2 "$stub is not executable and could not be made so"
  export "RC_${TARGET//-/_}=$stub"
  export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true
fi
[ -z "$rustflags" ] || export RUSTFLAGS="$rustflags"
export CARGO_TARGET_DIR="$target_dir"
# ci.yml sets `always`: a colour code in the middle of a line would hide the word `error` from the count.
export CARGO_TERM_COLOR=never

mkdir -p "$out_dir" || die 2 "could not make $out_dir"
rm -f "$out"
say "$SHAPE: $std; building in $target_dir"
cd "$root" || die 2 "could not enter $root"
"${cmd[@]}" 2> "$out"
status=$?

read -r errors files _ <<<"$(count_file "$out")"
commit=$(git -C "$root" rev-parse --short=12 HEAD 2>/dev/null || echo unknown)
if [ -n "$(git -C "$root" status --porcelain --untracked-files=no 2>/dev/null)" ]; then commit="$commit+dirty"; fi
echo "$TRAILER shape=$SHAPE target=$TARGET cargo-exit=$status errors=$errors files=$files commit=$commit" >> "$out"

tail -n 10 "$out" >&2
# What the one line and the job's output say. A cargo that failed with no counted error says FAILED, a word and not a number, so
# that nobody who reads or compares it can take it for "0 errors".
shown=$errors
if [ "$status" -ne 0 ] && [ "$errors" -eq 0 ]; then
  shown=FAILED
  say "$SHAPE: cargo failed (exit $status) and printed no error with a place: a build script, a dependency or the target itself, not our code; read $out"
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error::check.sh: the $SHAPE check failed with no counted error: see windows-$SHAPE.txt"
fi
if [ -n "${GITHUB_OUTPUT:-}" ]; then
  {
    echo "errors=$shown"
    echo "files=$files"
    echo "status=$status"
  } >> "$GITHUB_OUTPUT"
fi
echo "$SHAPE $shown $files"
exit "$status"
