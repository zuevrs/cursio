#!/bin/sh
# usage: stop.sh
#
# Ends the fixture apps that launch.sh started, and nothing else: each process number it wrote down is ended only while the program of that number is still
# the fixture (a number that was given to another program since is left alone).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
state=$(attended_state)
[ -f "$state/pids" ] || exit 0
while read -r pid; do
    case "$(ps -o comm= -p "$pid" 2> /dev/null)" in
        *"$ATTENDED_APP") kill "$pid" 2> /dev/null || true ;;
    esac
done < "$state/pids"
rm -f "$state/pids"
