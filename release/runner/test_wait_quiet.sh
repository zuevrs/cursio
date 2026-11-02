#!/bin/bash
# test_wait_quiet.sh: proves release/runner/wait_quiet.sh, with a scratch marker, a scratch lock and, where time matters, a stand-in clock
# (PAR_QUIET_NOW, as in quiet.py: nothing sleeps, the clock moves by the poll time, so 90 minutes of waiting take a second). A few cases
# use the real clock on purpose: that it really sleeps, that the lock is taken by ONE of several jobs that start together, and that the
# end of a job's process frees the lock within one poll. Nothing here touches /private/tmp or a real runner.
#
#   bash release/runner/test_wait_quiet.sh
#
# bash 3.2 is enough. It ends with one line, `test_wait_quiet: N checks, F failed`, and exits 1 when F is not 0.

here=$(cd "$(dirname "$0")" && pwd)
guard="$here/wait_quiet.sh"
T=$(mktemp -d "${TMPDIR:-/tmp}/wait_quiet_test.XXXXXX") || exit 2
BG=""
cleanup() {
  for p in $BG $(cat "$T/pids" 2>/dev/null); do kill "$p" 2>/dev/null; done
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
count_of() { printf '%s\n' "$1" | grep -c -- "$2"; }

T0=1790000000          # the stand-in clock's start
NOW=$T0
HOLDER=$$              # the pid that stands for "this job": the test itself, which lives all the while
MARK="$T/marker.json"
LOCK="$T/lock"

# The ps of every run of the guard here is a stand-in (the real one is not used: it is not allowed everywhere, it may be a wrapper that
# prints its complaint on its standard output, and its answer is not ours to set). This one has a table of processes: pid 4001 is a sleep,
# whose parent 4002 is a Runner.Worker, whose parent 4003 is launchd; any other pid is not there. $T/noisy/ps is the other kind: a ps that
# is not allowed and says so on its standard output, as a wrapper does.
mkdir -p "$T/bin" "$T/noisy"
cat >"$T/bin/ps" <<'EOF'
#!/bin/sh
# ps -o ppid= -p N | ps -o comm= -p N | ps -p N -o pid=
want=""; field=""
while [ $# -gt 0 ]; do
  case "$1" in -p) want=$2; shift ;; -o) field=$2; shift ;; esac
  shift
done
case "$field" in
  ppid=) case "$want" in 4001) echo 4002 ;; 4002) echo ${STAND_IN_ABOVE:-4003} ;; 4003) echo 1 ;; *) echo 4001 ;; esac ;;
  comm=) case "$want" in 4001) echo /bin/sleep ;; 4002) echo ${STAND_IN_NAME:-/Users/someone/actions-runner/bin/Runner.Worker} ;; 4003) echo /sbin/launchd ;; esac ;;
  pid=) case "$want" in 4001|4002|4003) echo "$want" ;; esac ;;
esac
EOF
cat >"$T/noisy/ps" <<'EOF'
#!/bin/sh
echo "ps: /bin/ps: Operation not permitted"
exit 126
EOF
chmod +x "$T/bin/ps" "$T/noisy/ps"

# The sysctl of every run is a stand-in too: the real one would give the swap of whatever machine runs this test, and the cases below could
# not tell a calm mini from a busy one. It says what the real one says for `-n vm.swapusage kern.memorystatus_level`: the swap's line, then the
# percent of the memory that is free. STAND_IN_SWAP is the swap's line (calm when not set; `none`: the call fails and prints nothing),
# STAND_IN_FREE the free percent (80 when not set; set to nothing, the second line is left out). With STAND_IN_SWAP_FOR=N only the first N
# calls of a run say STAND_IN_SWAP and the later ones are calm (the swap goes away while a job waits). Each call adds a line to
# STAND_IN_SYSCTL_LOG, which is how a case counts what the swap costs. The noisy folder has the same one: only its ps is the odd one.
cat >"$T/bin/sysctl" <<'EOF'
#!/bin/sh
log=${STAND_IN_SYSCTL_LOG:-/dev/null}
echo call >>"$log"
calm="total = 4096.00M  used = 100.00M  free = 3996.00M  (encrypted)"
line=${STAND_IN_SWAP:-$calm}
if [ -n "${STAND_IN_SWAP_FOR:-}" ]; then
  n=$(wc -l <"$log")
  [ "$n" -le "$STAND_IN_SWAP_FOR" ] || line=$calm
fi
[ "$line" != none ] || exit 1
echo "$line"
[ -z "${STAND_IN_FREE-80}" ] || echo "${STAND_IN_FREE-80}"
EOF
cp "$T/bin/sysctl" "$T/noisy/sysctl"
chmod +x "$T/bin/sysctl" "$T/noisy/sysctl"

