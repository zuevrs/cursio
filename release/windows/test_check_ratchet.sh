#!/bin/bash
# test_check_ratchet.sh: tries check.sh, ratchet.sh and rc-stub.sh on made-up outputs and on a stand-in cargo that prints a made-up text, so
# it starts no compiler and needs no Windows standard library, and it never touches the network or the repository. Run it by hand after a
# change to one of them: `bash release/windows/test_check_ratchet.sh` (it ends with `all N cases passed`, or lists the ones that failed
# and exits 1).
#
# bash 3.2 (the one macOS ships) is enough.

set -u

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
check=$here/check.sh
ratchet=$here/ratchet.sh
stub=$here/rc-stub.sh

tmp=$(mktemp -d "${TMPDIR:-/tmp}/win_scripts.XXXXXX") || exit 2
trap 'rm -rf "$tmp"' EXIT
cases=0
failed=0

# case NAME WANT_EXIT WANT_TEXT COMMAND...: runs the command with stdout and stderr together; the case passes when the exit status is
# WANT_EXIT and the text (a fixed string, or nothing) is in what it printed.
case_() {
  local name=$1 want=$2 text=$3 got
  shift 3
  cases=$((cases + 1))
  "$@" > "$tmp/log" 2>&1
  got=$?
  if [ "$got" != "$want" ]; then
    failed=$((failed + 1))
    echo "FAIL $name: exit $got, wanted $want"
    sed 's/^/     | /' "$tmp/log"
  elif [ -n "$text" ] && ! grep -F -q -- "$text" "$tmp/log"; then
    failed=$((failed + 1))
    echo "FAIL $name: the text \`$text\` is not in what it printed"
    sed 's/^/     | /' "$tmp/log"
  else
    echo "ok   $name"
  fi
}

# log_has NAME TEXT...: passes when every TEXT (a fixed string) is in what the stand-in cargo recorded; log_lacks: when none is.
log_has() {
  local name=$1 text
  shift
  cases=$((cases + 1))
  for text in "$@"; do
    if ! grep -F -q -- "$text" "$tmp/cargo.log"; then
      failed=$((failed + 1))
      echo "FAIL $name: \`$text\` is not in how cargo was called"
      sed 's/^/     | /' "$tmp/cargo.log"
      return
    fi
  done
  echo "ok   $name"
}
log_lacks() {
  local name=$1 text
  shift
  cases=$((cases + 1))
  for text in "$@"; do
    if grep -F -q -- "$text" "$tmp/cargo.log"; then
      failed=$((failed + 1))
      echo "FAIL $name: \`$text\` is in how cargo was called"
      sed 's/^/     | /' "$tmp/cargo.log"
      return
    fi
  done
  echo "ok   $name"
}

# --- an output of check.sh, made up --------------------------------------------------------------------------------------------------
# three errors in two files, a warning, and cargo's own last line (which has no place and is not counted)
body() {
  echo "src/a.rs:1:1: error[E0432]: unresolved import \`libc::statvfs\`"
  echo "src/a.rs:2:5: error[E0425]: cannot find value \`X_OK\` in crate \`libc\`"
  echo "src/b.rs:30:9: error: cannot find macro"
  echo "src/c.rs:5:5: warning: unused import"
  echo "error: could not compile \`cursio\` (bin \"cursio\") due to 3 previous errors"
}
trailer() { echo "# windows-check: shape=$1 target=x86_64-pc-windows-msvc cargo-exit=$2 errors=$3 files=$4 commit=abc123def456"; }
# make_out DIR SHAPE EXIT ERRORS: a complete output
make_out() {
  mkdir -p "$1"
  {
    case "$4" in
      3) body ;;
      0) echo "error: could not compile \`cursio\` (bin \"cursio\")" ;;
      *)
        local i=0
        while [ "$i" -lt "$4" ]; do
          echo "src/n.rs:$((i + 1)):1: error[E0000]: made up"
          i=$((i + 1))
        done
        ;;
    esac
    trailer "$2" "$3" "$4" 1
  } > "$1/windows-$2.txt"
}

