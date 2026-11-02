#!/bin/bash
# test_retest_alone.sh: proves release/runner/retest_alone.sh (fix166, b608) with a stand-in `cargo`: a script that prints what a whole run or an
# alone run of cargo test prints, and writes down how it was called. Nothing here runs a real cargo or a real test, or touches the repository, the
# network or a runner. Each case is a few small processes; the real clock is never waited for.
#
#   bash release/runner/test_retest_alone.sh
#
# bash 3.2 is enough. It ends with one line, `test_retest_alone: N checks, F failed`, and exits 1 when F is not 0.

here=$(cd "$(dirname "$0")" && pwd)
script="$here/retest_alone.sh"
T=$(mktemp -d "${TMPDIR:-/tmp}/retest_alone_test.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT

checks=0
failed=0
ok() { checks=$((checks + 1)); echo "ok   $1"; }
bad() { checks=$((checks + 1)); failed=$((failed + 1)); echo "FAIL $1"; }
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: got '$2', wanted '$3'"; fi; }
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1: '$3' is not in: $2" ;; esac; }
hasnt() { case "$2" in *"$3"*) bad "$1: '$3' is in: $2" ;; *) ok "$1" ;; esac; }

mkdir -p "$T/bin"
# The stand-in cargo. Every call adds its arguments, one line a call, to $STAND_IN_CALLS. A call without --exact is the whole run: it prints
# the text in $STAND_IN_FIRST and ends with $STAND_IN_FIRST_RC (101 when not said). A call with --exact is an alone run and the test's name is
# its last argument: a name in $STAND_IN_BAD fails again, one in $STAND_IN_OKFAIL prints its ok line and ends with a failure all the same (the
# binary was killed after the test), one in $STAND_IN_NONE matches no test (cargo says ok and runs nothing), any other passes.
cat >"$T/bin/cargo" <<'EOF'
#!/bin/sh
echo "$*" >>"${STAND_IN_CALLS:-/dev/null}"
exact=no
for a in "$@"; do [ "$a" != --exact ] || exact=yes; done
if [ "$exact" = no ]; then
  [ -z "${STAND_IN_FIRST:-}" ] || cat "$STAND_IN_FIRST"
  exit "${STAND_IN_FIRST_RC:-101}"
fi
for name; do :; done
case " ${STAND_IN_BAD:-} " in
  *" $name "*)
    echo "running 1 test"
    echo "test $name ... FAILED"
    echo
    echo "failures:"
    echo
    echo "---- $name stdout ----"
    echo "thread panicked: still wrong when alone"
    echo
    echo "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 12 filtered out"
    echo "error: test failed, to rerun pass \`--bin cursio\`"
    exit 101
    ;;
esac
case " ${STAND_IN_OKFAIL:-} " in
  *" $name "*)
    echo "running 1 test"
    echo "test $name ... ok"
    echo
    echo "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out"
    echo "error: process didn't exit successfully: the test binary was killed"
    exit 101
    ;;
esac
case " ${STAND_IN_NONE:-} " in
  *" $name "*)
    echo "running 0 tests"
    echo
    echo "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out"
    exit 0
    ;;
esac
echo "running 1 test"
echo "test $name ... ok"
echo
echo "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out"
exit 0
EOF
chmod +x "$T/bin/cargo"

# add_failed FILE TARGET NAME...: adds to FILE what a whole run prints for one binary in which NAME... failed, ending with the line that cargo
# writes for TARGET.
add_failed() {
  local file=$1 target=$2 n
  shift 2
  {
    echo "running 120 tests"
    echo "test one::passes ... ok"
    for n in "$@"; do echo "test $n ... FAILED"; done
    echo "test two::passes ... ok"
    echo
    echo "failures:"
    for n in "$@"; do echo "    $n"; done
    echo
    echo "test result: FAILED. $((120 - $#)) passed; $# failed; 0 ignored; 0 measured; 0 filtered out; finished in 41.20s"
    echo
    echo "error: test failed, to rerun pass \`$target\`"
  } >>"$file"
}
first() { : >"$T/first.txt"; }

# run [VAR=value ...]: the script around the stand-in cargo, with the whole run's text in $T/first.txt. OUT is everything it printed and RC its exit.
run() {
  : >"$T/calls"
  rm -f "$T/summary.md"
  OUT=$(env PATH="$T/bin:$PATH" STAND_IN_CALLS="$T/calls" STAND_IN_FIRST="$T/first.txt" RUNNER_TEMP="$T" GITHUB_STEP_SUMMARY="$T/summary.md" "$@" \
    bash "$script" cargo test --locked --release --features offscreen --no-fail-fast 2>&1)
  RC=$?
}
calls() { grep -c . "$T/calls"; }
alone() { grep -c -- '--exact' "$T/calls"; }
call() { sed -n "$1p" "$T/calls"; }
summary() { cat "$T/summary.md" 2>/dev/null; }
WHOLE="test --locked --release --features offscreen --no-fail-fast"

