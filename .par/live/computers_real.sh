#!/bin/bash
# computers_real.sh: the command line against ANOTHER computer, over a REAL ssh. A test with a stand-in for ssh says what its author thinks
# a far end says; this runs the real thing (the 2026-10-29 real checks found five faults that way: `.par/ref/real_checks_2026-10-29.md`).
# It replaces `remote_check.sh` (the read-only commands) and `silent_sweep_machine.sh` (the failing shapes, with `--machine`), and adds the
# pane round and `machine update`. It was written where no real ssh could be run (`--dry` and a stand-in for ssh were): the first real run
# is the orchestrator's, and a FAIL line that names a pattern may be this file's own wrong guess of a word, so read what it says it saw.
#
#   computers_real.sh [--dry] [--host DEST] [--shapes FILE] NAME BINARY [HOME]
#
#   NAME     the Computer. It is the name Cursio uses for it in the config that this script makes, and the place that ssh goes to (a
#            `user@host` or a name of ~/.ssh/config), unless --host says another place. ssh must already work for it without asking
#            anything (a key or an agent, and the host key known): the script never answers a question and never adds a host key.
#   BINARY   the Cursio to try (this computer's kind: it is copied there, so the other computer must run the same kind of program).
#   HOME     a throwaway folder on THIS computer that the script keeps its own state in (default: a new folder in /tmp). It is never the
#            real home or a folder of it; every Cursio that runs here is given it as its HOME, CURSIO_HOME and CURSIO_CONFIG.
#   --dry    print each command and what would be sent, run nothing and make nothing (every check says `dry`).
#   --host   where ssh goes, when NAME is not a place ssh knows.
#   --shapes a file of more failing command lines, one for each line as it is typed without `cursio` and `--machine`; the 114 shapes of
#            `silent_sweep_machine.sh` can be put in one (lines that start with # are skipped). The built-in list is the shapes of
#            `src/computers_tests/sweep.rs`.
#
# What it does, one line for each check, `ok|FAIL|skip|dry  SECONDS  what  (what it saw)`, and at the end `N checks, M failed`:
#   1. makes its throwaway home here and a config with the Computers: NAME (its Cursio is a wrapper there, see below), NAME-plain (no
#      `command`: the place that `machine update` keeps), nocursio (a `command` that is not there), nohost (a name that does not exist)
#      and silent (an address that does not answer);
#   2. makes a folder on the Computer, copies BINARY into it and writes a wrapper beside it that runs the copy in that folder, with a HOME
#      of the folder's, CURSIO_HOME of the folder's and an empty config: nothing of the Computer's real home is read or written by a
#      command of NAME, and no agent is ever started (the pane is a plain `sh`);
#   3. the read-only commands with --machine (doctor --machines, hooks look, sessions, schedule list, plugin list);
#   4. what was found wrong on 2026-10-29: F7 (no Cursio there says so), F9 (project root with no pane), the failing shapes (F6: none may
#      be silent);
#   5. the pane round: spawn a plain sh, ps, send, read, wait (F10), close, and end the server there;
#   6. `machine update` with a COPY of BINARY, against NAME-plain, twice, and against NAME (F8: it says it changed nothing);
#   7. cleans up what it made there.
#
# What it writes on the Computer, all of it named here and again in the lines it prints:
#   /tmp/cursio-computers-real.XXXXXX/                a folder from mktemp, and in it: cursio.bin (the copy), cursio (the wrapper), work/
#                                                      (the folder commands run in), fake_home/ (their HOME), home/ (their CURSIO_HOME:
#                                                      what a session server there keeps: cursio.lock, lineage.json, panes/,
#                                                      server.log, session.json, shell-integration/, switch-marks)
#   ~/.cursio/bin/cursio-BUILD, current, previous     ONLY by `machine update` (it keeps a build there and nowhere else), and ONLY when
#                                                      ~/.cursio did not exist before (else the update checks are skipped and the line
#                                                      says so); ~/.cursio/bin and ~/.cursio are made by it too
# and takes away: every file by its name (`rm -f`, never a folder's contents by a pattern) and every folder by `rmdir`, in the order that
# `sweep` below walks the folder it made, saying each path. A folder that is not empty at its end is left and said (that is a FAIL).
# On THIS computer it writes only in HOME (the folder above): config.toml, home/, data/, copy/cursio, far.sh, out.*, wrapper.sh.
#
# It never starts an agent, reads no key, prints no environment, and does not touch the real home of either computer except the one
# case above. Each command has a time limit (90 s; 300 s for an update and the copy of the program).
#
# bash 3.2 is enough (this Mac's own).

