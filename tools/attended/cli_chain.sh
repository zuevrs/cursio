#!/bin/bash
# The tool's own command, `cursio screen attended`, from the program of a pane to a stand-in window, as unit tests in a profile of its own: from the Go to a press, the window that is the
# Thread's own, the person's pause and own input, the Stop and the revoked leave. Everything outside the code under test is a stand-in: the screen is one sample window kept in memory, the agent's
# adapter is a stand-in, and the programs of the panes are shells that the tests keep. No app window opens, no real agent runs, nothing is captured or typed, and the person's own door is never
# looked for: `CURSIO_HOME` names a profile of this run's own, and so does `TMPDIR`.
#
# Usage: bash tools/attended/cli_chain.sh [OUTDIR [BINARY]]
#   Run it in a checkout of the commit to be tested, on a computer that builds test programs. It builds and runs the tests named below (the offscreen shape, `cargo test --locked --release`); a
#   filter that matched no test is a failure, never a pass. OUTDIR gets the tests' own output (`tests.out`) and the command's lines (`binary.out`).
#   BINARY, if given, is a built `cursio`: its own `screen attended` is then run against an empty profile, to show what a program of a pane sees where nothing answers (status 2 and the words).
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
OUT="${1:-$(mktemp -d /tmp/cursio-cli-chain-out.XXXXXX)}"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd -P)
BIN="${2:-}"
T=$(mktemp -d /tmp/cursio-cli-chain.XXXXXX)
T=$(cd "$T" && pwd -P)
mkdir -p "$T/home" "$T/tmp" "$T/empty"
pass=0
fail=0
ok() { echo "ok   - $1"; pass=$((pass + 1)); }
no() { echo "FAIL - $1"; fail=$((fail + 1)); }
# What a program of this run is told of the person's own things: nothing.
clean() { env -u CLAUDE_CONFIG_DIR -u CODEX_HOME -u CURSIO_PANE -u CURSIO_SOCK -u CURSIO_BIN -u CURSIO_SCRIPT CURSIO_CONFIG=/dev/null CURSIO_PERSIST=0 "$@"; }

# The chain: the command and its door, the relay and its word of who calls, the station, the strip's questions, and the window's own side of the Go and the Stop.
NEW="the_command_takes_no_words a_program_of_a_pane_looks_is_not_let_work_until_the_person_says_yes_and_reaches_nothing_after_the_stop \
the_command_reaches_the_window_only_from_the_pane_of_the_thread_that_was_lent_it the_persons_pause_refuses_the_press_that_worked_a_moment_before \
the_persons_own_input_pauses_the_press_and_a_revoked_leave_closes_the_door_for_it the_command_says_so_when_nothing_answers_at_its_door"
(
  cd "$root" || exit 2
  clean CURSIO_HOME="$T/home" TMPDIR="$T/tmp" RUST_MIN_STACK=67108864 \
    cargo test --locked --release --features offscreen -- screen::attended_host:: workspace::attended_front_tests::
) > "$OUT/tests.out" 2>&1
code=$?
if [ "$code" = 0 ]; then ok "the tests ended well"; else no "the tests ended with $code (see $OUT/tests.out)"; fi
if grep -E '^test result: ok\. [1-9][0-9]* passed; 0 failed' "$OUT/tests.out" > /dev/null; then ok "tests ran and none failed"; else no "no passing summary in $OUT/tests.out"; fi
for name in $NEW; do
  if grep -E "^test .*::$name \.\.\. ok$" "$OUT/tests.out" > /dev/null; then ok "ran: $name"; else no "did not run, or did not pass: $name"; fi
done
if grep -q 'SKIPPED' "$OUT/tests.out"; then no "a test said SKIPPED: this place does not let a program listen on a socket, so the chain was not run here"; else ok "no test skipped itself"; fi

if [ -n "$BIN" ]; then
  if [ ! -x "$BIN" ]; then
    no "BINARY is not a program: $BIN"
  else
    # No door answers in an empty profile: the command says so and ends with 2. It is given no call and no window opens.
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended < /dev/null > "$OUT/binary.out" 2>&1
    got=$?
    if [ "$got" = 2 ] && grep -q 'window control does not answer here' "$OUT/binary.out"; then ok "the binary's command says that nothing answers (status 2)"; else no "the binary's command ended with $got: $(head -n 1 "$OUT/binary.out")"; fi
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended extra < /dev/null > "$OUT/binary_words.out" 2>&1
    got=$?
    if [ "$got" = 2 ] && grep -q 'takes no words' "$OUT/binary_words.out"; then ok "the binary's command takes no words (status 2)"; else no "the binary's command with a word ended with $got"; fi
  fi
fi

rmdir "$T/home" "$T/tmp" "$T/empty" "$T" 2> /dev/null
echo "RESULT: $pass ok, $fail failed"
[ "$fail" = 0 ]
