#!/bin/sh
# usage: launch.sh APP [--ttl SECONDS]
#
# Starts one built fixture app (the path build.sh printed) and prints its process number and its window number on one line, once its window is up. Only on a
# Mac marked as an isolated test Mac (lib.sh). The program quits by itself after the time (300 s when it is not said); stop.sh ends the ones this script
# started and no other. Each launch is a new process, so a second one is a new window, as a fresh build of a real app is.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
[ $# -ge 1 ] || attended_die "usage: launch.sh APP [--ttl SECONDS]"
app=$1
shift
ttl=300
if [ "${1:-}" = "--ttl" ]; then
    ttl=${2:?--ttl needs a number of seconds}
fi
attended_isolated
exe="$app/Contents/MacOS/$ATTENDED_APP"
[ -x "$exe" ] || attended_die "$app is not a built fixture app"
state=$(attended_state)
ready="$state/ready.$$"
rm -f "$ready"
"$exe" --ttl "$ttl" --ready-file "$ready" > /dev/null 2>&1 &
pid=$!
echo "$pid" >> "$state/pids"
waited=0
while [ ! -s "$ready" ]; do
    waited=$((waited + 1))
    if [ "$waited" -gt 100 ] || ! kill -0 "$pid" 2> /dev/null; then
        kill "$pid" 2> /dev/null || true
        attended_die "the fixture did not show its window"
    fi
    sleep 0.2
done
cat "$ready"
rm -f "$ready"
