#!/bin/bash
# wait_quiet.sh: what a CI job does first on the Mac mini, the machine that is also home to the owner's workers and to the whole
# checks of a merge round (release/RUNNER.md). Four rules, and nothing else:
#   * While the quiet-window marker stands, the job waits. A round writes that marker (/private/tmp/cursio-par-quiet.json) while its
#     pictures and times are measured, and a build that starts then spoils the measurement. The marker is read as .par/tools/quiet.py
#     reads it: it needs a tag and a start time; older than six hours, or written more than an hour ahead of this clock, it is ignored.
#   * While the mini is swapping, the job waits (fix166, b606). A build that starts on a mini whose memory is gone makes it thrash for
#     an hour, and the owner's workers with it. "Swapping" is the rule of the queue's own hold (.par/tools/swap.py), both halves of it:
#     MORE than WAIT_QUIET_SWAP percent of the swap is in use (default 75) AND the free memory is under 50% now. A swap that is full of
#     old pages while the memory is free is history, and holds nothing. One call of `sysctl -n vm.swapusage kern.memorystatus_level`
#     a poll tells both, and the shell's own string commands read it. When the mini will not say, nothing is held and the log says so once.
#   * While the disk of the mini is nearly full, the job waits (fix167, b610). On 2026-11-01 a CI job died of "No space left on device"
#     (the runner's own log, exit 134) while test folders of the owner's workers had filled the Data volume, whose free space the swap and
#     everything else share (one APFS container). The job waits while the volume (WAIT_QUIET_DISK_PATH, /System/Volumes/Data) has LESS
#     than WAIT_QUIET_DISK_GB gigabytes free (default 15; 0 = never look). One call of `df -k` a poll tells it, and the shell's own string
#     commands read it. When df will not say, nothing is held and the log says so once.
#   * Only ONE CI job builds at a time: the job takes a lock (a folder made with mkdir, which is atomic) and lets it go in its last
#     step. A lock whose job has ended, or that is older than three hours, is stale and is taken over.
# It polls every 20 seconds, gives up after 90 minutes with a plain line (the job fails and is started again later), and says one line
# every 5 minutes so that a long wait is seen in the log (the first line comes at once, and it carries the number of the free space when
# the disk is what holds the job). The window is looked at first, then the swap, then the disk, and only then the lock: a job that waits
# for the swap or the disk holds nothing.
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
#   WAIT_QUIET_SWAP     75      a whole percent of the swap in use, over which (with the memory short) a job waits; 0 = never look
#   WAIT_QUIET_FREE     50      a whole percent of the memory free, under which the memory is short; 100 = the swap alone decides
#   WAIT_QUIET_DISK_GB  15      a whole number of gigabytes free on the volume, under which a job waits; 0 = the disk is never looked at
#   WAIT_QUIET_DISK_PATH        the volume that `df -k` is asked about (default /System/Volumes/Data, the mini's Data volume)
#   WAIT_QUIET_HOLDER   the pid that stands for this job; by default the Runner.Worker above this script, else `none`
#
# bash 3.2 (the one macOS ships) is enough: no arrays, no mapfile. The waiting loop starts almost no programs: the marker and the
# lock are read with the shell's own commands, and the swap costs the one `sysctl` of a poll (macOS keeps it in no file that a shell could
# read) and the disk the one `df` of a poll, both parsed with the shell's own string commands: no awk, no sed, no python, no here-string
# (bash makes a file for it, which a full disk would refuse at the very moment the answer matters).

set -u

