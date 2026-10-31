#!/bin/bash
# ratchet.sh: the errors of the Windows check may only go down. It reads what check.sh wrote and compares it with the three numbers of
# .github/windows-errors.txt (ONE line: `headless window tests`, in that order, the most each shape may have today):
#
#   release/windows/ratchet.sh [SHAPE ...]     SHAPE is headless, window or tests; with none given, all three are read
#
# - a number that GREW is a failure (exit 1), and the message says which shape and by how much: the new error is mended, the file is never
#   raised to make a check pass;
# - a number that SHRANK is a success that says `lower the file to N`: whoever lands the mend lowers the file in the same commit, so the
#   gain is held (the file reaches `0 0 0` and from then on any Windows error is a red);
# - a check that did not end, or that failed with no counted error, is a failure of its own (exit 1), never read as 0;
# - exit 2: the file or an output is missing or not as it should be, a mistake of the caller.
#
# The outputs are found where check.sh wrote them: WIN_OUT, or the folder that `check.sh out-dir` names (which asks for the same
# CARGO_TARGET_DIR that check.sh had). WIN_ERRORS_FILE names another numbers file (the tests of these scripts use it).
#
# bash 3.2 (the one macOS ships) is enough.

set -u

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
file=${WIN_ERRORS_FILE:-$root/.github/windows-errors.txt}
TRAILER='# windows-check:'

# A line for the person, and for the page of the job when this runs on GitHub (LEVEL is error or notice).
say() { echo "ratchet.sh: $*"; }
flag() {
  local level=$1
  shift
  if [ "$level" = error ]; then echo "ratchet.sh: $*" >&2; else echo "ratchet.sh: $*"; fi
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::$level::ratchet.sh: $*"
}
stop() {
  local code=$1
  shift
  flag error "$@"
  exit "$code"
}

# The numbers file: three whole numbers on one line and nothing else.
[ -f "$file" ] || stop 2 "there is no numbers file at $file"
if ! [[ $(sed -n '1p' "$file") =~ ^([0-9]+)\ ([0-9]+)\ ([0-9]+)$ ]]; then
  stop 2 "$file must hold ONE line of three whole numbers, \`headless window tests\`, for example \`404 424 843\`"
fi
allow_headless=${BASH_REMATCH[1]}
allow_window=${BASH_REMATCH[2]}
allow_tests=${BASH_REMATCH[3]}
[ -z "$(sed '1d' "$file" | tr -d ' \t\r\n')" ] || stop 2 "$file must hold ONE line: there is more after the first"

shapes=("$@")
[ ${#shapes[@]} -gt 0 ] || shapes=(headless window tests)
for shape in "${shapes[@]}"; do
  case "$shape" in
    headless | window | tests) ;;
    *) stop 2 "unknown shape '$shape': the file holds headless, window and tests (offscreen is not held)" ;;
  esac
done

out_dir=${WIN_OUT:-}
if [ -z "$out_dir" ]; then
  out_dir=$("$here/check.sh" out-dir) || stop 2 "do not know where check.sh wrote: give ratchet.sh the same CARGO_TARGET_DIR that check.sh had, or WIN_OUT"
fi

bad=0
lowered=0
for shape in "${shapes[@]}"; do
  case "$shape" in
    headless) allowed=$allow_headless ;;
    window) allowed=$allow_window ;;
    tests) allowed=$allow_tests ;;
  esac
  out=$out_dir/windows-$shape.txt
  [ -f "$out" ] || stop 2 "$shape: there is no output at $out: run \`release/windows/check.sh $shape\` first"
  read -r errors files status <<<"$("$here/check.sh" count "$out")"
  commit=$(sed -n "s/^$TRAILER .* commit=\\([^ ]*\\).*/\\1/p" "$out" | tail -n 1)
  if [ "$status" = none ]; then
    flag error "$shape: the output has no last line from check.sh, so the check did not end (killed, or out of time?): $out"
    bad=1
    continue
  fi
  if [ "$status" -ne 0 ] && [ "$errors" -eq 0 ]; then
    flag error "$shape: cargo failed (exit $status) with no counted error, so it is not 0 errors: a build script, a dependency or the target itself, see $out"
    bad=1
    continue
  fi
  if [ "$errors" -gt "$allowed" ]; then
    flag error "$shape: $errors errors, the file allows $allowed: it GREW by $((errors - allowed)); mend the new ones (docs/WINDOWS.md says how to read them), never raise the file"
    bad=1
  elif [ "$errors" -lt "$allowed" ]; then
    flag notice "$shape: $errors errors, the file allows $allowed: lower the file to $errors"
    case "$shape" in
      headless) allow_headless=$errors ;;
      window) allow_window=$errors ;;
      tests) allow_tests=$errors ;;
    esac
    lowered=1
  else
    say "$shape: $errors errors ($files files), as the file allows: ok${commit:+ (measured on $commit)}"
  fi
done

if [ "$lowered" = 1 ]; then
  say "so .github/windows-errors.txt would read: $allow_headless $allow_window $allow_tests"
fi
exit "$bad"