make_out "$tmp/o1" headless 101 3
case_ "count: three errors in two files, cargo's status" 0 "3 2 101" "$check" count "$tmp/o1/windows-headless.txt"
case_ "count: a missing file is a mistake" 2 "no output to count" "$check" count "$tmp/none.txt"
echo "error: failed to run custom build command for \`gpui-pre v0.3.9\`" > "$tmp/nolines.txt"
case_ "count: a failure with no place counts 0 and no status" 0 "0 0 none" "$check" count "$tmp/nolines.txt"

# --- ratchet.sh -------------------------------------------------------------------------------------------------------------------------
numbers() { echo "$1" > "$tmp/numbers.txt"; }
ratchet_() { WIN_ERRORS_FILE="$tmp/numbers.txt" WIN_OUT="$1" WIN_SRC="$tmp/src" "$ratchet" "${@:2}"; }
# The third number is the tests that are ignored on Windows: the lines of the .rs files of the source folder that say `ignore = "..."`.
# make_src N: a source folder with N of them, a line that says it with no reason, a comment, and a file that is not Rust (not counted).
make_src() {
  rm -rf "$tmp/src"
  mkdir -p "$tmp/src/sub"
  local i=0
  while [ "$i" -lt "$1" ]; do
    echo "    #[cfg_attr(windows, ignore = \"the path has a backslash $i\")]"
    i=$((i + 1))
  done > "$tmp/src/a.rs"
  printf '#[ignore]\n// ignore it\n#[test]\n' > "$tmp/src/sub/b.rs"
  echo '#[ignore = "this file is not Rust"]' > "$tmp/src/c.txt"
}

make_src 7
make_out "$tmp/eq" headless 101 3
make_out "$tmp/eq" window 101 5
# the test code builds for Windows with no error: cargo's last line says exit 0 and no error
echo "# windows-check: shape=tests target=x86_64-pc-windows-msvc cargo-exit=0 errors=0 files=0 commit=abc123def456" > "$tmp/eq/windows-tests.txt"
numbers "3 5 7"
case_ "ratchet: the numbers as they are pass" 0 "headless: 3 errors (2 files), as the file allows: ok" ratchet_ "$tmp/eq"
case_ "ratchet: and name the commit they were measured on" 0 "measured on abc123def456" ratchet_ "$tmp/eq"
case_ "ratchet: the third number is the tests that are ignored, counted in the .rs files" 0 "tests: 7 tests are ignored on Windows, as the file allows: ok" ratchet_ "$tmp/eq"
case_ "ratchet: and the test code is held at 0 errors" 0 "tests: 0 errors (0 files), as it is held" ratchet_ "$tmp/eq"
numbers "3 5 6"
case_ "ratchet: a number that grew fails and says which and by how much" 1 "tests: 7 tests are ignored on Windows, the file allows 6: it GREW by 1" ratchet_ "$tmp/eq"
case_ "ratchet: the other two are still read" 1 "window: 5 errors (1 files), as the file allows: ok" ratchet_ "$tmp/eq"
numbers "3 5 7"
make_src 8
case_ "ratchet: one more ignored test than the file allows fails" 1 "tests: 8 tests are ignored on Windows, the file allows 7" ratchet_ "$tmp/eq"
make_src 7
numbers "9 5 7"
case_ "ratchet: a number that shrank passes and says lower the file to N" 0 "headless: 3 errors, the file allows 9: lower the file to 3" ratchet_ "$tmp/eq"
case_ "ratchet: and says what the whole line would read" 0 "would read: 3 5 7" ratchet_ "$tmp/eq"
numbers "3 5 9"
case_ "ratchet: fewer tests ignored than the file allows passes and says lower the file to N" 0 "tests: 7 tests are ignored on Windows, the file allows 9: lower the file to 7" ratchet_ "$tmp/eq"
case_ "ratchet: and says what the whole line would read then" 0 "would read: 3 5 7" ratchet_ "$tmp/eq"
make_out "$tmp/te" tests 101 2
numbers "3 5 7"
case_ "ratchet: an error in the test code fails: it is held at 0, whatever the third number says" 1 "tests: 2 errors in the test code: it has none on Windows and is held at 0" ratchet_ "$tmp/te" tests
case_ "ratchet: a source folder that is not there is a mistake of the caller" 2 "there is no folder of sources" env WIN_ERRORS_FILE="$tmp/numbers.txt" WIN_OUT="$tmp/eq" WIN_SRC="$tmp/no-src" "$ratchet" tests
numbers "3 5 7"
case_ "ratchet: one shape alone" 0 "headless: 3 errors" ratchet_ "$tmp/eq" headless
numbers "3 5 7"
rm "$tmp/eq/windows-tests.txt"
case_ "ratchet: a missing output is a mistake of the caller" 2 "tests: there is no output" ratchet_ "$tmp/eq"
case_ "ratchet: a shape that is not asked for need not be there" 0 "window: 5 errors" ratchet_ "$tmp/eq" headless window