# The df of every run is a stand-in as well (fix167, b610): the real one would give the free space of whatever machine runs this test, and a
# test that depends on the disk of its host fails on the day that disk is nearly full. It prints what macOS prints for `df -k PATH`: a
# header, then one data line whose fourth word is the free space in kilobytes. STAND_IN_DISK_KB is that word (64 GB when not set);
# STAND_IN_DF is the whole answer instead (`none`: the call fails and prints nothing; any other text is printed as it is, \n for a line
# break). With STAND_IN_DISK_FOR=N only the first N calls of a run say STAND_IN_DISK_KB and the later ones say 64 GB (the disk is mended
# while a job waits). Each call adds a line to STAND_IN_DF_LOG, which is how a case counts what the disk costs, and the words it was
# called with go to STAND_IN_DF_ARGS. The noisy folder has the same one.
cat >"$T/bin/df" <<'EOF'
#!/bin/sh
log=${STAND_IN_DF_LOG:-/dev/null}
echo call >>"$log"
[ -z "${STAND_IN_DF_ARGS:-}" ] || echo "$*" >"$STAND_IN_DF_ARGS"
plenty=67108864
kb=${STAND_IN_DISK_KB:-$plenty}
if [ -n "${STAND_IN_DISK_FOR:-}" ]; then
  n=$(wc -l <"$log")
  [ "$n" -le "$STAND_IN_DISK_FOR" ] || kb=$plenty
fi
case "${STAND_IN_DF-}" in
  none) exit 1 ;;
  ?*) printf '%b\n' "$STAND_IN_DF"; exit 0 ;;
esac
echo "Filesystem   1024-blocks      Used Available Capacity iused     ifree %iused  Mounted on"
echo "/dev/disk3s5   482797652 442460764 $kb    98% 5849962 106083400    5%   /System/Volumes/Data"
EOF
cp "$T/bin/df" "$T/noisy/df"
chmod +x "$T/bin/df" "$T/noisy/df"

