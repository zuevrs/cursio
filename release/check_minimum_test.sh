#!/bin/sh
# The cases of release/check_minimum.sh, each with a small Info.plist.
#
#   sh release/check_minimum_test.sh        prints one line for each case, and exits 1 when one went the wrong way
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-minimum.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

# try NAME WANT PLIST_BODY      WANT is ok or stop
try() {
    name=$1 want=$2 body=$3
    printf '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0"><dict>%s</dict></plist>\n' "$body" > "$tmp/Info.plist"
    if sh "$here/check_minimum.sh" "$tmp/Info.plist" > /dev/null 2>&1; then got=ok; else got=stop; fi
    total=$((total + 1))
    if [ "$got" = "$want" ]; then
        printf '%-4s %s\n' ok "$name"
    else
        printf '%-4s %s (wanted %s, got %s)\n' FAIL "$name" "$want" "$got"
        bad=$((bad + 1))
    fi
}

try "1 15.0" ok '<key>LSMinimumSystemVersion</key><string>15.0</string>'
try "2 13.0, the old line of bundle.sh" stop '<key>LSMinimumSystemVersion</key><string>13.0</string>'
try "3 14.0" stop '<key>LSMinimumSystemVersion</key><string>14.0</string>'
try "4 15" stop '<key>LSMinimumSystemVersion</key><string>15</string>'
try "5 26.0" stop '<key>LSMinimumSystemVersion</key><string>26.0</string>'
try "6 the key is missing" stop '<key>CFBundleName</key><string>Cursio</string>'

# The line that bundle.sh writes into the plist is the one the check wants.
want_line='<key>LSMinimumSystemVersion</key><string>15.0</string>'
total=$((total + 1))
if grep -qF "$want_line" "$here/../bundle.sh"; then printf '%-4s %s\n' ok "7 bundle.sh writes 15.0"; else printf '%-4s %s\n' FAIL "7 bundle.sh does not write 15.0"; bad=$((bad + 1)); fi
# The compile of the icons moved out of bundle.sh into icon/put_icon.sh, which bundle.sh sources (and icon/make_assets_car.sh compiles with the same function).
total=$((total + 1))
if grep -qF -e '--minimum-deployment-target 15.0' "$here/../icon/put_icon.sh"; then printf '%-4s %s\n' ok "8 icon/put_icon.sh compiles the icons for 15.0"; else printf '%-4s %s\n' FAIL "8 icon/put_icon.sh compiles the icons for another system"; bad=$((bad + 1)); fi

echo "$((total - bad)) of $total cases went as drawn"
[ "$bad" -eq 0 ]