make_out "$tmp/fail" headless 101 0
numbers "404 424 843"
case_ "ratchet: cargo failed with no counted error is a failure, not 0" 1 "cargo failed (exit 101) with no counted error" ratchet_ "$tmp/fail" headless
mkdir -p "$tmp/cut"
body > "$tmp/cut/windows-headless.txt"
case_ "ratchet: an output with no last line did not end" 1 "the check did not end" ratchet_ "$tmp/cut" headless
make_out "$tmp/clean" headless 0 0
echo "# windows-check: shape=headless target=x cargo-exit=0 errors=0 files=0 commit=abc" > "$tmp/clean/windows-headless.txt"
numbers "0 0 0"
case_ "ratchet: zero and zero allowed passes" 0 "headless: 0 errors" ratchet_ "$tmp/clean" headless
make_out "$tmp/one" headless 101 1
case_ "ratchet: with 0 allowed, one new error fails" 1 "it GREW by 1" ratchet_ "$tmp/one" headless

numbers "3 5"
case_ "ratchet: a numbers file with two numbers is refused" 2 "must hold ONE line of three whole numbers" ratchet_ "$tmp/eq" headless
numbers "3 5 7 9"
case_ "ratchet: and one with four" 2 "must hold ONE line of three whole numbers" ratchet_ "$tmp/eq" headless
numbers "3 5 x7"
case_ "ratchet: and one that is not numbers" 2 "must hold ONE line of three whole numbers" ratchet_ "$tmp/eq" headless
numbers "3  5 7"
case_ "ratchet: two spaces are not the format" 2 "must hold ONE line" ratchet_ "$tmp/eq" headless
printf '3 5 7\n1 2 3\n' > "$tmp/numbers.txt"
case_ "ratchet: a second line is refused" 2 "must hold ONE line: there is more" ratchet_ "$tmp/eq" headless
: > "$tmp/numbers.txt"
case_ "ratchet: an empty file is refused" 2 "must hold ONE line of three whole numbers" ratchet_ "$tmp/eq" headless
numbers "3 5 7"
case_ "ratchet: offscreen is not held" 2 "offscreen is not held" ratchet_ "$tmp/eq" offscreen
case_ "ratchet: no numbers file" 2 "there is no numbers file" env WIN_ERRORS_FILE="$tmp/nothing.txt" WIN_OUT="$tmp/eq" "$ratchet" headless
printf '3 5 7' > "$tmp/numbers.txt"
case_ "ratchet: the last newline is not needed" 0 "headless: 3 errors" ratchet_ "$tmp/eq" headless

# --- the real file of the repository --------------------------------------------------------------------------------------------------
# shellcheck disable=SC2016 # the quotes keep $1 for the inner bash
case_ "the numbers file of the repository is one line of three whole numbers" 0 "" bash -c '
  read -r a b c extra < "$1/.github/windows-errors.txt" && [ -z "$extra" ] &&
  [ "$a" -ge 0 ] && [ "$b" -ge 0 ] && [ "$c" -ge 0 ]' _ "$(cd "$here/../.." && pwd)"

