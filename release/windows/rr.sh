#!/bin/bash
# rr.sh: runs scripts of the e2e suite on the Windows PC, from Git Bash, each in a throwaway home, and brings back what they made.
#
# WRITTEN, NOT RUN: `bash -n` has parsed it and the dry run (-n) has printed its plan; nobody has started it for real (fix181 t5, from the files on the PC and docs/scripts.md);
# the suite of e2e scripts itself is not on the PC. The first person who runs it, with -n and then on one script, mends this text.
#
#   release/windows/rr.sh [-b BINARY] [-o OUTDIR] [-t SECONDS] [-k] [-K] [-n] SCRIPT [SCRIPT ...]
#
#   -b BINARY   the offscreen build, cursio.exe (else $OFF, else target/release/cursio.exe under the repository)
#   -o OUTDIR   where the results go (else $RR_OUT, else rr-out under the current folder); one folder for each script
#   -t SECONDS  how long a script may run before it is ended (default 300)
#   -k          keep the throwaway folder of each script (it is taken away when the script ends, as a rule)
#   -K          end the cursio.exe processes that appeared while a script ran and are still there when it is over (they are only told, as a rule)
#   -n          say what would be done and do nothing: no folder is made, nothing is started
#
# What a script gets, and nothing else:
#
# - A throwaway folder `$S` of its own, under $RR_ROOT (else $TEMP/rr), with `home`, `home/.config`, `home/AppData/Roaming`,
#   `home/AppData/Local`, `temp`, `data`, `bin` and `work`. HOME, USERPROFILE, APPDATA, LOCALAPPDATA, TEMP, TMP, XDG_CONFIG_HOME,
#   CURSIO_HOME and CURSIO_CONFIG point into it, so that nothing of the person's is read or written (docs/scripts.md: "give a script a home of
#   its own"). The script is run from `$S/work`. `OFF` is the binary, `S` the folder, `OUT` the folder the results are copied to.
# - The environment is built from nothing: the few variables that Windows itself needs to start a program (SystemRoot, COMSPEC, PATHEXT ...) and
#   those above, CURSIO_PATH_ONLY=1, CURSIO_PERSIST=1 and CURSIO_THEME=dark (docs/scripts.md). Every other variable is left behind, so no
#   key or token of the person's reaches the app, and none is ever printed. RR_SHELL, when it is set, is given as SHELL (the recipe of
#   docs/scripts.md has SHELL=/bin/sh; the app on Windows chooses PowerShell, Windows PowerShell or cmd by itself, see src/os_shell.rs).
# - A PATH of `$S/bin`, then Git's own tools (/usr/bin, for sh, grep, sed, awk, mktemp ...) and Windows' own folders. In `$S/bin` are stand-ins named
#   after the agents (claude, codex, omp, pi, opencode, cursor, cursor-agent, gemini, grok, dsh), each as `NAME.cmd` (what the app finds through
#   PATHEXT) and as a plain `NAME` shell script (what Git Bash finds); they say `stand-in NAME` with the arguments and exit 0. No real agent is
#   on the PATH, and the script is never started if one of the names finds anything outside `$S/bin`.
# - The script ends by the time it is given (`timeout`), and the session server it may have left is asked to end with
#   `cursio.exe --kill-server` under the same CURSIO_HOME.
#
# What comes back, in OUTDIR/NAME/: every .png, .txt, .log, .script, .json and .tsv that the script left under `$S` (not under home, data or bin),
# in the same places; the logs of the app under `$S/data`; `run.log` (what the script printed) and `exit` (its exit code). OUTDIR/summary.tsv has a
# row for each script: script, exit code, seconds, pictures, texts, processes left. The exit code of rr.sh is the number of scripts that failed.
#
# Not here, on purpose: the person's real home, any agent, any network. A script of the suite that writes `/tmp/x.png` in a file of steps (docs/scripts.md
# does) names a place that Git Bash and the app do not share: MSYS turns a path into a Windows one in an argument or a variable, never in the
# text of a file. Such a script has to write `$(cygpath -m "$S")/x.png`, and README.md says so.
#
# bash 3.2 is enough. Git Bash gives `cygpath`, `mktemp`, `timeout` and `tasklist`; elsewhere (to try the script on a Mac) `cygpath` and `tasklist` are
# not needed: the folders are then given as they are.

set -u

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)

die() {
  echo "rr.sh: $*" >&2
  exit 2
}

