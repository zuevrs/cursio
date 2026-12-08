#!/bin/bash
# memwatch.sh COMMAND [ARG...]: runs COMMAND with a heartbeat of the computer's memory beside it, and puts out the compiler that is about to
# take the computer down. The `Tests` step of ci.yml runs its command through it, for example
#
#   bash release/runner/memwatch.sh bash release/runner/retest_alone.sh cargo test --locked --release --no-fail-fast
#
# Why. The compile of the crate's test target holds ONE rustc at 7.0 to 7.3 GB (3.4 GB when the macros are expanded, then up to 7.1 GB in ninety
# seconds, then a plateau of three or four minutes). The runner that GitHub gives a private repository has 7 GB and a 3 GB swap, and when both are
# gone the runner is shut down: the job ends with "the hosted runner lost communication with the server" and with NO log, because the log of a step
# is kept only when the step ends. Nothing says what was in memory, and the run looks like a test that failed. About half of the runs on that
# runner ended so (measured on 2026-12-01 with a heartbeat in scratch jobs). A runner of a public repository has 16 GB and the fault goes away there.
#
# What it does.
#   * Every BEAT seconds (2) it reads the memory file (/proc/meminfo) and writes one line: the time, MemAvailable, SwapFree and the size of the
#     biggest rustc under COMMAND. Every line goes into a file of its own, and one in every SAY_EVERY seconds (30) is shown in the log of the step.
#   * When MemAvailable is under 250 MB and SwapFree is under 600 MB at two beats in a row, it says so, shows the last lines of the file and kills
#     the biggest rustc under COMMAND. The compile then fails in a few seconds with its own message, the step ends red and its log is kept: a job
#     that failed with a log, and not a runner that vanished.
#   * When COMMAND ends it shows one line with the lowest numbers it saw, and ends with the code of COMMAND.
#
# It touches only what runs under it: the process it kills is COMMAND itself or a descendant of it, found by its parent and never by a name over
# the whole computer, so a compile that belongs to something else is safe. Where there is no memory file (a Mac) it says so and runs COMMAND as it
# is. It never reads or shows a command line, and never touches the network or the repository.
#
#   MEMWATCH_BEAT           2              seconds between two beats (a fraction is allowed)
#   MEMWATCH_SAY_EVERY      30             seconds between two lines shown in the log
#   MEMWATCH_AVAILABLE_MB   250            the memory that is left when the watch acts
#   MEMWATCH_SWAP_MB        600            the swap that is left when the watch acts
#   MEMWATCH_MEMINFO        /proc/meminfo  the memory file (a test gives its own)
#   MEMWATCH_COMPILER       rustc          the name of the process that is put out (a test gives another)
#   MEMWATCH_KEEP           (not set)      keep the folder with the file of beats (it is made under $RUNNER_TEMP, else $TMPDIR)
#
# bash 3.2 (the one macOS ships) is enough, and so is GitHub's Linux image: awk, ps, pgrep, sleep and tail are all it starts.

set -u

[ "$#" -ge 1 ] || {
  echo "memwatch: usage: memwatch.sh COMMAND [ARG...]   (for example: cargo test --locked --release --no-fail-fast)" >&2
  exit 2
}

INFO=${MEMWATCH_MEMINFO:-/proc/meminfo}
BEAT=${MEMWATCH_BEAT:-2}
SAY_EVERY=${MEMWATCH_SAY_EVERY:-30}
AVAILABLE_MB=${MEMWATCH_AVAILABLE_MB:-250}
SWAP_MB=${MEMWATCH_SWAP_MB:-600}
COMPILER=${MEMWATCH_COMPILER:-rustc}

for number in "$AVAILABLE_MB" "$SWAP_MB" "$SAY_EVERY"; do
  case "$number" in '' | *[!0-9]* | ?????*) echo "memwatch: a limit or a time must be a whole number of at most four digits, not '$number'" >&2; exit 2 ;; esac
done
case "$BEAT" in
  '' | . | *[!0-9.]* | *.*.*) beat_ok=no ;;
  *[1-9]*) beat_ok=yes ;;
  *) beat_ok=no ;;
esac
[ "$beat_ok" = yes ] || {
  echo "memwatch: MEMWATCH_BEAT must be a number of seconds above nothing, not '$BEAT'" >&2
  exit 2
}

# Where there is no memory file, or it says no MemAvailable and no SwapFree, there is nothing to watch.
if ! { [ -r "$INFO" ] && grep -q '^MemAvailable:' "$INFO" && grep -q '^SwapFree:' "$INFO"; }; then
  echo "memwatch: there is no memory file here ($INFO), so nothing is watched and the command runs as it is"
  exec "$@"
fi

WORK=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/memwatch.XXXXXX") || exit 2
LOG="$WORK/beats"
STOPPED="$WORK/stopped"
watcher=
cleanup() {
  [ -z "$watcher" ] || kill "$watcher" 2>/dev/null
  [ -n "${MEMWATCH_KEEP:-}" ] || rm -rf "$WORK"
}
trap cleanup EXIT