# g WORD [VAR=value ...]: the guard with the stand-in clock, on the scratch marker and lock. OUT, ERR and RC say what came out.
g() {
  local word=$1
  shift
  OUT=$(env PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" PAR_QUIET_NOW="$NOW" WAIT_QUIET_HOLDER="$HOLDER" STAND_IN_SYSCTL_LOG="$T/sysctl.calls" STAND_IN_DF_LOG="$T/df.calls" STAND_IN_DF_ARGS="$T/df.args" "$@" bash "$guard" "$word" 2>"$T/err")
  RC=$?
  ERR=$(cat "$T/err")
}

# greal WORD [VAR=value ...]: the same with the REAL clock.
greal() {
  local word=$1
  shift
  OUT=$(env -u PAR_QUIET_NOW PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" WAIT_QUIET_HOLDER="$HOLDER" STAND_IN_SYSCTL_LOG="$T/sysctl.calls" STAND_IN_DF_LOG="$T/df.calls" STAND_IN_DF_ARGS="$T/df.args" "$@" bash "$guard" "$word" 2>"$T/err")
  RC=$?
  ERR=$(cat "$T/err")
}

marker() { printf '{"tag": "%s", "since": %s, "until": %s, "by": "test:1"}\n' "$1" "$2" "$3" >"$MARK"; }
no_marker() { rm -f "$MARK"; }
no_lock() { rm -rf "$LOCK" "$LOCK".stale.*; }
# lock_of RUN JOB HOLDER SINCE: a lock that a job of that name made
lock_of() {
  mkdir -p "$LOCK"
  printf 'run=%s\nattempt=1\njob=%s\nholder=%s\nsince=%s\n' "$1" "$2" "$3" "$4" >"$LOCK/owner"
}
owner() { sed -n "s/^$1=//p" "$LOCK/owner" 2>/dev/null; }
# A process that lives for ten minutes unless the test ends first; its pid is written down for the cleanup. Its output goes nowhere,
# or the $(...) that asks for the pid would wait for it.
alive_pid() {
  sleep 600 >/dev/null 2>&1 &
  echo $! >>"$T/pids"
  echo $!
}
dead_pid() { sh -c 'echo $$'; }
# fresh: forget the calls of sysctl and of df so far. calls and dcalls: how many the last runs made of each (each call of a stand-in adds one line).
fresh() { rm -f "$T/sysctl.calls" "$T/df.calls" "$T/df.args"; }
calls() { if [ -f "$T/sysctl.calls" ]; then grep -c call "$T/sysctl.calls"; else echo 0; fi; }
dcalls() { if [ -f "$T/df.calls" ]; then grep -c call "$T/df.calls"; else echo 0; fi; }

echo "== nothing stands"
no_marker
no_lock
g wait
is "no marker, no lock: goes on at once" "$RC" 0
has "it says the mini is quiet and free" "$OUT" "the mini is quiet and free: going on"
is "the lock is taken" "$([ -d "$LOCK" ] && echo yes)" yes
is "the lock carries the job's holder" "$(owner holder)" "$HOLDER"
is "the lock carries the time" "$(owner since)" "$T0"
g release
is "release ends well" "$RC" 0
has "release says it let the lock go" "$OUT" "let the CI lock go"
is "the lock is gone" "$([ -d "$LOCK" ] && echo yes || echo no)" no
g release
is "release with no lock is fine" "$RC" 0
has "and says there was none" "$OUT" "no CI lock to let go"

echo "== a quiet window stands"
marker r116 $((T0 - 60)) $((T0 + 3600))
SECONDS=0
g wait WAIT_QUIET_LIMIT=1800
is "a window with a short limit: the job fails" "$RC" 1
has "it gives up with a plain line" "$ERR" "gave up after 30 minutes"
has "the line names the round" "$ERR" "round r116's checks"
has "and says when it was planned to end" "$ERR" "planned to end"
has "and what to do" "$ERR" "start this job again later"
is "one line every 5 minutes (at 0, 5, 10, 15, 20 and 25 min)" "$(count_of "$OUT" '^wait_quiet: waiting')" 6
is "the lock was not taken while the window stood" "$([ -d "$LOCK" ] && echo yes || echo no)" no
[ "$SECONDS" -le 5 ] && ok "a stand-in clock: 30 minutes of waiting took $SECONDS s" || bad "the stand-in clock slept: $SECONDS s"
g wait
is "the default is 90 minutes" "$RC" 1
has "gave up after 90 minutes" "$ERR" "gave up after 90 minutes"
is "that is 18 lines, one for each 5 minutes" "$(count_of "$OUT" '^wait_quiet: waiting')" 18
has "each line says how far the wait has come" "$OUT" "waiting, 85 of 90 min"
g wait GITHUB_ACTIONS=true
has "on a runner the failure is also an error annotation" "$OUT" "::error::wait_quiet: gave up after 90 minutes"
g status
is "status with a window: exit 3" "$RC" 3
has "status says the window" "$OUT" "quiet window"
marker r116 $((T0 - 60)) $((T0 - 30))
g wait WAIT_QUIET_LIMIT=60
has "a window past its planned end says the checks run long" "$ERR" "that time has passed: the checks run long"
printf '{"tag": "r7", "since": %s}\n' $((T0 - 60)) >"$MARK"
g wait WAIT_QUIET_LIMIT=60
has "a marker with no end is planned as 120 minutes" "$OUT" "119 min from now"

echo "== a marker that does not count (the rules of quiet.py)"
no_lock
marker r1 $((T0 - 21600)) $((T0 + 60))
g wait WAIT_QUIET_LIMIT=0
is "exactly six hours old still counts" "$RC" 1
no_lock
marker r1 $((T0 - 21580)) $((T0 + 60))
g wait WAIT_QUIET_LIMIT=60
is "a marker that is six hours old at the end of the wait stops counting while the job waits" "$RC" 0
no_lock
marker r1 $((T0 - 21601)) $((T0 + 60))
g wait
is "older than six hours is ignored" "$RC" 0
has "and the job goes on" "$OUT" "going on"
no_lock
marker r1 $((T0 + 3600)) $((T0 + 7200))
g wait WAIT_QUIET_LIMIT=60
is "written exactly an hour ahead still counts" "$RC" 1
no_lock
marker r1 $((T0 + 3601)) $((T0 + 7200))
g wait
is "written more than an hour ahead is ignored (a clock gone wrong)" "$RC" 0
no_lock
marker r1 $((T0 + 600)) $((T0 + 7200))
g wait WAIT_QUIET_LIMIT=60
is "ten minutes of skew between the two Macs is allowed" "$RC" 1
for junk in 'not json' '{}' '{"tag": "", "since": 1}' '{"tag": "r1"}' '{"tag": "r1", "since": "soon"}' '{"since": 1790000000}' '[1, 2]' 'null' ''; do
  no_lock
  printf '%s\n' "$junk" >"$MARK"
  g wait
  is "a marker that cannot be read is no window: '$junk'" "$RC" 0
done
no_lock
printf '{\n  "tag": "r5",\n  "since": %s.5,\n  "until": %s\n}\n' $((T0 - 100)) $((T0 + 500)) >"$MARK"
g wait WAIT_QUIET_LIMIT=60
is "a marker over several lines, with a fraction, is read" "$RC" 1
no_marker

echo "== the lock"
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
g wait WAIT_QUIET_LIMIT=60 WAIT_QUIET_HOLDER=4001
is "a lock held by a job that is running: the next job waits" "$RC" 1
has "and says whose it is" "$ERR" "held by run 999, job linux"
has "and that it still runs" "$ERR" "still running"
is "the lock is left as it was" "$(owner run)" 999
g status WAIT_QUIET_HOLDER=4001
is "status with a held lock: exit 3" "$RC" 3
no_lock
lock_of 999 linux "$(dead_pid)" $((T0 - 100))
g wait WAIT_QUIET_HOLDER=4001
is "a lock whose job has ended is taken over" "$RC" 0
has "it says so" "$OUT" "took over a stale lock"
has "and why" "$OUT" "that job has ended"
is "the lock is the new job's now" "$(owner holder)" 4001
no_lock
lock_of 999 linux "$(dead_pid)" $((T0 - 100))
g wait WAIT_QUIET_HOLDER=4001 PATH="$T/noisy:$PATH"
is "a ps that only complains on its standard output does not keep a job that has ended alive" "$RC" 0
has "its lock is taken over all the same" "$OUT" "took over a stale lock"
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
g wait WAIT_QUIET_LIMIT=60 WAIT_QUIET_HOLDER=4001 PATH="$T/noisy:$PATH"
is "and a job that is running is still held by kill -0 alone" "$RC" 1
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 10801))
g wait WAIT_QUIET_HOLDER=4001
is "a lock older than three hours is taken over even if its job seems alive" "$RC" 0
has "it says how old" "$OUT" "more than 180 minutes ago"
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 10800))
g wait WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=0
is "a lock of exactly three hours is still held" "$RC" 1
no_lock
lock_of 999 linux none $((T0 - 10799))
g wait WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=0
is "a lock with no known holder is held until the three hours are up" "$RC" 1
g wait WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=60
is "and when they are up while the next job waits, it is taken over" "$RC" 0
has "after the poll in which the three hours ended" "$OUT" "going on after 0 min 20 s"
no_lock
mkdir "$LOCK"
touch -t 200001010000 "$LOCK"
g wait WAIT_QUIET_HOLDER=4001
is "a lock with no name on it and a minute old is taken over" "$RC" 0
has "it says so" "$OUT" "took over a stale lock: the CI lock has no name on it"
no_lock
mkdir "$LOCK"
NOW=$(date +%s) g wait WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=20
is "a lock with no name on it that is being made right now is held" "$RC" 1
NOW=$T0
no_lock
lock_of 999 linux "$HOLDER" $((T0 - 100))
g wait
is "the same job asking again keeps its lock" "$RC" 0
hasnt "without taking anything over" "$OUT" "took over"
no_lock
mkdir "$LOCK"
printf 'run=77\nattempt=2\njob=macos\nholder=none\nsince=%s\n' $((T0 - 100)) >"$LOCK/owner"
g wait GITHUB_RUN_ID=77 GITHUB_RUN_ATTEMPT=2 GITHUB_JOB=macos WAIT_QUIET_HOLDER=4001
is "the same run, attempt and job is the same job" "$RC" 0
g wait GITHUB_RUN_ID=77 GITHUB_RUN_ATTEMPT=3 GITHUB_JOB=macos WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=60
is "another attempt of the run is another job (and is held)" "$RC" 1

