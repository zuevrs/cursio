#!/bin/bash
# wait_quiet.sh: what a CI job does first on the Mac mini, the machine that is also home to the owner's workers and to the whole
# checks of a merge round (release/RUNNER.md). Two rules, and nothing else:
#   * While the quiet-window marker stands, the job waits. A round writes that marker (/private/tmp/cursio-par-quiet.json) while its
#     pictures and times are measured, and a build that starts then spoils the measurement. The marker is read as .par/tools/quiet.py
#     reads it: it needs a tag and a start time; older than six hours, or written more than an hour ahead of this clock, it is ignored.
#   * Only ONE CI job builds at a time: the job takes a lock (a folder made with mkdir, which is atomic) and lets it go in its last
#     step. A lock whose job has ended, or that is older than three hours, is stale and is taken over.
# It polls every 20 seconds, gives up after 90 minutes with a plain line (the job fails and is started again later), and says one line
# every 5 minutes so that a long wait is seen in the log.
#
#   bash release/runner/wait_quiet.sh            wait until the mini is quiet and free, then take the lock
#   bash release/runner/wait_quiet.sh release    let the lock go (the last step of the job; it does nothing to another job's lock)
#   bash release/runner/wait_quiet.sh status     say what stands; exit 3 when a job would have to wait, 0 when it would not
#
# For the tests (test_wait_quiet.sh) and for a machine that is not the mini; each is a plain number of seconds unless it says more:
#   PAR_QUIET_FILE      the marker's path (as in quiet.py)
#   PAR_QUIET_NOW       a stand-in clock, in seconds (as in quiet.py): when it is set nothing sleeps, the clock moves by the poll time
#   WAIT_QUIET_LOCK     the lock's path (default /private/tmp/cursio-ci.lock)
#   WAIT_QUIET_POLL     20      WAIT_QUIET_LIMIT  5400      WAIT_QUIET_SAY  300      WAIT_QUIET_STALE  10800
#   WAIT_QUIET_HOLDER   the pid that stands for this job; by default the Runner.Worker above this script, else `none`
#
# bash 3.2 (the one macOS ships) is enough: no arrays, no mapfile. The waiting loop starts almost no programs: the marker and the
# lock are read with the shell's own commands.

set -u

MARKER=${PAR_QUIET_FILE:-/private/tmp/cursio-par-quiet.json}
LOCK=${WAIT_QUIET_LOCK:-/private/tmp/cursio-ci.lock}
POLL=${WAIT_QUIET_POLL:-20}
LIMIT=${WAIT_QUIET_LIMIT:-5400}
SAY=${WAIT_QUIET_SAY:-300}
STALE=${WAIT_QUIET_STALE:-10800}
MARKER_STALE=21600   # quiet.py: a marker older than six hours belongs to a round that died
MARKER_FUTURE=3600   # quiet.py: one written more than an hour ahead of this clock is a clock gone wrong
MARKER_PLAN=7200     # quiet.py: a marker that does not say when it is planned to end is planned for 120 minutes
NO_OWNER_AFTER=60    # a lock with no name on it after a minute was left by a job that died at the moment of making it

say() { echo "wait_quiet: $*"; }

die() {
  local code=$1
  shift
  echo "wait_quiet: $*" >&2
  # On a runner this line also becomes the red note at the top of the job's page.
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error::wait_quiet: $*"
  exit "$code"
}

need_seconds() {
  case "$2" in
    '' | *[!0-9]*) die 2 "WAIT_QUIET_$1 must be a whole number of seconds, not '$2'" ;;
  esac
}
need_seconds POLL "$POLL"
need_seconds LIMIT "$LIMIT"
need_seconds SAY "$SAY"
need_seconds STALE "$STALE"
[ "$POLL" -ge 1 ] || die 2 "WAIT_QUIET_POLL must be at least 1 second"

