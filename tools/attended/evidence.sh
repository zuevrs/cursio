#!/bin/sh
# usage: evidence.sh WINDOW OUTDIR [LABEL]
#
# The evidence of one action on the fixture, for a person to look at: the window before, a few seconds of it as a run of pictures while the button called LABEL
# (Delete when it is not said) is pressed, the window after, the elements read before and after, and the lines the screen command wrote to its log. Every
# picture is of the one window, never of the display, so nothing of the desktop is in it, and the window shows words of the fixture only. Only on a Mac
# marked as an isolated test Mac (lib.sh).
#
# When macOS has not let the screen command take a picture of a window, that is the missing capability: nothing is made, and the script says so and ends
# with 4. OUTDIR is made here, for its user alone, and is never inside the repository.
#
# CURSIO names the program to run (the `cursio` of the path when it is not said). WINDOW is the number launch.sh printed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
[ $# -ge 2 ] || attended_die "usage: evidence.sh WINDOW OUTDIR [LABEL]"
window=$1
out=$2
label=${3:-Delete}
attended_isolated
cursio="${CURSIO:-cursio}"
screen() {
    "$cursio" screen "$@" --only "$ATTENDED_APP"
}
mkdir -p "$out/frames"
chmod 700 "$out"
if ! screen shot --window "$window" -o "$out/before.png" > "$out/shot.say" 2>&1; then
    echo "missing capability: no picture of the window could be taken: $(head -n 1 "$out/shot.say")" >&2
    exit 4
fi
before=$(screen tree --window "$window")
printf '%s\n' "$before" > "$out/before.tree.txt"
ref=$(printf '%s\n' "$before" | awk -v want="\"$label\"" '$2 == "AXButton" && index($0, want) { gsub(/[][]/, "", $1); print $1; exit }')
[ -n "$ref" ] || attended_die "no button called $label in window $window"
# A short run of pictures of the window while the press is made: a dozen, a little apart, and the press after the first two.
(
    n=0
    while [ "$n" -lt 12 ]; do
        screen shot --window "$window" -o "$out/frames/$(printf '%02d' "$n").png" > /dev/null 2>&1 || true
        n=$((n + 1))
        sleep 0.15
    done
) &
recording=$!
sleep 0.3
screen press "$ref" --window "$window" > "$out/press.say" 2>&1 || true
wait "$recording"
screen shot --window "$window" -o "$out/after.png" > /dev/null
screen tree --window "$window" > "$out/after.tree.txt"
screen log 2> /dev/null | tail -n 5 > "$out/log.txt" || true
echo "evidence of one press of $label in window $window: $out ($(ls "$out/frames" | wc -l | tr -d ' ') frames)"