echo "== release lets go only of its own lock"
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
g release WAIT_QUIET_HOLDER=4001
is "release of another job's lock ends well" "$RC" 0
has "says that it stays" "$OUT" "is not this job's, so it stays"
is "and leaves it" "$([ -d "$LOCK" ] && echo yes || echo no)" yes
no_lock
lock_of 999 linux "$(dead_pid)" $((T0 - 100))
g release WAIT_QUIET_HOLDER=4001
is "a stale lock is removed by a release" "$([ -d "$LOCK" ] && echo yes || echo no)" no
no_lock
g wait
g release
is "a job's own lock is removed by its release" "$([ -d "$LOCK" ] && echo yes || echo no)" no

echo "== status"
no_lock
no_marker
g status
is "nothing stands: exit 0" "$RC" 0
has "it says no window" "$OUT" "no quiet window"
has "and no lock" "$OUT" "no CI lock"

echo "== the swap of the mini (fix166, b606)"
# A swap that holds a job is MORE than WAIT_QUIET_SWAP percent in use (75) AND the memory under 50% free now. 3277 of 4096 MB is 80.0%.
BUSY="total = 4096.00M  used = 3277.00M  free = 819.00M  (encrypted)"
no_marker
no_lock
fresh
g wait
is "a calm swap: the job goes on at once" "$RC" 0
is "the swap cost one call of sysctl, and nothing else was started for it" "$(calls)" 1
g release
no_lock
fresh
SECONDS=0
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 WAIT_QUIET_LIMIT=1800
is "a swap over 75% with the memory short: the job waits, and gives up" "$RC" 1
has "it says how full the swap is" "$ERR" "the mini's swap is 80.0% used (3277 of 4096 MB, over 75%)"
has "and that the memory is short now" "$ERR" "its memory is short now: 20% free (under 50%)"
has "and what to do" "$ERR" "start this job again later"
is "one line every 5 minutes (at 0, 5, 10, 15, 20 and 25 min)" "$(count_of "$OUT" '^wait_quiet: waiting')" 6
is "the lock was not taken while the swap held the job" "$([ -d "$LOCK" ] && echo yes || echo no)" no
is "one call of sysctl for each poll (every 20 s for 30 min, and the one that gave up): no other program is started in the loop" "$(calls)" 91
[ "$SECONDS" -le 5 ] && ok "a stand-in clock: 30 minutes of waiting took $SECONDS s" || bad "the stand-in clock slept: $SECONDS s"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 GITHUB_ACTIONS=true WAIT_QUIET_LIMIT=60
has "on a runner the failure is also an error annotation" "$OUT" "::error::wait_quiet: gave up after 1 minutes: the mini's swap is 80.0% used"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=65 WAIT_QUIET_LIMIT=60
is "the same swap with 65% of the memory free is only history: the job goes on" "$RC" 0
g release
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=50 WAIT_QUIET_LIMIT=60
is "exactly 50% of the memory free is not short" "$RC" 0
g release
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=49 WAIT_QUIET_LIMIT=60
is "49% is short" "$RC" 1
g wait STAND_IN_SWAP="total = 4096.00M  used = 3072.00M  free = 1024.00M  (encrypted)" STAND_IN_FREE=10 WAIT_QUIET_LIMIT=60
is "exactly 75% of the swap in use is not over the limit" "$RC" 0
g release
g wait STAND_IN_SWAP="total = 4096.00M  used = 3073.00M  free = 1023.00M  (encrypted)" STAND_IN_FREE=10 WAIT_QUIET_LIMIT=60
is "a megabyte more is over it" "$RC" 1
has "and says 75.0% used, over 75%" "$ERR" "swap is 75.0% used (3073 of 4096 MB, over 75%)"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 WAIT_QUIET_SWAP=90 WAIT_QUIET_LIMIT=60
is "a limit of 90 lets an 80% swap go" "$RC" 0
g release
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 WAIT_QUIET_SWAP=79 WAIT_QUIET_LIMIT=60
is "a limit of 79 holds it" "$RC" 1
has "and names the limit" "$ERR" "over 79%"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=65 WAIT_QUIET_FREE=100 WAIT_QUIET_LIMIT=60
is "WAIT_QUIET_FREE=100 makes the swap alone decide: the 65% of memory free does not let a busy swap go" "$RC" 1
has "and the line says what it went by" "$ERR" "65% free (under 100%)"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=0 WAIT_QUIET_FREE=0 WAIT_QUIET_LIMIT=60
is "WAIT_QUIET_FREE=0: no memory is ever short, so even 0% free lets the job go" "$RC" 0
g release
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=69 WAIT_QUIET_FREE=70 WAIT_QUIET_LIMIT=60
is "WAIT_QUIET_FREE=70: 69% free is short" "$RC" 1
has "and names the limit" "$ERR" "69% free (under 70%)"
g wait WAIT_QUIET_FREE=lots
is "a free limit that is no number is refused" "$RC" 2
has "in plain words" "$ERR" "WAIT_QUIET_FREE must be a whole percent from 0 to 100"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 WAIT_QUIET_SWAP=080 WAIT_QUIET_LIMIT=60
is "a limit written 080 is 80 (not an octal number): 80.0% of 4096 MB is just over it" "$RC" 1
has "and the job says so in words" "$ERR" "over 80%"
fresh
g wait STAND_IN_SWAP="total = 4096.00M  used = 4096.00M  free = 0.00M  (encrypted)" STAND_IN_FREE=1 WAIT_QUIET_SWAP=0
is "a limit of 0 turns the wait off: even a full swap with no memory free lets the job go" "$RC" 0
is "and sysctl is not called at all" "$(calls)" 0
g release
no_lock
fresh
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 STAND_IN_SWAP_FOR=6
is "a swap that goes away while the job waits lets it go on" "$RC" 0
has "after the 6 polls that found it busy (2 min of a stand-in clock)" "$OUT" "going on after 2 min 0 s"
is "6 calls that held it and the one that let it go" "$(calls)" 7
is "the lock is the job's only now" "$(owner holder)" "$HOLDER"
g release
no_lock
g wait STAND_IN_SWAP="total = 4.00G  used = 3.50G  free = 0.50G  (encrypted)" STAND_IN_FREE=20 WAIT_QUIET_LIMIT=60
is "sizes in gigabytes are read too" "$RC" 1
has "3.50G of 4.00G is 87.5%" "$ERR" "swap is 87.5% used (3584 of 4096 MB, over 75%)"
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE= WAIT_QUIET_LIMIT=60
is "when sysctl does not say how much memory is free, the swap alone decides" "$RC" 1
hasnt "and the line says nothing of the memory" "$ERR" "memory is short"
g wait STAND_IN_SWAP="total = 0.00M  used = 0.00M  free = 0.00M" STAND_IN_FREE=0 WAIT_QUIET_LIMIT=60
is "a machine with no swap at all holds nothing" "$RC" 0
hasnt "and says nothing of a swap it cannot read" "$OUT" "cannot be read"
g release
for junk in 'swap is fine' 'total = lots  used = more' 'total = 4096.00M  used = 1.5X' 'total = 4096.00M'; do
  no_lock
  g wait STAND_IN_SWAP="$junk" STAND_IN_FREE=1
  is "a swap line that cannot be read holds nothing: '$junk'" "$RC" 0
  has "and the log says so" "$OUT" "the swap of this machine cannot be read"
  g release