# --- check.sh with a stand-in cargo ----------------------------------------------------------------------------------------------------
mkdir -p "$tmp/bin" "$tmp/sysroot/lib/rustlib/x86_64-pc-windows-msvc/lib"
cat > "$tmp/bin/cargo" <<'EOF'
#!/bin/sh
# A stand-in: records how it was called (only the few variables check.sh sets for it, never the environment), prints the made-up text.
echo "ARGS $*" > "$FAKE_CARGO_LOG"
echo "RC=${RC_x86_64_pc_windows_msvc:-} DA=${CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS:-} TD=${CARGO_TARGET_DIR:-} RF=${RUSTFLAGS:-}" >> "$FAKE_CARGO_LOG"
echo "RCA=${RC_aarch64_pc_windows_msvc:-}" >> "$FAKE_CARGO_LOG"
cat "$FAKE_CARGO_TEXT" >&2
exit "${FAKE_CARGO_EXIT:-101}"
EOF
chmod +x "$tmp/bin/cargo"
body > "$tmp/three.txt"
echo "error: failed to run custom build command for \`gpui-pre v0.3.9\`" > "$tmp/nolines.txt"
: > "$tmp/empty.txt"
fake_check() {
  # fake_check SHAPE TEXT_FILE CARGO_EXIT [VAR=value ...]
  local shape=$1 text=$2 code=$3
  shift 3
  env PATH="$tmp/bin:$PATH" FAKE_CARGO_LOG="$tmp/cargo.log" FAKE_CARGO_TEXT="$text" FAKE_CARGO_EXIT="$code" \
    CARGO_TARGET_DIR="$tmp/target" WIN_OUT="$tmp/win" WIN_SYSROOT="$tmp/sysroot" "$@" "$check" "$shape"
}
case_ "check: headless prints ONE line, SHAPE ERRORS FILES, and keeps cargo's status" 101 "headless 3 2" fake_check headless "$tmp/three.txt" 101
log_has "check: headless runs cargo with its flags" "ARGS check --locked --release --no-default-features --target x86_64-pc-windows-msvc --keep-going --message-format short"
log_lacks "check: headless has no stand-ins" "RC=/" "DA=true"
case_ "check: its output ends with the line ratchet.sh reads" 0 "cargo-exit=101 errors=3 files=2" tail -n 1 "$tmp/win/windows-headless.txt"
case_ "check: the output has what cargo printed" 0 "src/b.rs:30:9: error: cannot find macro" cat "$tmp/win/windows-headless.txt"

# Mended to the new fact (the window shapes leave the Luau engine out: it is a default feature, and a Mac has no C++ compiler for the target): the
# defaults are off and the window is asked for by name, where the shape used to ask for no flag at all.
case_ "check: window prints ONE line, SHAPE ERRORS FILES, and keeps cargo's status" 101 "window 3 2" fake_check window "$tmp/three.txt" 101
log_has "check: window has no default features and no Luau engine (the window by name), runs with the resource stand-in and debug assertions" "ARGS check --locked --release --no-default-features --features gui --target x86_64-pc-windows-msvc --keep-going --message-format short" "RC=$stub " "DA=true"
case_ "check: --dry-run of window says the same flags and runs nothing" 0 "command:    cargo check --locked --release --no-default-features --features gui --target x86_64-pc-windows-msvc" env CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot" "$check" --dry-run window
case_ "check: tests" 101 "tests 3 2" fake_check tests "$tmp/three.txt" 101
log_has "check: tests runs cargo with --no-default-features --tests" "ARGS check --locked --release --no-default-features --tests --target"
log_lacks "check: tests has no stand-ins" "RC=/" "DA=true"
case_ "check: offscreen" 101 "offscreen 3 2" fake_check offscreen "$tmp/three.txt" 101
# Mended to the new fact, as the window above: offscreen is the window with the scripted harness, and has no Luau engine either.
log_has "check: offscreen runs cargo with --no-default-features --features offscreen and the stand-ins" "ARGS check --locked --release --no-default-features --features offscreen --target" "RC=$stub " "DA=true"
log_has "check: WIN_SYSROOT becomes the sysroot of rustc" "RF=--sysroot=$tmp/sysroot"

