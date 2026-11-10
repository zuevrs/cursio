#!/bin/sh
# Makes release/icon/Assets.car and release/icon/Assets.car.made again from the package icon/AppIcon.icon, with the actool of an Xcode 26.
# Run it whenever the package changes (icon/make_icon.py writes it), and commit the two files it writes:
#
#   DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer sh icon/make_assets_car.sh
#
# DEVELOPER_DIR names the Xcode; without it xcrun finds one. It compiles with the flags of a build (icon/put_icon.sh has them, and bundle.sh uses
# them), and writes nothing when the compile gave no file or a warning: an Xcode older than 26 cannot read the package, says "warning" and exits with 0.
# Assets.car.made has three lines: the Xcode that made the file (name, version, build), the date, and the hash of every file of the package. On a
# Mac with no actool bundle.sh takes the file only while that hash is today's, so a package that changed without this script run again is noticed.
set -eu

cd "$(dirname "$0")/.."
. icon/put_icon.sh

fail() {
    echo "make_assets_car.sh: FAIL $1" >&2
    exit 1
}

actool="$(icon_tool actool)"
[ -n "$actool" ] || fail "there is no actool here: give DEVELOPER_DIR the Developer folder of an Xcode 26"
xcodebuild="$(icon_tool xcodebuild)"
[ -n "$xcodebuild" ] || fail "there is no xcodebuild beside $actool, so the Xcode that makes the file cannot be named"
xcode="$("$xcodebuild" -version 2>/dev/null | awk 'NR == 1 { name = $0 } /^Build version / { build = $3 } END { if (name != "" && build != "") print name " " build }' || true)"
[ -n "$xcode" ] || fail "$xcodebuild does not say its version (a line Xcode N.N and a line Build version XXXX)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
if ! icon_compile "$actool" "$work"; then
    fail "$actool made no Assets.car of icon/AppIcon.icon ($(grep -m1 -i -e 'warning:' -e 'error:' "$work/said" || echo 'no Assets.car'))"
fi

mkdir -p release/icon
cp "$work/Assets.car" release/icon/Assets.car
printf '%s\n%s\n%s\n' "$xcode" "$(date +%Y-%m-%d)" "$(icon_input_hash)" > release/icon/Assets.car.made
echo "make_assets_car.sh: ok   release/icon/Assets.car ($(wc -c < release/icon/Assets.car | tr -d ' ') bytes, $xcode) and release/icon/Assets.car.made are made: commit both"