set -u
export LC_ALL=C

SELF=$(basename "$0")
USAGE="usage: $SELF [--dry] [--host DEST] [--shapes FILE] NAME BINARY [HOME]"

DRY=0
DEST=""
SHAPES_FILE=""
NAME=""
BIN=""
H=""

die() {
  printf '%s: %s\n' "$SELF" "$*" >&2
  exit 2
}

while [ $# -gt 0 ]; do
  case "$1" in
    --dry) DRY=1 ;;
    --host)
      [ $# -ge 2 ] || die "--host wants a place ($USAGE)"
      DEST=$2
      shift
      ;;
    --shapes)
      [ $# -ge 2 ] || die "--shapes wants a file ($USAGE)"
      SHAPES_FILE=$2
      shift
      ;;
    -h | --help)
      sed -n '2,/^set -u$/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*) die "$1 is not an option ($USAGE)" ;;
    *)
      if [ -z "$NAME" ]; then
        NAME=$1
      elif [ -z "$BIN" ]; then
        BIN=$1
      elif [ -z "$H" ]; then
        H=$1
      else
        die "too many words ($USAGE)"
      fi
      ;;
  esac
  shift
done
[ -n "$NAME" ] && [ -n "$BIN" ] || die "$USAGE"
[ -n "$DEST" ] || DEST=$NAME