case_ "check: a cargo that failed with no counted error says FAILED, not 0, and its status" 101 "headless FAILED 0" fake_check headless "$tmp/nolines.txt" 101
case_ "check: and says so in words on stderr" 101 "cargo failed (exit 101) and printed no error with a place" fake_check headless "$tmp/nolines.txt" 101
case_ "check: a clean tree is 0 and exit 0" 0 "headless 0 0" fake_check headless "$tmp/empty.txt" 0
case_ "check: and its last line says exit 0" 0 "cargo-exit=0 errors=0" tail -n 1 "$tmp/win/windows-headless.txt"
rm -f "$tmp/github_output"
case_ "check: a GitHub run writes errors, files and status" 101 "headless 3 2" fake_check headless "$tmp/three.txt" 101 GITHUB_OUTPUT="$tmp/github_output"
case_ "check: errors=3 is in the file for GitHub" 0 "errors=3" cat "$tmp/github_output"
case_ "check: and status=101" 0 "status=101" cat "$tmp/github_output"
rm -f "$tmp/github_output"
fake_check headless "$tmp/nolines.txt" 101 GITHUB_OUTPUT="$tmp/github_output" > /dev/null 2>&1
case_ "check: a failure with no counted error is errors=FAILED for GitHub" 0 "errors=FAILED" cat "$tmp/github_output"

case_ "check: no CARGO_TARGET_DIR outside CI is refused" 2 "set CARGO_TARGET_DIR" env -u CARGO_TARGET_DIR -u GITHUB_ACTIONS WIN_SYSROOT="$tmp/sysroot" "$check" headless
case_ "check: the repository's own target/ is refused" 2 "the repository's own target/" env -u GITHUB_ACTIONS CARGO_TARGET_DIR="$(cd "$here/../.." && pwd)/target" WIN_SYSROOT="$tmp/sysroot" "$check" headless
case_ "check: a shape it does not know" 2 "unknown shape" env CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot" "$check" nothing
case_ "check: a sysroot with no Windows library" 2 "has no lib/rustlib/x86_64-pc-windows-msvc" env CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/nowhere" "$check" headless
case_ "check: --dry-run runs nothing and says what it would" 0 "command:    cargo check --locked --release --no-default-features --target x86_64-pc-windows-msvc" env CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot" "$check" --dry-run headless
case_ "check: out-dir is under the caller's target folder" 0 "$tmp/target/windows-check" env -u WIN_OUT CARGO_TARGET_DIR="$tmp/target" "$check" out-dir
case_ "check: WIN_OUT wins" 0 "$tmp/elsewhere" env WIN_OUT="$tmp/elsewhere" CARGO_TARGET_DIR="$tmp/target" "$check" out-dir
case_ "check: in CI with no target folder the default is used" 0 "/target/windows-check" env -u CARGO_TARGET_DIR -u WIN_OUT GITHUB_ACTIONS=true "$check" out-dir

