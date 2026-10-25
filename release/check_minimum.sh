#!/bin/sh
# Says whether an app's Info.plist asks for macOS 15.0 as the oldest system, which is what every page of the release says.
#
#   release/check_minimum.sh Cursio.app/Contents/Info.plist
#
# Exit 0 when LSMinimumSystemVersion is exactly 15.0, 1 when it is anything else or is missing. check_dmg.sh calls it on the app
# inside the image; release/check_minimum_test.sh holds its cases. Needs only what macOS has (PlistBuddy).
set -eu

plist="${1:-}"
[ -n "$plist" ] && [ -f "$plist" ] || { echo "check_minimum.sh: FAIL usage: check_minimum.sh Info.plist (a file)" >&2; exit 1; }
want="15.0"
got=$(/usr/libexec/PlistBuddy -c 'Print :LSMinimumSystemVersion' "$plist" 2> /dev/null || true)
if [ "$got" != "$want" ]; then
    echo "check_minimum.sh: FAIL LSMinimumSystemVersion is '${got:-missing}', and the release says macOS $want and newer" >&2
    exit 1
fi
echo "check_minimum.sh: ok   LSMinimumSystemVersion is $got"