done
no_lock
g wait STAND_IN_SWAP=none
is "a sysctl that fails holds nothing" "$RC" 0
has "and the log says so" "$OUT" "nothing is held back for it"
g release
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
fresh
g wait STAND_IN_SWAP=none WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=60
is "a job that waits for the lock reads the swap at every poll" "$(calls)" 4
is "and says that it cannot be read once, not at every poll" "$(count_of "$OUT" 'cannot be read')" 1
no_lock
marker r116 $((T0 - 60)) $((T0 + 3600))
fresh
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 WAIT_QUIET_LIMIT=60
is "a quiet window comes first: it is what the job says it waits for" "$RC" 1
has "the line is the window's" "$ERR" "round r116's checks"
hasnt "and not the swap's" "$ERR" "swap is"
is "and while a window stands sysctl is not called" "$(calls)" 0
no_marker
no_lock
g status STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20
is "status with a swap that holds: exit 3" "$RC" 3
has "it says why and that a job would wait" "$OUT" "the mini's swap is 80.0% used (3277 of 4096 MB, over 75%) and its memory is short now: 20% free (under 50%): a job would wait"
is "status does not take the lock" "$([ -d "$LOCK" ] && echo yes || echo no)" no
g status STAND_IN_SWAP="$BUSY" STAND_IN_FREE=65
is "status with a full swap and free memory: exit 0" "$RC" 0
has "it says the swap holds no job, with the numbers" "$OUT" "the swap holds no job: 80.0% used (3277 of 4096 MB), 65% of the memory free"
g status WAIT_QUIET_SWAP=0
is "status with the wait turned off: exit 0" "$RC" 0
has "it says the swap is not looked at" "$OUT" "the swap is not looked at (WAIT_QUIET_SWAP=0)"
g wait WAIT_QUIET_SWAP=abc
is "a limit that is no number is refused" "$RC" 2
has "in plain words" "$ERR" "WAIT_QUIET_SWAP must be a whole percent from 0 to 100"
g wait WAIT_QUIET_SWAP=101
is "a limit over 100 is refused" "$RC" 2
g wait WAIT_QUIET_SWAP=
is "an empty limit is the default, 75" "$RC" 0
g release
g help
has "help names the setting" "$OUT" "WAIT_QUIET_SWAP"
has "and the rule" "$OUT" "While the mini is swapping, the job waits"