# The clock. A stand-in (PAR_QUIET_NOW) is read as quiet.py reads it, and one that is no number is ignored.
FAKE_NOW=${PAR_QUIET_NOW:-}
FAKE_NOW=${FAKE_NOW%%.*}
case "$FAKE_NOW" in
  *[!0-9]*) FAKE_NOW="" ;;
esac

# Sets NOW to the time in seconds.
now() {
  if [ -n "$FAKE_NOW" ]; then NOW=$FAKE_NOW; else NOW=$(date +%s); fi
}

snooze() {
  if [ -n "$FAKE_NOW" ]; then FAKE_NOW=$((FAKE_NOW + $1)); else sleep "$1"; fi
}

hhmm() {
  date -r "$1" '+%H:%M' 2>/dev/null || date -d "@$1" '+%H:%M' 2>/dev/null || echo '--:--'
}

mtime() {
  stat -c %Y "$1" 2>/dev/null || stat -f %m "$1" 2>/dev/null || echo 0
}

# ---- the quiet window ------------------------------------------------------------------------------------------------------------

# Sets JV to the value of a key of the JSON text $1: a string without its quotes, or a run of digits. Nothing when the key is not there
# or its value is neither. The marker is one flat object that quiet.py wrote; this is all of JSON that it needs.
json_value() {
  local rest=${1#*\"$2\"}
  JV=""
  [ "$rest" != "$1" ] || return 0
  rest=${rest#"${rest%%[![:space:]]*}"}
  case "$rest" in
    :*) rest=${rest#:} ;;
    *) return 0 ;;
  esac
  rest=${rest#"${rest%%[![:space:]]*}"}
  case "$rest" in
    \"*)
      rest=${rest#\"}
      JV=${rest%%\"*}
      ;;
    [0-9]*) JV=${rest%%[!0-9]*} ;;
  esac
}

# Sets W_ON to 1 when a marker counts at the time $1 (then W_TAG, W_SINCE and W_ENDS say what it holds), and to 0 when none does.
window_at() {
  local at=$1 text
  W_ON=0
  [ -f "$MARKER" ] || return 0
  { text=$(<"$MARKER"); } 2>/dev/null || return 0
  text=${text//$'\n'/ }
  text=${text//$'\r'/ }
  json_value "$text" tag
  W_TAG=$JV
  json_value "$text" since
  W_SINCE=$JV
  json_value "$text" until
  W_ENDS=$JV
  [ -n "$W_TAG" ] || return 0
  case "$W_SINCE" in '' | *[!0-9]*) return 0 ;; esac
  [ $((at - W_SINCE)) -le "$MARKER_STALE" ] || return 0
  [ $((W_SINCE - at)) -le "$MARKER_FUTURE" ] || return 0
  case "$W_ENDS" in '' | *[!0-9]*) W_ENDS=$((W_SINCE + MARKER_PLAN)) ;; esac
  W_ON=1
}

# One sentence for the log, as quiet.py's `words` says it.
window_words() {
  local left=$((W_ENDS - $1)) plan
  if [ "$left" -ge 60 ]; then
    plan="planned to end $(hhmm "$W_ENDS"), $((left / 60)) min from now"
  else
    plan="planned to end $(hhmm "$W_ENDS"), and that time has passed: the checks run long"
  fi
  echo "the mini is in a quiet window: round $W_TAG's checks run there since $(hhmm "$W_SINCE") ($plan)"
}

# ---- the lock --------------------------------------------------------------------------------------------------------------------

# The job's holder: the Runner.Worker process above this script, which lives exactly as long as the job. `none` when it is not found
# (then the job's end is told only by the last step, or by the three hours).
find_holder() {
  local p=$$ n=0 name
  if [ -n "${WAIT_QUIET_HOLDER:-}" ]; then
    echo "$WAIT_QUIET_HOLDER"
    return 0
  fi
  while [ "$n" -lt 12 ]; do
    p=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' ')
    case "$p" in '' | 0 | 1 | *[!0-9]*) break ;; esac
    name=$(ps -o comm= -p "$p" 2>/dev/null)
    case "${name##*/}" in
      Runner.Worker)
        echo "$p"
        return 0
        ;;
    esac
    n=$((n + 1))
  done
  echo none
}

