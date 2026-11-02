#!/bin/bash
# retest_alone.sh COMMAND [ARG...]: what the `Tests` step of ci.yml runs (fix166, b608), for example
#
#   bash release/runner/retest_alone.sh cargo test --locked --release --features offscreen --no-fail-fast
#
# Why. Our own Mac runs thirteen thousand tests at once beside the owner's workers, and a test that waits for a clock, a socket or a spawned
# program fails there when the Mac is loaded and passes alone in seconds. The merge gate settled this on 2026-10-20 (.par/tools/gateretry.py,
# the owner's `gate_retry`): a test that failed in the whole run is run again alone, and only one that fails alone too is a failure. CI
# did not do it, so one load-flake turned a run of an hour red and the run was started again by hand. This script is the same rule for CI.
#
# What it does. It runs COMMAND and shows its output as it comes. When COMMAND ends well, so does the script. When COMMAND ends red and its
# log names exactly which tests failed (every `test NAME ... FAILED` line counted, and the `test result: FAILED. N passed; M failed` lines of
# the run add up to the same number, so the run was whole), it runs each of those tests again ALONE, one after the other, with the flags of
# the first run and the target that cargo named for the failure:
#
#   cargo test --locked --release --features offscreen --no-fail-fast --bin cursio -- --exact --test-threads 1 NAME
#
#   * A test that passes alone failed under the load of the machine. The step does not fail for it: its name is written into the job's
#     summary ($GITHUB_STEP_SUMMARY) and into a warning, so that it is seen and mended (a test that reads the machine is mended, never skipped).
#   * A test that fails alone too is a failure. The step ends red, with the name and the alone run's own output.
#   * A name counts as passed alone only when the alone run ended well AND printed its `test NAME ... ok` line: a name that matches no test
#     (cargo runs nothing and says ok) proves nothing and stays a failure.
#   * Never run again: a compile error or a crash (no failed test named, or counts that do not match: the run was cut), and more than
#     RETEST_MAX failures (a real break fails many; a load fails a handful). The step then ends with the first run's own exit code.
#
# COMMAND should say --no-fail-fast: without it cargo stops at the first target that fails and the targets after it are never run (a
# crate with one test target does not feel the difference). Its arguments from `--` on are the test binary's own; the alone run drops them.
#
#   RETEST_MAX     20      the most failed names that are run again
#   RETEST_KEEP    1       keep the folder of logs (it is made under $RUNNER_TEMP, else $TMPDIR, and removed at the end)
#
# bash 3.2 (the one macOS ships) is enough, and so is GitHub's Linux image: sed, awk, grep, sort and tee are all it starts. It never touches
# the network, the repository or a file outside its own folder and the job's summary.

set -u

say() { echo "retest_alone: $*"; }

[ "$#" -ge 1 ] || {
  echo "retest_alone: usage: retest_alone.sh COMMAND [ARG...]   (for example: cargo test --locked --release --no-fail-fast)" >&2
  exit 2
}

MAX=${RETEST_MAX:-20}
case "$MAX" in '' | *[!0-9]* | ????*) echo "retest_alone: RETEST_MAX must be a whole number, not '$MAX'" >&2; exit 2 ;; esac
MAX=$((10#$MAX))

WORK=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/retest_alone.XXXXXX") || exit 2
if [ -z "${RETEST_KEEP:-}" ]; then
  trap 'rm -rf "$WORK"' EXIT
fi
LOG="$WORK/run.log"
ESC=$(printf '\033')

# plain FILE: FILE without the colours that CARGO_TERM_COLOR=always puts into cargo's own lines (the error line that names the target).
plain() { sed "s/${ESC}\[[0-9;]*[A-Za-z]//g" "$1"; }

# ---- the first run ---------------------------------------------------------------------------------------------------------------

"$@" 2>&1 | tee "$LOG"
first=${PIPESTATUS[0]}
[ "$first" -ne 0 ] || exit 0

# ---- what failed -----------------------------------------------------------------------------------------------------------------

plain "$LOG" >"$WORK/plain.log"
# One line `NAME<tab>TARGET` for each failed test, TARGET being what cargo says after the failed binary (`--bin cursio`); then the two
# counts: the `... FAILED` lines, and the sum of the `failed` numbers of the `test result: FAILED` lines.
counts=$(awk -v out="$WORK/failed.tsv" '
  /^test [^ ]+ \.\.\. FAILED$/ { n++; pend[n] = $2; lines++ }
  /^test result: FAILED\. [0-9]+ passed; [0-9]+ failed;/ { summed += $6 }
  /^error: test failed, to rerun pass `/ {
    target = $0
    sub(/^[^`]*`/, "", target)
    sub(/`.*$/, "", target)
    for (i = 1; i <= n; i++) print pend[i] "\t" target > out
    n = 0
  }
  END {
    for (i = 1; i <= n; i++) print pend[i] "\t" > out
    printf "%d %d\n", lines + 0, summed + 0
  }' "$WORK/plain.log")