echo "== the disk of the mini (fix167, b610)"
# A disk that holds a job is one with LESS than WAIT_QUIET_DISK_GB (15) gigabytes free on the Data volume; exactly that much is enough.
# STAND_IN_DISK_KB is what df says is Available, in kilobytes (1048576 of them are a gigabyte); the stand-in says 64 GB when it is not set.
GB=1048576
LOW=$((12 * GB + 450000)) # 12.4 GB: 12 GB and 450000 KB (0.43 GB), the tenth rounded down
no_marker
no_lock
fresh
g wait
is "plenty of room: the job goes on at once" "$RC" 0
is "the disk cost one call of df, and nothing else was started for it" "$(dcalls)" 1
is "df is asked about the Data volume, in kilobytes" "$(cat "$T/df.args")" "-k /System/Volumes/Data"
g release
no_lock
fresh
SECONDS=0
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_LIMIT=1800
is "12.4 GB free: the job waits, and gives up" "$RC" 1
has "the first line comes at once and says the number" "$OUT" "waiting, 0 of 30 min: the mini's disk has only 12.4 GB free on /System/Volumes/Data (a job waits under 15 GB)"
has "the last line says it too" "$ERR" "gave up after 30 minutes: the mini's disk has only 12.4 GB free"
has "and what to do" "$ERR" "start this job again later"
is "one line every 5 minutes (at 0, 5, 10, 15, 20 and 25 min)" "$(count_of "$OUT" '^wait_quiet: waiting')" 6
is "the lock was not taken while the disk held the job" "$([ -d "$LOCK" ] && echo yes || echo no)" no
is "one call of df for each poll (every 20 s for 30 min, and the one that gave up): no other program is started in the loop" "$(dcalls)" 91
is "and the swap was read at each of them, as before" "$(calls)" 91
[ "$SECONDS" -le 5 ] && ok "a stand-in clock: 30 minutes of waiting took $SECONDS s" || bad "the stand-in clock slept: $SECONDS s"
g wait STAND_IN_DISK_KB="$LOW" GITHUB_ACTIONS=true WAIT_QUIET_LIMIT=60
has "on a runner the failure is also an error annotation" "$OUT" "::error::wait_quiet: gave up after 1 minutes: the mini's disk has only 12.4 GB free"
g wait STAND_IN_DISK_KB=$((15 * GB)) WAIT_QUIET_LIMIT=60
is "exactly 15 GB free is enough" "$RC" 0
g release
g wait STAND_IN_DISK_KB=$((15 * GB - 1)) WAIT_QUIET_LIMIT=60
is "a kilobyte less is under" "$RC" 1
has "and the number is rounded down, never up to the limit" "$ERR" "has only 14.9 GB free"
g wait STAND_IN_DISK_KB=$((16 * GB))
is "16 GB free passes" "$RC" 0
g release
g wait STAND_IN_DISK_KB=0 WAIT_QUIET_LIMIT=60
is "no space at all holds the job" "$RC" 1
has "and says 0.0 GB" "$ERR" "has only 0.0 GB free"
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_DISK_GB=12
is "a limit of 12 lets 12.4 GB go" "$RC" 0
g release
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_DISK_GB=13 WAIT_QUIET_LIMIT=60
is "a limit of 13 holds it" "$RC" 1
has "and names the limit" "$ERR" "a job waits under 13 GB"
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_DISK_GB=015 WAIT_QUIET_LIMIT=60
is "a limit written 015 is 15 (not an octal number)" "$RC" 1
has "and the line says so in words" "$ERR" "a job waits under 15 GB"
fresh
g wait STAND_IN_DISK_KB=1 WAIT_QUIET_DISK_GB=0
is "a limit of 0 turns the wait off: even a disk with 1 KB free lets the job go" "$RC" 0
is "and df is not called at all" "$(dcalls)" 0
g release
g wait STAND_IN_DISK_KB=1 WAIT_QUIET_DISK_GB=
is "an empty limit is the default, 15: 1 KB free holds the job" "$RC" 1
no_lock
g wait WAIT_QUIET_DISK_PATH=/Volumes/Build
is "a volume of its own is asked about as it is named" "$(cat "$T/df.args")" "-k /Volumes/Build"
g release
for bad_limit in lots -1 1.5 12345 ' '; do
  g wait WAIT_QUIET_DISK_GB="$bad_limit"
  is "a limit that is not a whole number of gigabytes is refused: '$bad_limit'" "$RC" 2
  has "in plain words" "$ERR" "WAIT_QUIET_DISK_GB must be a whole number of gigabytes"