# kill -0 is a builtin (no program is started) and says yes for a process of this user; ps says yes for any user's, and only an answer that is
# exactly the pid counts: a ps that is not allowed here, or a wrapper around it, may print a line of complaint on its standard output.
alive() {
  kill -0 "$1" 2>/dev/null && return 0
  [ "$(ps -p "$1" -o pid= 2>/dev/null | tr -d ' ')" = "$1" ]
}

# Sets O_run, O_attempt, O_job, O_holder and O_since from the name that a job wrote in its lock.
read_owner() {
  local key value
  O_run="" O_attempt="" O_job="" O_holder="" O_since=""
  [ -f "$LOCK/owner" ] || return 0
  while IFS='=' read -r key value; do
    case "$key" in
      run) O_run=$value ;;
      attempt) O_attempt=$value ;;
      job) O_job=$value ;;
      holder) O_holder=$value ;;
      since) O_since=$value ;;
    esac
  done <"$LOCK/owner"
}

# Sets LOCK_STATE to none, mine, held or stale, and LOCK_KIND to the reason, as seen at the time $1.
inspect_lock() {
  local at=$1 age
  LOCK_STATE=none
  LOCK_KIND=""
  [ -d "$LOCK" ] || return 0
  read_owner
  case "$O_since" in
    '' | *[!0-9]*)
      LOCK_SINCE=$(mtime "$LOCK")
      LOCK_KIND=unnamed
      age=$((at - LOCK_SINCE))
      if [ "$age" -gt "$NO_OWNER_AFTER" ]; then LOCK_STATE=stale; else LOCK_STATE=held; fi
      return 0
      ;;
  esac
  LOCK_SINCE=$O_since
  age=$((at - LOCK_SINCE))
  [ "$age" -ge 0 ] || age=0
  if [ -n "$O_holder" ] && [ "$O_holder" != none ] && [ "$O_holder" = "$MY_HOLDER" ]; then
    LOCK_STATE=mine
    LOCK_KIND=mine
  elif [ "${O_run:-none}" != none ] && [ "$O_run" = "${GITHUB_RUN_ID:-}" ] && [ "$O_attempt" = "${GITHUB_RUN_ATTEMPT:-none}" ] && [ "$O_job" = "${GITHUB_JOB:-}" ]; then
    LOCK_STATE=mine
    LOCK_KIND=mine
  elif [ "$age" -gt "$STALE" ]; then
    LOCK_STATE=stale
    LOCK_KIND=old
  elif [ -n "$O_holder" ] && [ "$O_holder" != none ] && ! alive "$O_holder"; then
    LOCK_STATE=stale
    LOCK_KIND=gone
  else
    LOCK_STATE=held
    LOCK_KIND=running
  fi
}

lock_words() {
  local base
  base="the CI lock is held by run ${O_run:-none}, job ${O_job:-none} since $(hhmm "$LOCK_SINCE")"
  case "$LOCK_KIND" in
    unnamed) echo "the CI lock has no name on it" ;;
    mine) echo "the CI lock is this job's" ;;
    old) echo "$base, more than $((STALE / 60)) minutes ago" ;;
    gone) echo "$base, and that job has ended (pid $O_holder is gone)" ;;
    *) echo "$base, and it is still running" ;;
  esac
}

write_owner() {
  now
  {
    echo "run=${GITHUB_RUN_ID:-none}"
    echo "attempt=${GITHUB_RUN_ATTEMPT:-none}"
    echo "job=${GITHUB_JOB:-none}"
    echo "holder=$MY_HOLDER"
    echo "since=$NOW"
  } >"$LOCK/owner.$$" && mv "$LOCK/owner.$$" "$LOCK/owner"
}