binary=${OFF:-}
out=${RR_OUT:-$PWD/rr-out}
limit=300
keep=0
kill_left=0
dry=0
while getopts "b:o:t:kKn" opt; do
  case "$opt" in
    b) binary=$OPTARG ;;
    o) out=$OPTARG ;;
    t) limit=$OPTARG ;;
    k) keep=1 ;;
    K) kill_left=1 ;;
    n) dry=1 ;;
    *) die "usage: rr.sh [-b BINARY] [-o OUTDIR] [-t SECONDS] [-k] [-K] [-n] SCRIPT [SCRIPT ...]" ;;
  esac
done
shift $((OPTIND - 1))
[ $# -gt 0 ] || die "usage: rr.sh [-b BINARY] [-o OUTDIR] [-t SECONDS] [-k] [-K] [-n] SCRIPT [SCRIPT ...]"
case "$limit" in
  '' | *[!0-9]*) die "-t wants a whole number of seconds, not '$limit'" ;;
esac

[ -n "$binary" ] || binary=$root/target/release/cursio.exe
if [ ! -f "$binary" ] && [ -f "$binary.exe" ]; then binary=$binary.exe; fi
for script in "$@"; do
  [ -f "$script" ] || die "there is no script at $script"
done
if [ "$dry" = 0 ]; then
  [ -f "$binary" ] || die "there is no binary at $binary: build it (cargo build --locked --release --features offscreen) or say where it is with -b or OFF"
fi

# A path as the program that is started wants it: Windows' own form under Git Bash (cygpath), as it is anywhere else.
winpath() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}
mixed() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}
absolute() {
  case "$1" in
    /* | [A-Za-z]:*) printf '%s\n' "$1" ;;
    *) printf '%s\n' "$PWD/$1" ;;
  esac
}

binary=$(absolute "$binary")
out=$(absolute "$out")
base=${RR_ROOT:-${TEMP:-${TMPDIR:-/tmp}}/rr}
# Git Bash gives TEMP in Windows' form (C:\...): the folders below are made and taken away in the form that Git Bash's own tools use.
if command -v cygpath >/dev/null 2>&1; then base=$(cygpath -u "$base"); fi
agents="claude codex omp pi opencode cursor cursor-agent gemini grok dsh"

# What Windows itself needs to start a program, copied by name when it is set. Nothing else of the person's environment goes on.
carried="SystemRoot SYSTEMROOT SystemDrive windir COMSPEC PATHEXT NUMBER_OF_PROCESSORS PROCESSOR_ARCHITECTURE OS LANG"

if [ "$dry" = 1 ]; then
  echo "rr.sh: a dry run (-n): nothing is made and nothing is started"
  echo "rr.sh: binary      $binary"
  echo "rr.sh: results     $out"
  echo "rr.sh: folders     $base/NAME.XXXXXX, one for each script, taken away at the end$([ "$keep" = 1 ] && echo ' (no: -k keeps them)')"
  echo "rr.sh: time limit  $limit s for each script"
  echo "rr.sh: environment built from nothing: $carried, then HOME USERPROFILE APPDATA LOCALAPPDATA TEMP TMP XDG_CONFIG_HOME CURSIO_HOME CURSIO_CONFIG"
  echo "rr.sh:             CURSIO_PATH_ONLY=1 CURSIO_PERSIST=1 CURSIO_THEME=dark PATH OFF S OUT$([ -n "${RR_SHELL:-}" ] && echo ' SHELL')"
  echo "rr.sh: stand-ins   $agents (NAME.cmd and NAME, in the folder's bin)"
  for script in "$@"; do echo "rr.sh: script      $script"; done
  exit 0
fi

mkdir -p "$out" "$base" || die "cannot make $out or $base"
base=$(cd "$base" && pwd)  # the form that mktemp gives back, so that the folder is known again when it is taken away
printf 'script\texit\tseconds\tpictures\ttexts\tleft\n' >"$out/summary.tsv"

# The cursio.exe processes there are, one process number to a line (nothing when there is no tasklist).
processes() {
  command -v tasklist >/dev/null 2>&1 || return 0
  tasklist //FI "IMAGENAME eq $(basename "$binary")" //FO CSV //NH 2>/dev/null | sed -n 's/^"[^"]*","\([0-9]*\)".*/\1/p' | sort
}

# The stand-ins: a program of the name in `bin` that says what it is and ends, never an agent.
make_stand_ins() {
  local bin=$1 name
  for name in $agents; do
    printf '@echo off\r\necho stand-in %s %%*\r\nexit /b 0\r\n' "$name" >"$bin/$name.cmd"
    printf '#!/bin/sh\necho "stand-in %s $*"\nexit 0\n' "$name" >"$bin/$name"
    chmod +x "$bin/$name" 2>/dev/null
  done
}