done
no_lock
fresh
g wait STAND_IN_DISK_KB="$LOW" STAND_IN_DISK_FOR=6
is "a disk that is mended while the job waits lets it go on" "$RC" 0
has "after the 6 polls that found it short (2 min of a stand-in clock)" "$OUT" "going on after 2 min 0 s"
is "6 calls that held it and the one that let it go" "$(dcalls)" 7
is "the lock is the job's only now" "$(owner holder)" "$HOLDER"
g release
no_lock
g wait STAND_IN_DF='Filesystem 1024-blocks Used Available Capacity Mounted on\n//a-very-long-name-for-a-volume-that-wraps\n   482797652 442460764 10608340 98% /System/Volumes/Data' WAIT_QUIET_LIMIT=60
is "a long name that wraps the data line is read all the same" "$RC" 1
has "10608340 KB is 10.1 GB" "$ERR" "has only 10.1 GB free"
# a df that cannot be read holds nothing, and the log says so ONCE
for junk in 'Filesystem 1024-blocks Used Available' 'nothing here but one line' 'Filesystem 1024-blocks Used Available\n/dev/x 1000' 'Filesystem 1024-blocks Used Available\n/dev/x 1000 500 lots 50% /' 'Filesystem 1024-blocks Used Available\n/dev/x 1000 500 -5 50% /' 'Filesystem 1024-blocks Used Available\n/dev/x 1000 500 99999999999999 50% /' 'Filesystem 1024-blocks Used Available\n/dev/x 1000 500 1.5 50% /'; do
  no_lock
  g wait STAND_IN_DF="$junk"
  is "a df that cannot be read holds nothing: '$junk'" "$RC" 0
  has "and the log says so" "$OUT" "the free space of /System/Volumes/Data cannot be read"
  g release
done
no_lock
g wait STAND_IN_DF=none
is "a df that fails holds nothing" "$RC" 0
has "and the log says so" "$OUT" "nothing is held back for it"
g release
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
fresh
g wait STAND_IN_DF=none WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=60
is "a job that waits for the lock reads the disk at every poll" "$(dcalls)" 4
is "and says that it cannot be read once, not at every poll" "$(count_of "$OUT" 'cannot be read')" 1
no_lock
lock_of 999 linux "$(alive_pid)" $((T0 - 100))
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_HOLDER=4001 WAIT_QUIET_LIMIT=60
is "a disk that is short and a lock that is held: the job waits for the disk first" "$RC" 1
has "and says the disk" "$ERR" "the mini's disk has only 12.4 GB free"
hasnt "not the lock" "$ERR" "CI lock is held"
no_lock
marker r116 $((T0 - 60)) $((T0 + 3600))
fresh
g wait STAND_IN_DISK_KB="$LOW" WAIT_QUIET_LIMIT=60
is "a quiet window comes first: it is what the job says it waits for" "$RC" 1
has "the line is the window's" "$ERR" "round r116's checks"
hasnt "and not the disk's" "$ERR" "disk has only"
is "and while a window stands df is not called" "$(dcalls)" 0
no_marker
no_lock
fresh
g wait STAND_IN_SWAP="$BUSY" STAND_IN_FREE=20 STAND_IN_DISK_KB="$LOW" WAIT_QUIET_LIMIT=60
is "a swap that holds comes before the disk" "$RC" 1
has "the line is the swap's" "$ERR" "the mini's swap is 80.0% used"
hasnt "and not the disk's" "$ERR" "disk has only"
is "and while the swap holds df is not called" "$(dcalls)" 0
no_lock
g status STAND_IN_DISK_KB="$LOW"
is "status with a disk that holds: exit 3" "$RC" 3
has "it says why and that a job would wait" "$OUT" "the mini's disk has only 12.4 GB free on /System/Volumes/Data (a job waits under 15 GB): a job would wait"
has "and that there is no quiet window, as always" "$OUT" "wait_quiet: no quiet window"
is "status does not take the lock" "$([ -d "$LOCK" ] && echo yes || echo no)" no
g status
is "status with room: exit 0" "$RC" 0
has "it says the disk holds no job, with the number" "$OUT" "the disk holds no job: 64.0 GB free on /System/Volumes/Data (a job waits under 15 GB)"
g status WAIT_QUIET_DISK_GB=0
is "status with the wait turned off: exit 0" "$RC" 0
has "it says the disk is not looked at" "$OUT" "the disk is not looked at (WAIT_QUIET_DISK_GB=0)"
g status STAND_IN_DF=none
is "status with a df that fails: exit 0, and it says so" "$RC" 0
has "in the same words as a job would" "$OUT" "the free space of /System/Volumes/Data cannot be read"
g help
has "help names the setting" "$OUT" "WAIT_QUIET_DISK_GB"
has "and the rule" "$OUT" "While the disk of the mini is nearly full, the job waits"