echo "== a run that passes"
first
echo "test result: ok. 120 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out" >"$T/first.txt"
run STAND_IN_FIRST_RC=0
is "a green run: the step is green" "$RC" 0
is "cargo was called once" "$(calls)" 1
has "its own output is shown" "$OUT" "test result: ok. 120 passed"
hasnt "the script says nothing" "$OUT" "retest_alone:"
is "there is no summary" "$(summary)" ""

echo "== two tests that pass alone"
first
add_failed "$T/first.txt" '--bin cursio' server::tests::slow_b chat_ui::tests::clock_a
run
is "both pass alone: the step is green" "$RC" 0
has "the whole run's output was shown as it came" "$OUT" "running 120 tests"
has "it counts the failed tests" "$OUT" "retest_alone: 2 tests failed in the whole run. Each is run again alone, one thread, with the same flags."
has "the first is named, in the order of the names" "$OUT" "retest_alone: [1/2] chat_ui::tests::clock_a: passed alone"
has "and the second" "$OUT" "retest_alone: [2/2] server::tests::slow_b: passed alone"
has "it says the step passes" "$OUT" "the step passes"
is "cargo was called three times: the run and one alone run for each test" "$(calls)" 3
is "two of them alone" "$(alone)" 2
is "the first alone run is ONE test, one thread, the first run's flags and the target cargo named" "$(call 2)" "$WHOLE --bin cursio -- --exact --test-threads 1 chat_ui::tests::clock_a"
is "and the second is the other test, by itself" "$(call 3)" "$WHOLE --bin cursio -- --exact --test-threads 1 server::tests::slow_b"
has "the job's summary says how many passed alone and how many did not" "$(summary)" "### Tests that failed in the whole run: 2 passed alone, 0 failed alone too"
has "it names the first" "$(summary)" '- `chat_ui::tests::clock_a`'
has "and the second" "$(summary)" '- `server::tests::slow_b`'
hasnt "and calls nothing a failure" "$(summary)" "They are failures"
hasnt "no annotation outside a runner" "$OUT" "::warning::"
run GITHUB_ACTIONS=true
has "on a runner each name is a warning" "$OUT" "::warning::retest_alone: chat_ui::tests::clock_a failed in the whole run and passed alone"
hasnt "and none is an error" "$OUT" "::error::"
is "the folder of logs is gone" "$(ls -d "$T"/retest_alone.* 2>/dev/null | wc -l | tr -d ' ')" 0
run RETEST_KEEP=1
is "with RETEST_KEEP it stays" "$(ls -d "$T"/retest_alone.* 2>/dev/null | wc -l | tr -d ' ')" 1
rm -rf "$T"/retest_alone.*

echo "== one that fails alone too"
first
add_failed "$T/first.txt" '--bin cursio' server::tests::real chat_ui::tests::clock_a
run STAND_IN_BAD=server::tests::real GITHUB_ACTIONS=true
is "the step is red, with the first run's exit code" "$RC" 101
has "the one that passes alone is said so" "$OUT" "[1/2] chat_ui::tests::clock_a: passed alone"
has "the other is named as failed alone too" "$OUT" "[2/2] server::tests::real: FAILED alone too (exit 101)"
has "the alone run's own output is shown" "$OUT" "thread panicked: still wrong when alone"
has "the step says why it is red" "$OUT" "the step ends red: 1 of them fail alone too"
has "an error annotation names it" "$OUT" "::error::retest_alone: server::tests::real failed in the whole run and failed alone too"
has "and a warning names the other" "$OUT" "::warning::retest_alone: chat_ui::tests::clock_a failed in the whole run and passed alone"
has "the summary says how it went" "$(summary)" "### Tests that failed in the whole run: 1 passed alone, 1 failed alone too"
has "and lists the failure" "$(summary)" "They are failures"
has "with its name" "$(summary)" '- `server::tests::real`'

echo "== a name that matches no test proves nothing"
run STAND_IN_NONE=chat_ui::tests::clock_a
is "cargo said ok and ran no test: still a failure" "$RC" 101
has "it is told as a failure" "$OUT" "[1/2] chat_ui::tests::clock_a: FAILED alone too (exit 0)"

echo "== an ok line is not enough: the alone run must also end well"
run STAND_IN_OKFAIL=chat_ui::tests::clock_a
is "a test whose ok line is followed by a failed exit: still a failure" "$RC" 101
has "it is told as a failure with the exit code" "$OUT" "[1/2] chat_ui::tests::clock_a: FAILED alone too (exit 101)"

