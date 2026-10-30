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

# g WORD [VAR=value ...]: the guard with the stand-in clock, on the scratch marker and lock. OUT, ERR and RC say what came out.
g() {
  local word=$1
  shift
  OUT=$(env PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" PAR_QUIET_NOW="$NOW" WAIT_QUIET_HOLDER="$HOLDER" "$@" bash "$guard" "$word" 2>"$T/err")
  RC=$?
  ERR=$(cat "$T/err")
}

# greal WORD [VAR=value ...]: the same with the REAL clock.
greal() {
  local word=$1
  shift
  OUT=$(env -u PAR_QUIET_NOW PATH="$T/bin:$PATH" PAR_QUIET_FILE="$MARK" WAIT_QUIET_LOCK="$LOCK" WAIT_QUIET_HOLDER="$HOLDER" "$@" bash "$guard" "$word" 2>"$T/err")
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