echo "== the settings"
g wait WAIT_QUIET_POLL=abc
is "a poll that is no number is refused" "$RC" 2
has "in plain words" "$ERR" "WAIT_QUIET_POLL must be a whole number of seconds"
g wait WAIT_QUIET_POLL=0
is "a poll of 0 would never move the clock: refused" "$RC" 2
g frobnicate
is "an unknown word is refused" "$RC" 2
has "and named" "$ERR" "unknown word 'frobnicate'"
g help
has "help says what the script is for" "$OUT" "wait_quiet.sh: what a CI job does first on the Mac mini"

echo "== the job's holder is found above the script"
# The stand-in ps (made at the top of this file) has a table of processes: the script itself is the one that is not in it; its parent is
# 4001, which is a sleep, whose parent 4002 is a Runner.Worker.
no_lock
OUT=$(env -u WAIT_QUIET_HOLDER PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" PAR_QUIET_NOW="$T0" bash "$guard" wait 2>&1)
is "a Runner.Worker two levels up is the holder" "$(owner holder)" 4002
no_lock
OUT=$(env -u WAIT_QUIET_HOLDER STAND_IN_NAME=/usr/bin/other PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" PAR_QUIET_NOW="$T0" bash "$guard" wait 2>&1)
is "no Runner.Worker above: the holder is none" "$(owner holder)" none
no_lock
OUT=$(env -u WAIT_QUIET_HOLDER PATH="$T/noisy:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" PAR_QUIET_NOW="$T0" bash "$guard" wait 2>&1)
is "a ps that only complains on its standard output: the holder is none (a complaint is no pid)" "$(owner holder)" none
no_lock

echo "== with the real clock"
no_lock
marker r8 "$(date +%s)" $(($(date +%s) + 600))
( sleep 2; rm -f "$MARK" ) &
BG="$BG $!"
SECONDS=0
greal wait WAIT_QUIET_POLL=1 WAIT_QUIET_LIMIT=30
is "it really sleeps, and goes on when the marker is taken away" "$RC" 0
has "it says how long it waited" "$OUT" "going on after 0 min"
[ "$SECONDS" -ge 2 ] && [ "$SECONDS" -le 8 ] && ok "after about two seconds ($SECONDS s)" || bad "it waited $SECONDS s, not about 2"
g release
no_lock
holder=$(alive_pid)
lock_of 55 linux "$holder" "$(date +%s)"
( sleep 2; kill "$holder" ) &
BG="$BG $!"
greal wait WAIT_QUIET_POLL=1 WAIT_QUIET_LIMIT=30 WAIT_QUIET_HOLDER=4001
is "the end of the holder's process frees the lock within a poll" "$RC" 0
has "the next job took it over" "$OUT" "took over a stale lock"
no_lock
# Six jobs start at once: ONE gets the lock, the others wait and give up. mkdir is atomic, so there is never a second.
i=0
while [ "$i" -lt 6 ]; do
  i=$((i + 1))
  pid=$(alive_pid)
  ( env -u PAR_QUIET_NOW PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" WAIT_QUIET_HOLDER="$pid" WAIT_QUIET_POLL=1 WAIT_QUIET_LIMIT=3 bash "$guard" wait >"$T/job$i.out" 2>"$T/job$i.err"; echo $? >"$T/job$i.rc" ) &
  BG="$BG $!"
done
wait
went=0
refused=0
for rc in "$T"/job*.rc; do
  case "$(cat "$rc")" in 0) went=$((went + 1)) ;; 1) refused=$((refused + 1)) ;; esac
done
is "of six jobs that start together exactly one goes on" "$went" 1
is "and the five others give up" "$refused" 5

echo
echo "test_wait_quiet: $checks checks, $failed failed"
[ "$failed" = 0 ]