# What is let through into a name or a place: the words go into a config file and into a command line.
case "$NAME" in *[!A-Za-z0-9._@-]* | -*) die "the Computer's name may have only letters, digits and . _ @ - (and no - first): $NAME" ;; esac
case "$DEST" in *[!A-Za-z0-9._@:-]* | -*) die "the place for ssh may have only letters, digits and . _ @ : - (and no - first): $DEST" ;; esac
if [ "$DRY" = 0 ]; then
  [ -x "$BIN" ] || die "$BIN is not a program that can be run"
  case "$BIN" in /*) ;; *) BIN=$PWD/$BIN ;; esac
  [ -z "$SHAPES_FILE" ] || [ -r "$SHAPES_FILE" ] || die "$SHAPES_FILE cannot be read"
fi

if [ -z "$H" ]; then
  if [ "$DRY" = 1 ]; then
    H=/tmp/cursio-computers-real-local.DRY
  else
    H=$(mktemp -d /tmp/cursio-computers-real-local.XXXXXX) || die "cannot make a folder in /tmp"
  fi
fi
case "$H" in
  / | "$HOME" | "$HOME"/ | "$HOME"/.cursio* | "$HOME"/.config* | "$HOME"/Library* | "$HOME"/.ssh*)
    die "$H is the real home or a place in it: give a throwaway folder" ;;
esac
case "$H" in *[!A-Za-z0-9._/@-]*) die "the throwaway folder may have only letters, digits and . _ / @ - : $H" ;; esac

LIMIT=90
SLOW=300
OUT=$H/out.stdout
ERR=$H/out.stderr
COPY=$H/copy/cursio
STDIN_FROM=/dev/null
if [ "$DRY" = 1 ]; then
  OUT=/dev/null
  ERR=/dev/null
fi
RC=0
N=0
M=0
T0=0
FAR=""      # the folder made on the Computer (empty until it is)
DOTMADE=0   # 1 when ~/.cursio there did not exist and the update may have made it, so that this script may take it away
CLEANED=0

# ---- the small tools ------------------------------------------------------------------------------------------------------------

now() { perl -MTime::HiRes=time -e 'printf "%.3f", time'; }

# run LIMIT COMMAND...: the command with at most LIMIT seconds, its standard output in $OUT, its standard error in $ERR, its end in $RC
# (142: the time ran out), its input from $STDIN_FROM. With --dry it is only printed.
run() {
  local limit=$1
  shift
  if [ "$DRY" = 1 ]; then
    printf '    +'
    printf ' %q' "$@"
    printf '\n'
    RC=0
    return 0
  fi
  perl -e 'alarm shift @ARGV; exec @ARGV; exit 127' "$limit" "$@" >"$OUT" 2>"$ERR" <"$STDIN_FROM"
  RC=$?
}

# cursio ARGS...: the Cursio that is tried, here, in the throwaway home. (--dry says `cursio` and `cursio-copy`, and says once what they are.)
cursio() {
  if [ "$DRY" = 1 ]; then
    printf '    + cursio'
    printf ' %q' "$@"
    printf '\n'
    RC=0
    return 0
  fi
  run "$LIMIT" env HOME="$H/home" CURSIO_HOME="$H/data" CURSIO_CONFIG="$H/config.toml" "$BIN" "$@"
}
# cursio_copy ARGS...: the same with the COPY of it, for the update (which sends the program that runs it).
cursio_copy() {
  if [ "$DRY" = 1 ]; then
    printf '    + cursio-copy'
    printf ' %q' "$@"
    printf '\n'
    RC=0
    return 0
  fi
  run "$SLOW" env HOME="$H/home" CURSIO_HOME="$H/data" CURSIO_CONFIG="$H/config.toml" "$COPY" "$@"
}

SSH_OPTIONS="-o BatchMode=yes -o ConnectTimeout=10"

# far SCRIPT: a few lines of sh on the Computer, sent to `sh -s` on its input, so that the login shell there does not matter.
far() {
  if [ "$DRY" = 1 ]; then
    printf '    + ssh %s sh -s <<EOF\n%s\nEOF\n' "$DEST" "$1"
    RC=0
    return 0
  fi
  printf '%s\n' "$1" >"$H/far.sh"
  STDIN_FROM=$H/far.sh
  # shellcheck disable=SC2086
  run "$LIMIT" ssh $SSH_OPTIONS "$DEST" sh -s
  STDIN_FROM=/dev/null
}

# far_put FILE COMMAND: the file, as the input of COMMAND on the Computer (a copy of a program, a wrapper).
far_put() {
  if [ "$DRY" = 1 ]; then
    printf '    + ssh %s "%s" < %s\n' "$DEST" "$2" "$1"
    RC=0
    return 0
  fi
  STDIN_FROM=$1
  # shellcheck disable=SC2086
  run "$SLOW" ssh $SSH_OPTIONS "$DEST" "$2"
  STDIN_FROM=/dev/null
}

# brief TEXT: the first line of a text, cut short, or `nothing`.
brief() {
  if [ -z "$1" ]; then
    printf 'nothing'
  else
    printf '%s' "$1" | awk 'NR == 1 { print substr($0, 1, 90); exit }'
  fi
}

begin() { T0=$(now); }

# end_check STATUS WHAT [DETAIL]: the line of one check.
end_check() {
  local status=$1 what=$2 detail=${3:-} t1 secs
  t1=$(now)
  secs=$(perl -e 'printf "%.1f", $ARGV[1] - $ARGV[0]' "$T0" "$t1")
  N=$((N + 1))
  if [ "$status" = FAIL ]; then M=$((M + 1)); fi
  if [ "$DRY" = 1 ]; then
    status=dry
    secs=0.0
  fi
  printf '%-4s %6ss  %s' "$status" "$secs" "$what"
  if [ -n "$detail" ]; then printf '  (%s)' "$detail"; fi
  printf '\n'
}

# verdict WHAT CODE PATTERN: what the last run did. CODE is how it must end: a number, `nonzero`, `any`, or `0-or-words` (ended 0, or said
# something). PATTERN is an extended regular expression that what it said (both streams) must match, `!PATTERN` for one that it must not,
# or `-` for none.
verdict() {
  local what=$1 code=$2 pattern=$3 why="" said
  if [ "$DRY" = 1 ]; then
    end_check dry "$what"
    return 0
  fi
  said=$(cat "$OUT" "$ERR" | tr -d '\r')
  if [ "$RC" -eq 142 ]; then
    why="it did not end in $LIMIT seconds"
  else
    case "$code" in
      any) ;;
      nonzero) [ "$RC" -ne 0 ] || why="it ended 0" ;;
      0-or-words) [ "$RC" -eq 0 ] || [ -n "$said" ] || why="it ended $RC and said nothing" ;;
      *) [ "$RC" -eq "$code" ] || why="it ended $RC, not $code, and said \"$(brief "$said")\"" ;;
    esac
  fi
  if [ -z "$why" ] && [ "$pattern" != "-" ]; then
    case "$pattern" in
      '!'*)
        if printf '%s\n' "$said" | grep -Eq -- "${pattern#!}"; then why="it said \"$(brief "$said")\", which it must not (/${pattern#!}/)"; fi
        ;;
      *)
        if ! printf '%s\n' "$said" | grep -Eq -- "$pattern"; then why="it said \"$(brief "$said")\", and not /$pattern/"; fi
        ;;
    esac
  fi
  if [ -n "$why" ]; then
    end_check FAIL "$what" "$why"
  else
    # What it said that the pattern wanted, or its first line.
    local shown=$said
    case "$pattern" in
      '-' | '!'*) ;;
      *) shown=$(printf '%s\n' "$said" | grep -E -m 1 -- "$pattern") ;;
    esac
    end_check ok "$what" "ended $RC, \"$(brief "$shown")\""
  fi
}

# json_ok: whether the last output is one JSON document (when python3 is there to say; else it is taken for one).
json_ok() { command -v python3 >/dev/null 2>&1 || return 0; python3 -c 'import json, sys; json.load(sys.stdin)' <"$OUT" 2>/dev/null; }

# valid_far PATH: whether it is a folder that `mktemp -d /tmp/cursio-computers-real.XXXXXX` made: nothing else is ever walked and taken away.
valid_far() {
  case "$1" in /tmp/cursio-computers-real.?*) ;; *) return 1 ;; esac
  case "${1#/tmp/cursio-computers-real.}" in *[!A-Za-z0-9]*) return 1 ;; esac
  return 0
}

# What walks a folder that this script made on the Computer: every file or link by name, every folder by rmdir, each path said. It is sent
# with the path to walk, which is only ever the folder from mktemp or ~/.cursio after the update made it.
read -r -d '' FAR_SWEEP <<'EOF'
sweep() {
  for e in "$1"/* "$1"/.[!.]* "$1"/..?*; do
    if [ -d "$e" ] && [ ! -L "$e" ]; then
      sweep "$e"
    elif [ -e "$e" ] || [ -L "$e" ]; then
      echo "rm $e"
      rm -f -- "$e"
    fi
  done
  echo "rmdir $1"
  rmdir -- "$1"
}
EOF

# The failing shapes: each is typed as it would be after `cursio`, and gets `--machine NAME`. They fail before they write anything
# (a name that does not exist, an option that is not one, a path that is not there), so that none can change a thing even in the folder
# that the wrapper gives them. A shape that does not fail on this Computer is `skip`, not a fault.
builtin_shapes() {
  cat <<'EOF'
hooks install nonesuch
hooks frobnicate
doctor --bogus
doctor extra words
checkpoint undo
checkpoint save --scope bogus
checkpoint list --root /nonexistent
checkpoint diff nonesuch
git status
git frobnicate
git --root /nonexistent status
git diff --bogus
git commit
git switch nonesuch
project read /nonexistent --pane 1
project root --pane 99
project files --find '' --pane 1
project thread --pane 1
project frobnicate --pane 1
project files --limit x --pane 1
worktree list
worktree remove nonesuch
worktree new
worktree frobnicate
schedule run nonesuch
schedule history nonesuch
schedule check 'every nonesuch'
schedule enable
plugin enable nonesuch
plugin logs nonesuch -n x
plugin frobnicate
plugin doctor nonesuch
sessions --product nonesuch
sessions --all --bogus
account use nonesuch
account add
account rotate nonesuch
account status --bogus
omp-config get nonesuch
omp-config set nonesuch 1
omp-config frobnicate
omp-config reset
omp-config list --profile /nonexistent
ps --bogus
read 99999
send 99999 hello
keys 99999 enter
wait 99999 --timeout 1
close 99999
name 99999 something
answer 99999
restart 99999
tab close 99999
tab go 99999
agent stop 99999
agent explain 99999
spawn --cwd /nonexistent/nowhere
machine update nonesuch
EOF
}

# ---- the check -------------------------------------------------------------------------------------------------------------------

# The end of it, run once: the server there, and then everything made there, named.
cleanup() {
  if [ "$CLEANED" = 1 ]; then return 0; fi
  CLEANED=1
  local made
  if [ -n "$FAR" ]; then
    if ! valid_far "$FAR"; then
      printf 'skip         0.0s  cleanup: %s is not a folder this script made, and is left\n' "$FAR"
      return 0
    fi
    begin
    far "[ -x '$FAR/cursio' ] && '$FAR/cursio' --kill-server; $FAR_SWEEP
sweep '$FAR'
[ -e '$FAR' ] && echo 'left behind' || echo 'gone'"
    made=$(grep -E '^(rm|rmdir) ' "$OUT" 2>/dev/null | sed 's/^/        /')
    [ -z "$made" ] || printf '%s\n' "$made"
    verdict "cleanup: what was made on $NAME is taken away (every file by name, every folder by rmdir)" 0 '^gone$'
  fi
  if [ "$DOTMADE" = 1 ]; then
    begin
    far "$FAR_SWEEP
if [ -d \"\$HOME/.cursio\" ]; then sweep \"\$HOME/.cursio\"; fi
[ -e \"\$HOME/.cursio\" ] && echo 'left behind' || echo 'gone'"
    made=$(grep -E '^(rm|rmdir) ' "$OUT" 2>/dev/null | sed 's/^/        /')
    [ -z "$made" ] || printf '%s\n' "$made"
    verdict "cleanup: ~/.cursio, which the update made on $NAME, is taken away" 0 '^gone$'
  fi
}

finish() {
  cleanup
  if [ "$DRY" = 0 ]; then printf '     (on this computer %s is left as it is: nothing in it is the real home; take it away when done)\n' "$H"; fi
  printf '%d checks, %d failed\n' "$N" "$M"
  [ "$M" -eq 0 ]
}
trap 'cleanup; printf "%d checks, %d failed (stopped)\n" "$N" "$M"; exit 130' INT TERM HUP
# Whatever else ends it (a command that is not there, a mistake of this file), what was made there is still taken away.
trap cleanup EXIT

printf 'computers_real: %s (ssh to %s), binary %s, throwaway home %s%s\n' "$NAME" "$DEST" "$BIN" "$H" "$([ "$DRY" = 1 ] && printf ', DRY')"

# 1. here
begin
if [ "$DRY" = 0 ]; then
  mkdir -p "$H/home" "$H/data" "$H/copy" && cp "$BIN" "$COPY" && chmod 755 "$COPY"
  RC=$?
else
  RC=0
fi
if [ "$RC" -eq 0 ]; then
  end_check ok "here: $H holds the state of this check (home/, data/, copy/cursio, config.toml, out.*, far.sh, wrapper.sh)"
else
  end_check FAIL "here: the throwaway home could not be made at $H"
  finish
  exit $?
fi

# 2. the Computer is reached, and a folder is made on it
begin
far 'uname -sm; hostname'
verdict "$NAME: ssh reaches it without asking (uname, hostname)" 0 '.'
if [ "$DRY" = 0 ] && [ "$RC" -ne 0 ]; then
  finish
  exit $?
fi
begin
far 'mktemp -d /tmp/cursio-computers-real.XXXXXX'
if [ "$DRY" = 1 ]; then
  FAR=/tmp/cursio-computers-real.XXXXXX
  verdict "$NAME: a folder is made there" 0 '.'
else
  FAR=$(tail -n 1 "$OUT" | tr -d '\r')
  valid_far "$FAR" || FAR=""
  if [ -z "$FAR" ] || [ "$RC" -ne 0 ]; then
    end_check FAIL "$NAME: a folder is made there" "mktemp said \"$(brief "$(cat "$OUT" "$ERR")")\""
    finish
    exit $?
  fi
  end_check ok "$NAME: a folder is made there" "$FAR"
fi

begin
far "mkdir '$FAR/work' '$FAR/fake_home' && echo made"
verdict "$NAME: $FAR/work and $FAR/fake_home are made" 0 'made'

# 3. the program and the wrapper
begin
far_put "$BIN" "cat > '$FAR/cursio.bin' && chmod 755 '$FAR/cursio.bin'"
verdict "$NAME: the copy of the program is put there ($FAR/cursio.bin)" 0 '-'

WRAPPER=$(
  cat <<EOF
#!/bin/sh
cd "$FAR/work" || exit 1
exec env HOME="$FAR/fake_home" CURSIO_HOME="$FAR/home" CURSIO_CONFIG=/dev/null "$FAR/cursio.bin" "\$@"
EOF
)
if [ "$DRY" = 0 ]; then
  printf '%s\n' "$WRAPPER" >"$H/wrapper.sh"
else
  printf '    + the wrapper, as it would be written (%s/wrapper.sh):\n' "$H"
  printf '%s\n' "$WRAPPER" | sed 's/^/        /'
fi
begin
far_put "$H/wrapper.sh" "cat > '$FAR/cursio' && chmod 755 '$FAR/cursio'"
verdict "$NAME: the wrapper that runs it in its own folder and home is put there ($FAR/cursio)" 0 '-'

begin
far "'$FAR/cursio' --build"
BUILD_THERE=$(cat "$OUT" 2>/dev/null | tail -n 1)
if [ "$DRY" = 0 ]; then
  cursio --build
  BUILD_HERE=$(tail -n 1 "$OUT")
  if [ -n "$BUILD_HERE" ] && [ "$BUILD_HERE" = "$BUILD_THERE" ]; then
    end_check ok "$NAME: the program there is the build that is tried" "$BUILD_HERE"
  else
    end_check FAIL "$NAME: the program there is the build that is tried" "here \"$BUILD_HERE\", there \"$BUILD_THERE\" (a kind of computer that the program does not run on?)"
  fi
else
  end_check dry "$NAME: the program there is the build that is tried"
fi

CONFIG=$(
  cat <<EOF
[[machine]]
name = "$NAME"
host = "$DEST"
command = "$FAR/cursio"

[[machine]]
name = "$NAME-plain"
host = "$DEST"

[[machine]]
name = "nocursio"
host = "$DEST"
command = "$FAR/there-is-no-cursio-here"

[[machine]]
name = "nohost"
host = "no-such-host.invalid"

[[machine]]
name = "silent"
host = "192.0.2.1"
ssh_args = ["-o", "ConnectTimeout=4"]
EOF
)
if [ "$DRY" = 0 ]; then
  printf '%s\n' "$CONFIG" >"$H/config.toml"
else
  printf '    + the config, as it would be written (%s/config.toml):\n' "$H"
  printf '%s\n' "$CONFIG" | sed 's/^/        /'
  printf '    + each `cursio` below is: env HOME=%s/home CURSIO_HOME=%s/data CURSIO_CONFIG=%s/config.toml BINARY ARGS\n' "$H" "$H" "$H"
  printf '    + and each `cursio-copy`: the same, with the copy of BINARY (%s/copy/cursio) in its place\n' "$H"
fi

# 4. the read-only commands
begin
cursio doctor --machines
verdict "doctor --machines says the Computer is reached, and says each failing one" any "machine $NAME.*reached, and Cursio answers there"
begin
verdict "doctor --machines names nocursio, nohost and silent in words of their own" any 'machine nocursio'
for failing in nohost silent; do
  begin
  verdict "doctor --machines has a line for $failing" any "machine $failing"
done
for words in "hooks look" "schedule list"; do
  begin
  # shellcheck disable=SC2086
  cursio $words --machine "$NAME"
  verdict "$words --machine $NAME" 0-or-words -
done
for words in "sessions --json" "plugin list --json"; do
  begin
  # shellcheck disable=SC2086
  cursio $words --machine "$NAME"
  if [ "$DRY" = 1 ] || json_ok; then
    verdict "$words --machine $NAME (one JSON document)" 0 -
  else
    end_check FAIL "$words --machine $NAME (one JSON document)" "what it printed is not JSON: \"$(brief "$(cat "$OUT")")\""
  fi
done

# 5. what was found wrong on 2026-10-29 (F7, F9)
begin
cursio schedule list --machine nocursio
verdict "F7: a Computer with no Cursio at its command says so, in its name" nonzero 'nocursio: Cursio is not installed on that computer'
begin
cursio project root --machine "$NAME"
verdict "F9: project root with no pane asks for a pane, and ends 2" 2 'named by its pane'

# 6. the failing shapes: none may be silent (F6)
SHAPES=0
SILENT=0
while IFS= read -r shape; do
  case "$shape" in '' | '#'*) continue ;; esac
  case "$shape" in *';'* | *'|'* | *'&'* | *'`'* | *'$('* | *'>'* | *'<'*) end_check FAIL "shape: $shape" "a shape is words and quotes only"; continue ;; esac
  begin
  # The shape's own quotes are read by the shell, as they would be typed.
  eval "set -- $shape"
  SHAPES=$((SHAPES + 1))
  cursio "$@" --machine "$NAME"
  if [ "$DRY" = 1 ]; then
    end_check dry "shape: $shape"
  elif [ "$RC" -eq 142 ]; then
    end_check FAIL "shape: $shape" "it did not end in $LIMIT seconds"
  elif [ "$RC" -eq 0 ]; then
    end_check skip "shape: $shape" "it did not fail here (ended 0)"
  elif [ ! -s "$OUT" ] && [ ! -s "$ERR" ]; then
    SILENT=$((SILENT + 1))
    end_check FAIL "shape: $shape" "SILENT: it ended $RC and said nothing"
  else
    end_check ok "shape: $shape" "ended $RC, \"$(brief "$(cat "$ERR" "$OUT")")\""
  fi
done < <(builtin_shapes; if [ -n "$SHAPES_FILE" ]; then cat "$SHAPES_FILE"; fi)
printf '     %d shapes, %d silent\n' "$SHAPES" "$SILENT"

# 7. the pane round, with a plain sh
begin
cursio spawn --run sh --name computers-real --machine "$NAME"
verdict "pane: spawn --run sh starts a pane there (and a session server, in $FAR/home)" 0 '[0-9]+'
PANE=""
if [ "$DRY" = 1 ]; then
  PANE=0
else
  PANE=$(head -n 1 "$OUT" | tr -dc '0-9')
fi
if [ -n "$PANE" ]; then
  begin
  cursio ps --machine "$NAME"
  verdict "pane: ps lists pane $PANE" 0 "$PANE"
  begin
  cursio send "$PANE" 'echo typed-over-ssh-$((40+2))' --machine "$NAME"
  verdict "pane: send types a line into pane $PANE" 0 -
  begin
  seen=0
  for _ in 1 2 3 4 5 6; do
    cursio read "$PANE" -n 20 --machine "$NAME"
    if grep -q 'typed-over-ssh-42' "$OUT" 2>/dev/null; then seen=1; break; fi
    [ "$DRY" = 1 ] && break
    sleep 1
  done
  if [ "$DRY" = 1 ]; then
    end_check dry "pane: read shows that the line RAN there (typed-over-ssh-42)"
  elif [ "$seen" = 1 ]; then
    end_check ok "pane: read shows that the line RAN there (typed-over-ssh-42)"
  else
    end_check FAIL "pane: read shows that the line RAN there (typed-over-ssh-42)" "the pane showed \"$(brief "$(cat "$OUT" "$ERR")")\""
  fi
  begin
  cursio wait "$PANE" --timeout 3 --machine "$NAME"
  verdict "F10: wait on a plain shell says there is no agent, and ends 124" 124 'no agent to wait for'
  begin
  cursio close "$PANE" --machine "$NAME"
  verdict "pane: close ends pane $PANE" 0 -
  begin
  cursio ps --machine "$NAME"
  verdict "pane: ps no longer lists pane $PANE" any "!(^|[^0-9])$PANE([^0-9]|\$)"
else
  begin
  end_check skip "pane: ps, send, read, wait and close need the pane that spawn did not make"
fi
begin
far "'$FAR/cursio' --kill-server"
verdict "pane: the session server there is told to end (its own program: --kill-server has no --machine)" 0 'told to end'

# 8. machine update, with a COPY of the program
begin
far 'if [ -e "$HOME/.cursio" ]; then echo exists; else echo absent; fi'
if [ "$DRY" = 1 ]; then
  UPDATE_PLACE=absent
else
  UPDATE_PLACE=$(tail -n 1 "$OUT" | tr -d '\r')
fi
if [ "$UPDATE_PLACE" = absent ]; then
  end_check ok "update: ~/.cursio does not exist on $NAME, so the update may put its build there and take it away again"
  DOTMADE=1
  begin
  cursio_copy machine update "$NAME-plain" --json
  verdict "update: a copy of the program sends its build to $NAME-plain (~/.cursio/bin)" 0 '"sent": *true'
  begin
  cursio_copy machine update "$NAME-plain" --json
  verdict "update: again, nothing is sent: it is up to date" 0 '"up_to_date": *true'
  begin
  far '"$HOME/.cursio/bin/current" --build'
  THERE_NOW=$(tail -n 1 "$OUT" | tr -d '\r')
  if [ "$DRY" = 1 ]; then
    end_check dry "update: what runs there is the build that was sent"
  elif [ -n "$THERE_NOW" ] && [ "$THERE_NOW" = "${BUILD_HERE:-}" ]; then
    end_check ok "update: what runs there is the build that was sent" "$THERE_NOW"
  else
    end_check FAIL "update: what runs there is the build that was sent" "there \"$THERE_NOW\", here \"${BUILD_HERE:-}\""
  fi
  begin
  cursio_copy machine update "$NAME" --json
  verdict "F8: a Computer with a command of its own is told the update did not change it, and the command ends 1" 1 'did not change it'
else
  begin
  end_check skip "update: ~/.cursio EXISTS on $NAME (its real home): not touched, so the update is not tried there; try it on a Computer that has none"
  begin
  cursio_copy machine update "$NAME" --json
  verdict "F8: a Computer with a command of its own is told the update did not change it, and the command ends 1 (asks nothing of it)" 1 'did not change it'
fi

finish
exit $?
