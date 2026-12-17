#!/bin/sh
# usage: click.sh WINDOW LABEL
#
# The first click on the fixture, with the screen command as it is today: it reads the elements of the window, presses the button called LABEL, reads them again
# and prints the status line before and after. It is kept to the fixture by name (`--only`), so any other app is refused whatever the window number says, and it asks
# nothing of macOS: it fails closed, with the reason, when the screen command has not been let in. Only on a Mac marked as an isolated test Mac (lib.sh).
#
# CURSIO names the program to run (the `cursio` of the path when it is not said). WINDOW is the number launch.sh printed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/lib.sh"
[ $# -eq 2 ] || attended_die "usage: click.sh WINDOW LABEL"
window=$1
label=$2
attended_isolated
cursio="${CURSIO:-cursio}"
screen() {
    "$cursio" screen "$@" --only "$ATTENDED_APP"
}
status_line() {
    printf '%s\n' "$1" | awk '/AXStaticText "Status"/ { sub(/^[^=]*= /, ""); print; exit }'
}
before=$(screen tree --window "$window")
ref=$(printf '%s\n' "$before" | awk -v want="\"$label\"" '$2 == "AXButton" && index($0, want) { gsub(/[][]/, "", $1); print $1; exit }')
[ -n "$ref" ] || attended_die "no button called $label in window $window"
echo "status before: $(status_line "$before")"
screen press "$ref" --window "$window"
after=$(screen tree --window "$window")
echo "status after: $(status_line "$after")"
