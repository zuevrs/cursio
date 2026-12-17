#!/bin/sh
# usage: build.sh a|b [OUT_DIR]
#
# Compiles one build of the fixture app into OUT_DIR/AttendedFixture-<build>.app (a new folder under the temp one when OUT_DIR is not said) and prints
# the path of the app. It only compiles: nothing is started that draws a window, so it may run anywhere. After the compile the program is asked for its
# own table of elements (`--manifest`, which exits before anything is drawn) and the table is compared with fixture/builds.json, the one the tests of
# the model read; a build whose window is not the one that is declared is not a build.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
usage() {
    echo "usage: build.sh a|b [OUT_DIR]" >&2
    exit 2
}
[ $# -ge 1 ] || usage
case "$1" in
    a | A) word=a; flag="" ;;
    b | B) word=b; flag="-DBUILD_B" ;;
    *) usage ;;
esac
out="${2:-$(mktemp -d "${TMPDIR:-/tmp}/attended-build.XXXXXX")}"
mkdir -p "$out"
app="$out/AttendedFixture-$word.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
# Swift 5 mode, so that the program is the same on every toolchain that has been seen; the flag, when there is one, is a single word.
swiftc -swift-version 5 -O -module-cache-path "$out/modules" ${flag:+"$flag"} -o "$app/Contents/MacOS/AttendedFixture" "$here/fixture/Fixture.swift"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>AttendedFixture</string>
    <key>CFBundleIdentifier</key><string>test.attended.fixture.$word</string>
    <key>CFBundleName</key><string>AttendedFixture</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
EOF
"$app/Contents/MacOS/AttendedFixture" --manifest | python3 -c '
import json, sys
word = sys.argv[2]
declared = json.load(open(sys.argv[1]))
printed = json.load(sys.stdin)
for key in ("app", "title"):
    if declared[key] != printed[key]:
        sys.exit("build %s: %s is %r in the program and %r in builds.json" % (word, key, printed[key], declared[key]))
if declared["builds"][word] != printed["builds"][word]:
    sys.exit("build %s: the elements of the program are not the elements of builds.json" % word)
' "$here/fixture/builds.json" "$word"
echo "$app"