MARKER=${PAR_QUIET_FILE:-/private/tmp/cursio-par-quiet.json}
LOCK=${WAIT_QUIET_LOCK:-/private/tmp/cursio-ci.lock}
POLL=${WAIT_QUIET_POLL:-20}
LIMIT=${WAIT_QUIET_LIMIT:-5400}
SAY=${WAIT_QUIET_SAY:-300}
STALE=${WAIT_QUIET_STALE:-10800}
SWAP_LIMIT=${WAIT_QUIET_SWAP:-75}
SWAP_FREE=${WAIT_QUIET_FREE:-50} # swap.py's HIGH_FREE: the memory is short now when less than this percent of it is free
DISK_GB=${WAIT_QUIET_DISK_GB:-15} # the free space (gigabytes of the Data volume) under which a job waits; the 2026-11-01 incident ended at 12 GB
DISK_PATH=${WAIT_QUIET_DISK_PATH:-/System/Volumes/Data}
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
# need_percent NAME VALUE: dies unless VALUE is a whole percent from 0 to 100, and sets PCT to it as a plain number (010 is ten, not an octal).
need_percent() {
  case "$2" in
    '' | *[!0-9]* | ????*) die 2 "WAIT_QUIET_$1 must be a whole percent from 0 to 100, not '$2'" ;;
  esac
  PCT=$((10#$2))
  [ "$PCT" -le 100 ] || die 2 "WAIT_QUIET_$1 must be a whole percent from 0 to 100, not '$2'"
}
need_percent SWAP "$SWAP_LIMIT"
SWAP_LIMIT=$PCT
need_percent FREE "$SWAP_FREE"
SWAP_FREE=$PCT
# need_gb NAME VALUE: dies unless VALUE is a whole number of gigabytes of at most four digits, and sets GBS to it as a plain number (010 is ten).
need_gb() {
  case "$2" in
    '' | *[!0-9]* | ?????*) die 2 "WAIT_QUIET_$1 must be a whole number of gigabytes, not '$2'" ;;
  esac
  GBS=$((10#$2))
}
need_gb DISK_GB "$DISK_GB"
DISK_GB=$GBS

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

# ---- the swap --------------------------------------------------------------------------------------------------------------------

SW_OK=0 SW_USED="" SW_TOTAL="" SW_PCT="" SW_FREE="" SW_WHY=""
SW_NOTED=0 # the line that says the swap cannot be read is said once

# Sets MB to the whole megabytes in a size as sysctl writes it (12288.00M; G and K are read as well, with two decimals). Fails on anything else.
to_mb() {
  local value=$1 unit number whole frac=""
  unit=${value: -1}
  number=${value%?}
  whole=${number%%.*}
  case "$number" in *.*) frac=${number#*.} ;; esac
  case "$whole" in '' | *[!0-9]*) return 1 ;; esac
  case "$frac" in *[!0-9]*) return 1 ;; esac
  [ "${#whole}" -le 12 ] || return 1
  frac=${frac}00
  frac=$((10#${frac:0:2}))
  whole=$((10#$whole))
  case "$unit" in
    M) MB=$whole ;;
    G) MB=$((whole * 1024 + frac * 1024 / 100)) ;;
    K) MB=$((whole / 1024)) ;;
    *) return 1 ;;
  esac
}