lines=${counts% *}
summed=${counts#* }

stay_red() {
  say "$1: the step ends red as it is (exit $first)"
  exit "$first"
}

[ "$lines" -gt 0 ] || stay_red "the run failed and names no failed test (a compile error, or a crash): not run again"
[ "$lines" = "$summed" ] || stay_red "the run was cut or its count does not match ($lines failed lines, $summed counted by cargo): not run again"
sort -u "$WORK/failed.tsv" >"$WORK/pairs.tsv"
names=$(cut -f1 "$WORK/pairs.tsv" | sort -u | grep -c .)
[ "$names" -le "$MAX" ] || stay_red "$names tests failed, too many to be the load (more than $MAX): not run again"

# ---- each failed test again, alone -----------------------------------------------------------------------------------------------

# The command of the first run without the test binary's own arguments (from `--` on).
base=()
for arg in "$@"; do
  [ "$arg" != -- ] || break
  base+=("$arg")
done

total=$(grep -c . "$WORK/pairs.tsv")
noun="tests"
[ "$names" != 1 ] || noun="test"
say "$names $noun failed in the whole run. Each is run again alone, one thread, with the same flags."
passed=()
failed=()
i=0
while IFS=$'\t' read -r name target; do
  i=$((i + 1))
  one="$WORK/alone.$i.log"
  words=()
  [ -z "$target" ] || read -r -a words <<<"$target"
  "${base[@]}" ${words[@]+"${words[@]}"} -- --exact --test-threads 1 "$name" >"$one" 2>&1 </dev/null
  rc=$?
  plain "$one" >"$one.plain"
  if [ "$rc" -eq 0 ] && grep -q -x -F "test $name ... ok" "$one.plain"; then
    say "[$i/$total] $name: passed alone"
    passed+=("$name")
  else
    say "[$i/$total] $name: FAILED alone too (exit $rc); the last of its output:"
    tail -n 40 "$one.plain"
    failed+=("$name")
  fi
done <"$WORK/pairs.tsv"

# ---- what is said ----------------------------------------------------------------------------------------------------------------

annotate() { [ -z "${GITHUB_ACTIONS:-}" ] || echo "::$1::retest_alone: $2"; }

if [ "${#passed[@]}" -gt 0 ]; then
  for name in ${passed[@]+"${passed[@]}"}; do
    annotate warning "$name failed in the whole run and passed alone: the load of the runner, not the code. Mend the test if its name comes back."
  done
fi
if [ "${#failed[@]}" -gt 0 ]; then
  for name in ${failed[@]+"${failed[@]}"}; do
    annotate error "$name failed in the whole run and failed alone too"
  done
fi

if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  {
    echo "### Tests that failed in the whole run: ${#passed[@]} passed alone, ${#failed[@]} failed alone too"
    echo
    if [ "${#failed[@]}" -gt 0 ]; then
      echo "These failed in the whole run and failed again when run alone, one thread. They are failures:"
      echo
      for name in ${failed[@]+"${failed[@]}"}; do echo "- \`$name\`"; done
      echo
    fi
    if [ "${#passed[@]}" -gt 0 ]; then
      echo "These failed in the whole run and passed when run again alone, one thread. The load of the runner made them fail, so they do not fail the step."
      echo "A name that comes back often is a test that reads the machine: mend it, never skip it."
      echo
      for name in ${passed[@]+"${passed[@]}"}; do echo "- \`$name\`"; done
    fi
  } >>"$GITHUB_STEP_SUMMARY" 2>/dev/null || true
fi

say "again alone: ${#passed[@]} passed, ${#failed[@]} failed"
if [ "${#failed[@]}" -gt 0 ]; then
  say "the step ends red: ${#failed[@]} of them fail alone too"
  exit "$first"
fi
say "the step passes: every test that failed in the run passed alone (they are named in the job's summary)"
exit 0
