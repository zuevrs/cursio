#!/bin/bash
# test_memwatch.sh: proves release/runner/memwatch.sh with a memory file that the test writes itself and a process called `sleep` that stands in for
# the compiler (MEMWATCH_COMPILER). Nothing here starts a real compiler, reads the real memory of the computer, or touches the repository, the network
# or a runner. Each case is a few small processes that last a second or two.
#
#   bash release/runner/test_memwatch.sh
#
# bash 3.2 is enough. It ends with one line, `test_memwatch: N checks, F failed`, and exits 1 when F is not 0.

here=$(cd "$(dirname "$0")" && pwd)
script="$here/memwatch.sh"
T=$(mktemp -d "${TMPDIR:-/tmp}/memwatch_test.XXXXXX") || exit 2
outsider=
cleanup() {
  [ -z "$outsider" ] || kill "$outsider" 2>/dev/null
  rm -rf "$T"
}
trap cleanup EXIT

checks=0
failed=0
ok() { checks=$((checks + 1)); echo "ok   $1"; }
bad() { checks=$((checks + 1)); failed=$((failed + 1)); echo "FAIL $1"; }
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: got '$2', wanted '$3'"; fi; }
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1: '$3' is not in: $2" ;; esac; }
hasnt() { case "$2" in *"$3"*) bad "$1: '$3' is in: $2" ;; *) ok "$1" ;; esac; }

MEM="$T/meminfo"
mkdir -p "$T/runner_temp"

# meminfo AVAILABLE_KB SWAP_FREE_KB: the memory file as the computer would say it.
meminfo() {
  printf 'MemTotal:        7000000 kB\nMemFree:           90000 kB\nMemAvailable:  %s kB\nSwapTotal:       3000000 kB\nSwapFree:      %s kB\n' "$1" "$2" >"$MEM"
}

# watch_run COMMAND...: the script with quick beats, its output and its errors together.
watch_run() {
  MEMWATCH_MEMINFO="$MEM" MEMWATCH_BEAT=0.2 MEMWATCH_SAY_EVERY=1 MEMWATCH_COMPILER=sleep RUNNER_TEMP="$T/runner_temp" bash "$script" "$@" 2>&1
}

# ---- a computer with room ----------------------------------------------------------------------------------------------------------

meminfo 6000000 3000000
out=$(watch_run sh -c 'sleep 1; echo command-ran')
rc=$?
is "with room, the command's own good end is the script's" "$rc" 0
has "the command's output is shown" "$out" "command-ran"
has "a beat is shown in the log: the memory that is left, in MB" "$out" "available=5859MB"
has "and the swap that is left" "$out" "swap_free=2929MB"
has "the end says the lowest numbers of the run" "$out" "lowest available 5859 MB"
hasnt "nothing is stopped" "$out" "stopping"

out=$(watch_run sh -c 'sleep 0.5; exit 7')
rc=$?
is "the code of the command is the script's" "$rc" 7

# ---- only one of the two is low: the computer is not near its end -----------------------------------------------------------------------

meminfo 100000 3000000
out=$(watch_run sh -c 'sleep 1.2; echo command-ran')
rc=$?
is "memory low with swap to spare: the command ends well" "$rc" 0
has "and runs to its end" "$out" "command-ran"
hasnt "nothing is stopped for the memory alone" "$out" "stopping"

meminfo 6000000 100000
out=$(watch_run sh -c 'sleep 1.2; echo command-ran')
rc=$?
is "swap low with memory to spare: the command ends well" "$rc" 0
has "and runs to its end too" "$out" "command-ran"
hasnt "nothing is stopped for the swap alone" "$out" "stopping"

# ---- both low: the compiler under the command is put out, and the log is kept ------------------------------------------------------------

meminfo 100000 100000
sleep 40 &
outsider=$!
started=$(date +%s)
out=$(watch_run sh -c 'sleep 30; exit 3')
rc=$?
took=$(($(date +%s) - started))
is "the command goes on to its own end once its compiler is gone: its code is the script's" "$rc" 3
has "the watch says that the memory is nearly gone" "$out" "the memory is nearly gone (97 MB available, 97 MB of swap free)"
has "shows the beats that came before" "$out" "The last beats:"
has "says which process it stops" "$out" "stopping the biggest sleep"
has "and that the cut was on purpose" "$out" "cut short on purpose"
if [ "$took" -lt 15 ]; then ok "the compiler was stopped in seconds, not left to its thirty ($took s)"; else bad "the compiler was stopped only after $took s"; fi
if kill -0 "$outsider" 2>/dev/null; then ok "a process of the same name that is not under the command is left alone"; else bad "a process that is not under the command was killed"; fi
kill "$outsider" 2>/dev/null
wait "$outsider" 2>/dev/null
outsider=

# The command is the compiler itself.
started=$(date +%s)
out=$(watch_run sleep 30)
rc=$?
took=$(($(date +%s) - started))
if [ "$rc" -ne 0 ]; then ok "a command that is the compiler is stopped, and its end is not good (code $rc)"; else bad "a command that was stopped ended with 0"; fi
if [ "$took" -lt 15 ]; then ok "it was stopped in seconds ($took s)"; else bad "it was stopped only after $took s"; fi

# ---- where there is nothing to watch ---------------------------------------------------------------------------------------------

out=$(MEMWATCH_MEMINFO="$T/none" bash "$script" sh -c 'echo command-ran; exit 5' 2>&1)
rc=$?
is "with no memory file the command runs as it is, and its code is the script's" "$rc" 5
has "and the script says that it watches nothing" "$out" "nothing is watched"
has "the command's output is there" "$out" "command-ran"

printf 'MemTotal: 1 kB\n' >"$T/thin"
out=$(MEMWATCH_MEMINFO="$T/thin" bash "$script" sh -c 'echo command-ran' 2>&1)
rc=$?
is "a memory file with no MemAvailable is no file to watch by" "$rc" 0
has "it says so" "$out" "nothing is watched"

# ---- what it refuses ---------------------------------------------------------------------------------------------------------------

out=$(bash "$script" 2>&1)
rc=$?
is "with no command it ends with 2" "$rc" 2
has "and says how it is used" "$out" "usage: memwatch.sh COMMAND"
for pair in "MEMWATCH_SWAP_MB=lots" "MEMWATCH_AVAILABLE_MB=-1" "MEMWATCH_SAY_EVERY=1.5" "MEMWATCH_BEAT=0" "MEMWATCH_BEAT=fast" "MEMWATCH_BEAT=1.2.3"; do
  out=$(env "$pair" MEMWATCH_MEMINFO="$MEM" bash "$script" sh -c 'echo command-ran' 2>&1)
  rc=$?
  is "$pair is refused with 2" "$rc" 2
  hasnt "$pair: the command does not run" "$out" "command-ran"
done

# ---- what it leaves behind ----------------------------------------------------------------------------------------------------------

left=$(find "$T/runner_temp" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' ')
is "no folder of beats is left behind" "$left" 0
meminfo 6000000 3000000
out=$(MEMWATCH_KEEP=1 watch_run sh -c 'sleep 0.6')
rc=$?
is "with MEMWATCH_KEEP the run still ends well" "$rc" 0
kept=$(find "$T/runner_temp" -name beats -type f | head -n 1)
if [ -n "$kept" ] && grep -q 'available=5859MB' "$kept"; then ok "and the file of beats is kept, one line for each beat"; else bad "the file of beats was not kept: '$kept'"; fi

echo "test_memwatch: $checks checks, $failed failed"
[ "$failed" -eq 0 ]