# numbers: MemAvailable and SwapFree of the memory file, in kB, on one line.
numbers() { awk '/^MemAvailable:/ { a = $2 } /^SwapFree:/ { s = $2 } END { print a + 0, s + 0 }' "$INFO"; }

# rss_of PID: the memory that the process holds, in kB (0 where it cannot be read: the process has just ended).
rss_of() {
  local size=
  if [ -r "/proc/$1/status" ]; then
    size=$(awk '/^VmRSS:/ { print $2 }' "/proc/$1/status" 2>/dev/null)
  else
    size=$(ps -o rss= -p "$1" 2>/dev/null | tr -d ' ')
  fi
  case "$size" in '' | *[!0-9]*) size=0 ;; esac
  echo "$size"
}

# descendants PID: the processes under PID, one a line.
descendants() {
  local child
  for child in $(pgrep -P "$1" 2>/dev/null); do
    echo "$child"
    descendants "$child"
  done
}

# biggest_compiler ROOT: "PID KB" of the largest process named COMPILER among ROOT and what runs under it, or "0 0" where there is none. The
# names are asked of pgrep, which lists numbers only: what is under ROOT is picked from them, so that nothing outside ROOT is ever a candidate.
biggest_compiler() {
  local named pid size best=-1 best_pid=0
  named=" $(pgrep -x "$COMPILER" 2>/dev/null | tr '\n' ' ') "
  for pid in "$1" $(descendants "$1"); do
    case "$named" in *" $pid "*) ;; *) continue ;; esac
    size=$(rss_of "$pid")
    if [ "$size" -gt "$best" ]; then
      best=$size
      best_pid=$pid
    fi
  done
  [ "$best" -ge 0 ] || best=0
  echo "$best_pid $best"
}

# watching ROOT: the heartbeat and the watchdog, until it is killed.
watching() {
  local root=$1 low=0 beats=0 every found avail swap pid size line
  every=$(awk -v say="$SAY_EVERY" -v beat="$BEAT" 'BEGIN { n = int(say / beat); print (n < 1 ? 1 : n) }')
  while :; do
    if found=$(numbers); then
      read -r avail swap <<<"$found"
      read -r pid size <<<"$(biggest_compiler "$root")"
      line="$(date +%H:%M:%S) available=$((avail / 1024))MB swap_free=$((swap / 1024))MB $COMPILER=$((size / 1024))MB"
      echo "$line" >>"$LOG"
      [ $((beats % every)) -ne 0 ] || echo "memwatch: $line"
      beats=$((beats + 1))
      if [ "$avail" -lt $((AVAILABLE_MB * 1024)) ] && [ "$swap" -lt $((SWAP_MB * 1024)) ]; then
        low=$((low + 1))
      else
        low=0
      fi
      if [ "$low" -ge 2 ]; then
        echo "memwatch: the memory is nearly gone ($((avail / 1024)) MB available, $((swap / 1024)) MB of swap free), at two beats in a row. The last beats:"
        tail -n 20 "$LOG"
        if [ "$pid" -gt 0 ] && kill -KILL "$pid" 2>/dev/null; then
          echo "$pid" >>"$STOPPED"
          echo "memwatch: stopping the biggest $COMPILER ($((size / 1024)) MB), so that the step ends with its log and the runner is not shut down"
        else
          echo "memwatch: there is no $COMPILER under the command to stop"
        fi
        low=0
      fi
    fi
    sleep "$BEAT"
  done
}

# summary: one line with the lowest numbers of the beats.
summary() {
  if [ ! -s "$LOG" ]; then
    echo "memwatch: the command ended before the first beat"
    return
  fi
  awk -v compiler="$COMPILER" '
    {
      for (i = 2; i <= NF; i++) {
        split($i, kv, "=")
        value = kv[2] + 0
        if (kv[1] == "available" && (beats == 0 || value < low)) { low = value; low_at = $1 }
        if (kv[1] == "swap_free" && (beats == 0 || value < swap)) { swap = value; swap_at = $1 }
        if (kv[1] == compiler && value > big) { big = value }
      }
      beats++
    }
    END { printf "memwatch: %d beats; lowest available %d MB at %s, lowest swap free %d MB at %s, biggest %s %d MB\n", beats, low, low_at, swap, swap_at, compiler, big }
  ' "$LOG"
}

"$@" &
command_pid=$!
watching "$command_pid" &
watcher=$!
wait "$command_pid"
code=$?
kill "$watcher" 2>/dev/null
wait "$watcher" 2>/dev/null
watcher=
summary
if [ -s "$STOPPED" ]; then
  echo "memwatch: the compile was cut short on purpose (see the lines above): the runner had no memory left for it"
fi
exit "$code"