failed=0
for script in "$@"; do
  name=$(basename "$script" .sh)
  S=$(mktemp -d "$base/$name.XXXXXX") || die "cannot make a folder under $base"
  mkdir -p "$S/home/.config" "$S/home/AppData/Roaming" "$S/home/AppData/Local" "$S/temp" "$S/data" "$S/bin" "$S/work" "$out/$name"
  : >"$S/config.toml"
  make_stand_ins "$S/bin"

  if command -v cygpath >/dev/null 2>&1; then
    system=$(cygpath -u "${SystemRoot:-${SYSTEMROOT:-C:\\Windows}}")
    path="$S/bin:/usr/bin:/bin:$system/System32:$system"
  else
    path="$S/bin:/usr/bin:/bin"
  fi

  # No agent but the stand-ins: each name must be found in bin, or nowhere.
  for agent in $agents; do
    found=$(PATH=$path command -v "$agent" 2>/dev/null || true)
    case "$found" in
      '' | "$S/bin/"*) ;;
      *) die "$agent is found at $found, outside the stand-ins: the script is not started" ;;
    esac
  done

  vars=()
  for var in $carried; do
    [ -z "${!var:-}" ] || vars+=("$var=${!var}")
  done
  vars+=(
    "HOME=$(winpath "$S/home")"
    "USERPROFILE=$(winpath "$S/home")"
    "APPDATA=$(winpath "$S/home/AppData/Roaming")"
    "LOCALAPPDATA=$(winpath "$S/home/AppData/Local")"
    "TEMP=$(winpath "$S/temp")"
    "TMP=$(winpath "$S/temp")"
    "XDG_CONFIG_HOME=$(winpath "$S/home/.config")"
    "CURSIO_HOME=$(winpath "$S/data")"
    "CURSIO_CONFIG=$(winpath "$S/config.toml")"
    "CURSIO_PATH_ONLY=1"
    "CURSIO_PERSIST=1"
    "CURSIO_THEME=dark"
    "PATH=$path"
    "OFF=$binary"
    "S=$(mixed "$S")"
    "OUT=$(mixed "$out/$name")"
  )
  [ -z "${RR_SHELL:-}" ] || vars+=("SHELL=$RR_SHELL")

  before=$(processes)
  started=$SECONDS
  (cd "$S/work" && env -i "${vars[@]}" timeout "$limit" bash "$(absolute "$script")") >"$out/$name/run.log" 2>&1
  code=$?
  seconds=$((SECONDS - started))

  # The session server a script leaves is asked to end, in the same home; then what appeared and stayed is counted.
  (cd "$S/work" && env -i "${vars[@]}" timeout 30 "$binary" --kill-server) >>"$out/$name/run.log" 2>&1 || true
  left=0
  for pid in $(processes); do
    if ! printf '%s\n' "$before" | grep -qx "$pid"; then
      left=$((left + 1))
      if [ "$kill_left" = 1 ]; then taskkill //F //T //PID "$pid" >/dev/null 2>&1 || true; fi
    fi
  done

  # What the script made comes back, where it was; so do the logs of the app.
  (
    cd "$S" || exit 0
    find . -type f \( -name '*.png' -o -name '*.txt' -o -name '*.log' -o -name '*.script' -o -name '*.json' -o -name '*.tsv' \) \
      ! -path './home/*' ! -path './data/*' ! -path './bin/*' | while IFS= read -r file; do
      mkdir -p "$out/$name/$(dirname "$file")" && cp "$file" "$out/$name/$file"
    done
    find ./data -type f -name '*.log' 2>/dev/null | while IFS= read -r file; do
      mkdir -p "$out/$name/$(dirname "$file")" && cp "$file" "$out/$name/$file"
    done
  )
  echo "$code" >"$out/$name/exit"
  pictures=$(find "$out/$name" -type f -name '*.png' | wc -l | tr -d ' ')
  texts=$(find "$out/$name" -type f -name '*.txt' | wc -l | tr -d ' ')
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$script" "$code" "$seconds" "$pictures" "$texts" "$left" >>"$out/summary.tsv"
  echo "rr.sh: $script: exit $code in $seconds s, $pictures pictures, $texts texts, $left process(es) left"
  [ "$code" = 0 ] || failed=$((failed + 1))

  if [ "$keep" = 0 ]; then
    case "$S" in
      "$base"/?*) rm -rf "$S" ;;
    esac
  fi
done

echo "rr.sh: $# script(s), $failed failed; results in $out (summary.tsv)"
[ "$failed" -le 100 ] || failed=100  # an exit code is a byte
exit "$failed"