echo "== two targets"
first
add_failed "$T/first.txt" '--bin cursio' bin_side::tests::one
add_failed "$T/first.txt" '--test other' other_side::two
run
is "each test is run again with its own target" "$RC" 0
is "the first with the binary" "$(call 2)" "$WHOLE --bin cursio -- --exact --test-threads 1 bin_side::tests::one"
is "the second with the integration test" "$(call 3)" "$WHOLE --test other -- --exact --test-threads 1 other_side::two"
first
add_failed "$T/first.txt" '--bin cursio' same::name
add_failed "$T/first.txt" '--test other' same::name
run
is "the same name failing in two targets is run again in each" "$(alone)" 2
has "one is counted as one failed test" "$OUT" "1 test failed in the whole run"

echo "== colours and the test binary's own arguments"
first
{
  echo "running 120 tests"
  printf 'test colour::tests::a ... \033[31mFAILED\033[0m\n'
  echo
  echo "test result: FAILED. 119 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out"
  printf '\033[1m\033[31merror\033[0m: test failed, to rerun pass `--bin cursio`\n'
} >"$T/first.txt"
run
is "a log with the colours of CARGO_TERM_COLOR=always is read all the same" "$RC" 0
is "and the alone run has the target from the coloured line" "$(call 2)" "$WHOLE --bin cursio -- --exact --test-threads 1 colour::tests::a"
first
add_failed "$T/first.txt" '--bin cursio' extra::tests::a
: >"$T/calls"
OUT=$(env PATH="$T/bin:$PATH" STAND_IN_CALLS="$T/calls" STAND_IN_FIRST="$T/first.txt" RUNNER_TEMP="$T" bash "$script" cargo test --locked --release -- --skip slow --test-threads 8 2>&1)
RC=$?
is "a command with the test binary's arguments is run again without them" "$(call 2)" "test --locked --release --bin cursio -- --exact --test-threads 1 extra::tests::a"
is "and the step is green" "$RC" 0

echo "== what is never run again"
first
echo 'error[E0425]: cannot find value `x` in this scope' >"$T/first.txt"
run
is "a compile error: the step keeps the exit code of the run" "$RC" 101
has "it says it named no failed test" "$OUT" "the run failed and names no failed test (a compile error, or a crash): not run again"
has "and that the step is red as it is" "$OUT" "the step ends red as it is (exit 101)"
is "nothing was run again" "$(calls)" 1
is "and the summary is untouched" "$(summary)" ""
run STAND_IN_FIRST_RC=3
is "another exit code of the run is kept" "$RC" 3
first
{
  echo "test one::a ... FAILED"
  echo "test one::b ... FAILED"
  echo "test result: FAILED. 117 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out"
  echo "error: test failed, to rerun pass \`--bin cursio\`"
} >"$T/first.txt"
run
is "counts that do not match: not run again" "$RC" 101
has "it says both numbers" "$OUT" "the run was cut or its count does not match (2 failed lines, 3 counted by cargo): not run again"
is "nothing was run again after it" "$(calls)" 1
first
{
  echo "test one::a ... FAILED"
  echo "thread 'x' panicked: out of memory"
  echo "error: test failed, to rerun pass \`--bin cursio\`"
} >"$T/first.txt"
run
is "a crash: a failed line and no summary line: not run again" "$RC" 101
has "it says 0 counted" "$OUT" "(1 failed lines, 0 counted by cargo)"
first
n=0
names=""
while [ "$n" -lt 21 ]; do
  n=$((n + 1))
  names="$names t::n$n"
done
# shellcheck disable=SC2086
add_failed "$T/first.txt" '--bin cursio' $names
run
is "21 failures are too many to be the load: not run again" "$RC" 101
has "it says so" "$OUT" "21 tests failed, too many to be the load (more than 20): not run again"
is "nothing was run again after that" "$(calls)" 1
first
add_failed "$T/first.txt" '--bin cursio' t::a t::b t::c
run RETEST_MAX=2
is "RETEST_MAX is the limit: three failures over a limit of two" "$RC" 101
has "it says the limit" "$OUT" "3 tests failed, too many to be the load (more than 2): not run again"
run RETEST_MAX=3
is "and three failures within a limit of three are run again" "$RC" 0
is "each alone" "$(alone)" 3
run RETEST_MAX=many
is "a limit that is no number is refused" "$RC" 2

echo "== the words of the script"
OUT=$(env PATH="$T/bin:$PATH" bash "$script" 2>&1)
RC=$?
is "no command: refused" "$RC" 2
has "with a line that says how to call it" "$OUT" "usage: retest_alone.sh COMMAND"
OUT=$(env PATH="$T/bin:$PATH" RUNNER_TEMP="$T" bash "$script" no-such-program-for-retest 2>&1)
RC=$?
is "a command that is not found ends with the shell's own 127" "$RC" 127

echo
echo "test_retest_alone: $checks checks, $failed failed"
[ "$failed" = 0 ]
