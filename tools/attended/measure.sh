#!/bin/sh
# usage: measure.sh WINDOW [RUNS] [LABEL]
#
# What the first action costs on a real window, with the screen command as it is today: one look (`tree`) and one press, timed together, RUNS times (5 when it
# is not said) on the button LABEL (Delete when it is not said: both builds have it and it is never switched off). It prints one line of JSON: the kind
# (`live-cli`), how many requests, frames and pictures the action took, and the milliseconds of each run with their median. Only on a Mac marked as an isolated
# test Mac (lib.sh).
#
# These are not the numbers of the controller of the boundary: it is not behind this command. The ones of the model behind the controller are those of
# `src/screen/attended_proof/measure.rs`, and the two kinds are reported side by side and never added.
#
# CURSIO names the program to run (the `cursio` of the path when it is not said). WINDOW is the number launch.sh printed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
[ $# -ge 1 ] || attended_die "usage: measure.sh WINDOW [RUNS] [LABEL]"
window=$1
runs=${2:-5}
label=${3:-Delete}
case "$runs" in
    '' | *[!0-9]* | 0) attended_die "RUNS is a number of runs, 1 or more" ;;
esac
attended_isolated
cursio="${CURSIO:-cursio}"
exec python3 - "$cursio" "$window" "$runs" "$label" "$ATTENDED_APP" << 'PY'
import json
import statistics
import subprocess
import sys
import time

cursio, window, runs, label, app = sys.argv[1:6]
runs = int(runs)


def stop(why):
    print("attended: " + why, file=sys.stderr)
    sys.exit(3)


def screen(*args):
    done = subprocess.run([cursio, "screen", *args, "--only", app], capture_output=True, text=True, timeout=60)
    if done.returncode != 0:
        stop(done.stderr.strip() or done.stdout.strip() or "the screen command failed")
    return done.stdout


def ref_of(tree):
    want = '"%s"' % label
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) > 1 and parts[1] == "AXButton" and want in line:
            return parts[0].strip("[]")
    stop("no button called %s in window %s" % (label, window))


took = []
for _ in range(runs):
    begun = time.perf_counter()
    ref = ref_of(screen("tree", "--window", window))
    screen("press", ref, "--window", window)
    took.append(round((time.perf_counter() - begun) * 1000, 1))
print(
    json.dumps(
        {
            "kind": "live-cli",
            "window": window,
            "label": label,
            "runs": runs,
            "requests": 2,
            "frames": 1,
            "pictures": 0,
            "first_action_ms": took,
            "median_ms": statistics.median(took),
        }
    )
)
PY