# --- the other Windows target (Arm64): its own folder, its own stand-in, its own library ------------------------------------------------
# The file names carry the shape and not the target, and ratchet.sh reads them for the numbers of x86_64-pc-windows-msvc: a run for another
# target in the same CARGO_TARGET_DIR must not write over them.
arm=aarch64-pc-windows-msvc
case_ "check: the other target writes to a folder with its name" 0 "$tmp/target/windows-check-$arm" env -u WIN_OUT WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" "$check" out-dir
# shellcheck disable=SC2016 # the quotes keep $1 and $2 for the inner bash
case_ "check: and the first target keeps the folder it always had, to the letter" 0 "" env -u WIN_OUT -u WIN_TARGET CARGO_TARGET_DIR="$tmp/target" bash -c '[ "$("$1" out-dir)" = "$2" ]' _ "$check" "$tmp/target/windows-check"
mkdir -p "$tmp/sysroot_arm/lib/rustlib/$arm/lib"
case_ "check: a sysroot that holds only the x64 library is refused for Arm64 with the target's name" 2 "has no lib/rustlib/$arm" env WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot" "$check" window
case_ "check: --dry-run for Arm64 names the target, the resource stand-in of that target and the command" 0 "RC_aarch64_pc_windows_msvc: $stub" env WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot_arm" "$check" --dry-run window
case_ "check: and the command asks cargo for that target, with no Luau engine as the x64 window has none" 0 "command:    cargo check --locked --release --no-default-features --features gui --target $arm --keep-going --message-format short" env WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot_arm" "$check" --dry-run window
case_ "check: and says the text goes to the folder of that target" 0 "output:     $tmp/target/windows-check-$arm/windows-window.txt" env -u WIN_OUT WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot_arm" "$check" --dry-run window
case_ "check: Arm64 window with the stand-in cargo prints the one line and keeps cargo's status" 101 "window 3 2" fake_check window "$tmp/three.txt" 101 WIN_TARGET=$arm WIN_SYSROOT="$tmp/sysroot_arm"
log_has "check: cargo is asked for Arm64, with the Arm64 resource stand-in and debug assertions" "ARGS check --locked --release --no-default-features --features gui --target $arm --keep-going --message-format short" "RCA=$stub" "DA=true"
case_ "check: the output of Arm64 says its target in the last line" 0 "shape=window target=$arm cargo-exit=101 errors=3 files=2" tail -n 1 "$tmp/win/windows-window.txt"
# ratchet.sh asks `check.sh out-dir` when it is not told where to read, so the same WIN_TARGET sends it to the Arm64 folder, with a numbers file of its own
make_out "$tmp/target/windows-check-$arm" window 101 5
make_out "$tmp/target/windows-check" window 101 3
numbers "0 5 7"
case_ "ratchet: with WIN_TARGET it reads the folder of that target and not the x64 one" 0 "window: 5 errors" env -u WIN_OUT WIN_TARGET=$arm CARGO_TARGET_DIR="$tmp/target" WIN_ERRORS_FILE="$tmp/numbers.txt" WIN_SRC="$tmp/src" "$ratchet" window
case_ "ratchet: and without it the x64 folder, whose text the Arm64 run did not write over" 0 "window: 3 errors, the file allows 5: lower the file to 3" env -u WIN_OUT -u WIN_TARGET CARGO_TARGET_DIR="$tmp/target" WIN_ERRORS_FILE="$tmp/numbers.txt" WIN_SRC="$tmp/src" "$ratchet" window
case_ "check: no argument says how to use it" 2 "check.sh count FILE" "$check"
case_ "check: two shapes at once are refused" 2 "usage: check.sh headless|window|tests|offscreen" env CARGO_TARGET_DIR="$tmp/target" WIN_SYSROOT="$tmp/sysroot" "$check" headless window
case_ "check: --help says how to use it and exits 0" 0 "check.sh count FILE" "$check" --help

# --- rc-stub.sh ---------------------------------------------------------------------------------------------------------------------------
case_ "stub: answers the probe like windres" 0 "GNU windres" "$stub" -V
case_ "stub: writes the empty file it was asked for" 0 "" "$stub" -DRC_INVOKED --output "$tmp/out.res" "$tmp/in.rc"
# shellcheck disable=SC2016 # the quotes keep $1 for the inner sh
case_ "stub: and the file is there and empty" 0 "" sh -c 'test -f "$1" && ! test -s "$1"' _ "$tmp/out.res"
case_ "stub: is executable" 0 "" test -x "$stub"

if [ "$failed" -ne 0 ]; then
  echo "$failed of $cases cases FAILED"
  exit 1
fi
echo "all $cases cases passed"