# A stale lock goes by a rename (atomic) and then a delete. Two jobs that find the same lock stale at the same instant can in theory
# both pass; that needs two runners on the mini, and there is one.
break_lock() {
  local grave="$LOCK.stale.$$" why
  why=$(lock_words)
  mv "$LOCK" "$grave" 2>/dev/null || return 1
  rm -rf "$grave"
  say "took over a stale lock: $why"
}

# One try. Returns 0 when the lock is this job's now; otherwise inspect_lock has told who has it.
take_lock() {
  if mkdir "$LOCK" 2>/dev/null; then
    write_owner
    return 0
  fi
  now
  inspect_lock "$NOW"
  case "$LOCK_STATE" in
    mine) return 0 ;;
    stale)
      if break_lock && mkdir "$LOCK" 2>/dev/null; then
        write_owner
        return 0
      fi
      ;;
  esac
  return 1
}

release_lock() {
  if [ ! -d "$LOCK" ]; then
    say "no CI lock to let go"
    return 0
  fi
  now
  inspect_lock "$NOW"
  case "$LOCK_STATE" in
    mine | stale)
      rm -rf "$LOCK"
      say "let the CI lock go"
      ;;
    *) say "the CI lock is not this job's, so it stays: $(lock_words)" ;;
  esac
  return 0
}

# ---- the three words -------------------------------------------------------------------------------------------------------------

wait_for_the_mini() {
  local started at last why
  now
  started=$NOW
  last=$((started - SAY)) # the first line comes at once
  while :; do
    now
    at=$NOW
    window_at "$at"
    if [ "$W_ON" = 1 ]; then
      why=window
    elif take_lock; then
      if [ "$at" -gt "$started" ]; then
        say "the mini is quiet and free: going on after $(((at - started) / 60)) min $(((at - started) % 60)) s"
      else
        say "the mini is quiet and free: going on"
      fi
      return 0
    else
      why=lock
    fi
    if [ $((at - started)) -ge "$LIMIT" ] || [ $((at - last)) -ge "$SAY" ]; then
      if [ "$why" = window ]; then why=$(window_words "$at"); elif [ -n "$LOCK_KIND" ]; then why=$(lock_words); else why="the CI lock was taken a moment ago by another job"; fi
      if [ $((at - started)) -ge "$LIMIT" ]; then
        die 1 "gave up after $((LIMIT / 60)) minutes: $why. Nothing was built; start this job again later."
      fi
      say "waiting, $(((at - started) / 60)) of $((LIMIT / 60)) min: $why"
      last=$at
    fi
    snooze "$POLL"
  done
}

show_status() {
  local busy=0
  now
  window_at "$NOW"
  inspect_lock "$NOW"
  if [ "$W_ON" = 1 ]; then
    say "$(window_words "$NOW")"
    busy=1
  else
    say "no quiet window"
  fi
  case "$LOCK_STATE" in
    none) say "no CI lock" ;;
    mine) say "$(lock_words)" ;;
    stale) say "$(lock_words): stale, the next job takes it over" ;;
    *)
      say "$(lock_words)"
      busy=1
      ;;
  esac
  [ "$busy" = 0 ] || exit 3
}

# The holder is looked for only where it matters: to take or let go of the lock, and in `status` when there is a lock to compare it with
# (a call of ps for nothing is a call of ps).
MY_HOLDER=none
case "${1:-wait}" in
  wait | release) MY_HOLDER=$(find_holder) ;;
  status) [ -d "$LOCK" ] && MY_HOLDER=$(find_holder) ;;
esac

case "${1:-wait}" in
  wait) wait_for_the_mini ;;
  release) release_lock ;;
  status) show_status ;;
  -h | --help | help) sed -n '2,/^set -u/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//' ;;
  *) die 2 "unknown word '$1': it is wait, release or status" ;;
esac
