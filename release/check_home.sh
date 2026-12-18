#!/bin/sh
# Looks in the programs of a built app for the home folder of the account that built them, and fails when one names it (b1910).
#
#   release/check_home.sh target/Cursio.app
#
# A program that cargo links carries the path of every library file it was built from, and those paths begin with the build account's home
# folder: a panic in a library prints /Users/NAME/.cargo/registry/src/..., and an app built without the flag names that folder over a thousand
# times (1,520 in the program of a trial bundle). Two lines of two files keep it out, `--remap-path-prefix` in release.yml and the strip in
# bundle.sh, and no test fails when either is taken out by a later change. docs/RELEASE.md ("What a built program must not carry") has the look
# by hand; this is the same look as a step of the workflow, on the program that is signed and shipped next.
#
# It reads the program inside the app (Contents/MacOS/cursio), every file of Contents/MacOS/speech (the program that recognizes speech, which an
# app that a person builds for themselves may carry, CURSIO_SPEECH_PROGRAM: it is built apart from cargo, so no flag of this repository keeps the
# folder out of it, and the one that is approved names the folder of whoever built it, 24 times) and every file of Contents/Resources/remote (the
# programs for Linux computers; a build made with CURSIO_LINUX=0 has none), as text: `grep -a`, because the `strings` of a Mac skips the symbol
# table. Each mention is counted, also two on one line. The folder looked for is $HOME, which is the build account's when the step runs on the
# machine that built the app, as it does. Exit 0 when no program names it, 1 when one does (an `::error::` line each, with the first paths
# themselves), 2 when it is not told an app or has no folder to look for ($HOME empty or `/`: every program holds a slash).
#
# POSIX sh and the tools macOS has: grep, tr, cut, sort, uniq, head. It writes nothing and never touches the network.
set -u

say() { echo "check_home: $*"; }

app=${1:-}
if [ -z "$app" ] || [ ! -d "$app" ]; then
  echo "check_home: usage: check_home.sh Cursio.app   (a folder; got '$app')" >&2
  exit 2
fi
home=${HOME:-}
case "$home" in
  '' | /)
    echo "check_home: HOME is '$home', so there is no folder to look for" >&2
    exit 2
    ;;
esac

bad=0

# look PROGRAM: counts what PROGRAM says of the folder, and says it when it is not nothing.
look() {
  if [ ! -f "$1" ]; then
    echo "::error::check_home: $1 is not there"
    bad=$((bad + 1))
    return
  fi
  count=$(LC_ALL=C grep -a -o -F -- "$home" "$1" | wc -l | tr -d ' ')
  if [ "$count" = 0 ]; then
    say "$1: clean"
    return
  fi
  bad=$((bad + 1))
  echo "::error::check_home: $1 names the home folder of the account that built it ($home) $count times; docs/RELEASE.md, \"What a built program must not carry\", says what keeps it out"
  # The first paths themselves: the printable runs of the program that hold the folder, the commonest first.
  LC_ALL=C tr -c '[:print:]' '\n' <"$1" | grep -F -- "$home" | cut -c1-160 | sort | uniq -c | sort -rn | head -n 3
}

look "$app/Contents/MacOS/cursio"
# The speech program stands in a folder of its own beside the program of Cursio. The names that begin with a dot are in the list too (the `._` file of a copy), and so is a link that
# leads nowhere: what the pattern did not find is not looked at, and what it found is, so that a file that cannot be read says so and fails the run.
if [ -d "$app/Contents/MacOS/speech" ]; then
  for program in "$app/Contents/MacOS/speech"/* "$app/Contents/MacOS/speech"/.[!.]*; do
    if [ -e "$program" ] || [ -L "$program" ]; then look "$program"; fi
  done
fi
if [ -d "$app/Contents/Resources/remote" ]; then
  for program in "$app/Contents/Resources/remote"/*; do
    [ ! -e "$program" ] || look "$program"
  done
fi

[ "$bad" = 0 ]