# Reads the swap with ONE call of sysctl (the swap's own line, then the percent of the memory that is free) and sets SW_OK to 1, or to 0 when
# it cannot be read. Read: SW_USED and SW_TOTAL in whole megabytes, SW_PCT (the percent in use, one decimal) and SW_FREE (the free memory in
# percent; empty when sysctl did not say). The text is cut with the shell's own commands: nothing but that one sysctl is started.
read_swap() {
  local sysctl_bin=sysctl text line rest level tenths
  SW_OK=0 SW_USED="" SW_TOTAL="" SW_PCT="" SW_FREE=""
  command -v sysctl >/dev/null 2>&1 || sysctl_bin=/usr/sbin/sysctl
  text=$("$sysctl_bin" -n vm.swapusage kern.memorystatus_level 2>/dev/null)
  line=${text%%$'\n'*}
  case "$line" in *"total = "*"used = "*) ;; *) return 0 ;; esac
  rest=${line#*total = }
  to_mb "${rest%%[[:space:]]*}" || return 0
  SW_TOTAL=$MB
  rest=${line#*used = }
  to_mb "${rest%%[[:space:]]*}" || return 0
  SW_USED=$MB
  tenths=0
  [ "$SW_TOTAL" -le 0 ] || tenths=$((SW_USED * 1000 / SW_TOTAL))
  SW_PCT="$((tenths / 10)).$((tenths % 10))"
  case "$text" in
    *$'\n'*)
      level=${text#*$'\n'}
      level=${level%%$'\n'*}
      level=${level//[[:space:]]/}
      case "$level" in '' | *[!0-9]* | ????*) ;; *) SW_FREE=$((10#$level)) ;; esac
      ;;
  esac
  SW_OK=1
}

# Returns 0 when the swap holds a job back, and SW_WHY then says why in one sentence: MORE than SWAP_LIMIT percent of the swap is in use AND
# less than SWAP_FREE percent of the memory is free now (where sysctl does not say how much is free, the swap alone decides). Returns 1 when
# nothing is held: the limit is 0, the swap cannot be read (the log says so once), or the memory is at ease and a full swap is only history.
swap_holds() {
  [ "$SWAP_LIMIT" -gt 0 ] || return 1
  read_swap
  if [ "$SW_OK" != 1 ]; then
    if [ "$SW_NOTED" = 0 ]; then
      SW_NOTED=1
      say "the swap of this machine cannot be read (no sysctl, or it said something else): nothing is held back for it"
    fi
    return 1
  fi
  [ $((SW_USED * 100)) -gt $((SWAP_LIMIT * SW_TOTAL)) ] || return 1
  SW_WHY="the mini's swap is $SW_PCT% used ($SW_USED of $SW_TOTAL MB, over $SWAP_LIMIT%)"
  if [ -n "$SW_FREE" ]; then
    [ "$SW_FREE" -lt "$SWAP_FREE" ] || return 1
    SW_WHY="$SW_WHY and its memory is short now: $SW_FREE% free (under $SWAP_FREE%)"
  fi
  return 0
}

# ---- the disk --------------------------------------------------------------------------------------------------------------------

DK_OK=0 DK_KB="" DK_TENTHS="" DK_WHY=""
DK_NOTED=0 # the line that says the disk cannot be read is said once

# Reads the free space of DISK_PATH with ONE call of `df -k` (macOS and Linux both print a header line, then Filesystem, the size in
# kilobytes, Used and Available as the first four words after the header; a long name that wraps puts the numbers on the next line, which
# the splitting into words does not mind) and sets DK_OK to 1, or to 0 when it cannot be read. Read: DK_KB, the whole kilobytes free, and DK_TENTHS,
# the same in tenths of a gigabyte, rounded down. The text is cut with the shell's own commands and nothing else is started: no
# here-string either, because bash makes a file for it and a disk with nothing free would refuse it, so the job would not be held at the
# very moment that it must be.
read_disk() {
  local df_bin=df text body avail
  DK_OK=0 DK_KB="" DK_TENTHS=""
  command -v df >/dev/null 2>&1 || df_bin=/bin/df
  text=$("$df_bin" -k "$DISK_PATH" 2>/dev/null)
  case "$text" in *$'\n'*) ;; *) return 0 ;; esac
  body=${text#*$'\n'}
  set -f
  # shellcheck disable=SC2086
  set -- $body
  set +f
  avail=${4:-}
  case "$avail" in '' | *[!0-9]* | ?????????????*) return 0 ;; esac
  DK_KB=$((10#$avail))
  DK_TENTHS=$((DK_KB * 10 / 1048576))
  DK_OK=1
}

# Returns 0 when the disk holds a job back, and DK_WHY then says why in one sentence: the volume has LESS than DISK_GB gigabytes free (exactly
# that much is enough). Returns 1 when nothing is held: the limit is 0, df cannot be read (the log says so once), or there is room.
disk_holds() {
  [ "$DISK_GB" -gt 0 ] || return 1
  read_disk
  if [ "$DK_OK" != 1 ]; then
    if [ "$DK_NOTED" = 0 ]; then
      DK_NOTED=1
      say "the free space of $DISK_PATH cannot be read (no df, or it said something else): nothing is held back for it"
    fi
    return 1
  fi
  [ "$DK_KB" -lt $((DISK_GB * 1048576)) ] || return 1
  DK_WHY="the mini's disk has only $((DK_TENTHS / 10)).$((DK_TENTHS % 10)) GB free on $DISK_PATH (a job waits under $DISK_GB GB)"
  return 0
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
    elif swap_holds; then
      why=swap
    elif disk_holds; then
      why=disk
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
      if [ "$why" = window ]; then
        why=$(window_words "$at")
      elif [ "$why" = swap ]; then
        why=$SW_WHY
      elif [ "$why" = disk ]; then
        why=$DK_WHY
      elif [ -n "$LOCK_KIND" ]; then
        why=$(lock_words)
      else
        why="the CI lock was taken a moment ago by another job"
      fi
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
  if swap_holds; then
    say "$SW_WHY: a job would wait"
    busy=1
  elif [ "$SWAP_LIMIT" = 0 ]; then
    say "the swap is not looked at (WAIT_QUIET_SWAP=0)"
  elif [ "$SW_OK" = 1 ]; then
    say "the swap holds no job: ${SW_PCT}% used ($SW_USED of $SW_TOTAL MB)${SW_FREE:+, $SW_FREE% of the memory free}"
  fi
  if disk_holds; then
    say "$DK_WHY: a job would wait"
    busy=1
  elif [ "$DISK_GB" = 0 ]; then
    say "the disk is not looked at (WAIT_QUIET_DISK_GB=0)"
  elif [ "$DK_OK" = 1 ]; then
    say "the disk holds no job: $((DK_TENTHS / 10)).$((DK_TENTHS % 10)) GB free on $DISK_PATH (a job waits under $DISK_GB GB)"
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
