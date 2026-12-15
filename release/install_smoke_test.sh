#!/bin/sh
# The cases of release/install_smoke.sh, on a stand-in image: a program that clang writes for Apple silicon, an Info.plist with Cursio's identifier, the file of the licences and
# an ad hoc signature, made into an image by release/make_dmg.sh. The smoke is run on a good image and on each way that an image or its files can be wrong, and each time the test
# asks what it said and that it left nothing: nothing in its temporary folder, no Applications or Cursio in its HOME, no image attached.
#
#   sh release/install_smoke_test.sh [SMOKE]     prints one line for each case, and exits 1 when one went the wrong way
#
# SMOKE is another copy of install_smoke.sh that stands in this folder. The program of the stand-in is never started, and so the step that starts the program of an image (--run) is
# left to a real image, run at a release. It needs a Mac with Apple silicon and macOS 15 or newer (what the smoke needs), clang, lipo, hdiutil and codesign; without them the test says so
# and stops with 0.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
smoke=${1:-$here/install_smoke.sh}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/install-smoke-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ] || [ "$(sw_vers -productVersion | cut -d. -f1)" -lt 15 ]; then
    echo "SKIPPED: the smoke needs a Mac with Apple silicon and macOS 15 or newer"
    exit 0
fi
for tool in clang lipo hdiutil codesign; do
    if ! command -v "$tool" > /dev/null 2>&1; then
        echo "SKIPPED: $tool is needed to make an app and an image of it"
        exit 0
    fi
done

# expect NAME GOT WANT
expect() {
    total=$((total + 1))
    if [ "$2" = "$3" ]; then
        printf 'ok   %s\n' "$1"
    else
        bad=$((bad + 1))
        printf 'FAIL %s\n     got:  %s\n     want: %s\n' "$1" "$2" "$3"
    fi
}

# has NAME TEXT WORD: the text says the word.
has() {
    case "$2" in
        *"$3"*) expect "$1" yes yes ;;
        *) expect "$1" "no: $2" "a text with '$3' in it" ;;
    esac
}

# app ID VERSION: Cursio.app in a folder of its own, with the identifier and the version that are named. The folder is printed.
app() {
    dir="$tmp/app-$1-$2"
    mkdir -p "$dir/Cursio.app/Contents/MacOS" "$dir/Cursio.app/Contents/Resources"
    printf 'int main(void) { return 0; }\n' > "$tmp/main.c"
    clang -arch arm64 -o "$dir/Cursio.app/Contents/MacOS/cursio" "$tmp/main.c"
    cat > "$dir/Cursio.app/Contents/Info.plist" << PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>cursio</string>
<key>CFBundleIdentifier</key><string>$1</string>
<key>CFBundleName</key><string>Cursio</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$2</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
</dict></plist>
PLIST
    printf 'Copyright (c) Hugeicons\n' > "$dir/Cursio.app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
    codesign --force --deep --sign - "$dir/Cursio.app" > /dev/null 2>&1
    echo "$dir"
}

# image APPDIR NAME LOOK [VERSION]: release/make_dmg.sh makes the image of the app, in a folder of its own, under NAME (with the version in the name that VERSION says when it is
# given), plain when LOOK is 0. Its path is printed, and the .sha256 beside it is the one that make_dmg.sh wrote.
image() {
    out="$tmp/dmg-$2-$3/$2"
    mkdir -p "$tmp/dmg-$2-$3"
    DMG_LOOK="$3" DMG_VERSION="${4:-}" sh "$here/make_dmg.sh" "$1/Cursio.app" "$out" > /dev/null 2>&1
    echo "$out"
}

# run_smoke LOOK WORDS...: the smoke, with a temporary folder and a HOME of its own that it must leave as they were. Its status is in $rc, and its words in $said.
run_smoke() {
    look="$1"
    shift
    rm -rf "$tmp/t" "$tmp/h"
    mkdir -p "$tmp/t" "$tmp/h"
    rc=0
    said=$(env HOME="$tmp/h" TMPDIR="$tmp/t" DMG_LOOK="$look" sh "$smoke" "$@" 2>&1) || rc=$?
}

# left: what a run left behind: in its temporary folder, an Applications or anything of Cursio's in its HOME (the tools of macOS keep caches there, python3 for one, and that is theirs),
# and the images that are still attached out of it
left() {
    printf '%s|%s|%s' "$(ls -A "$tmp/t")" "$(find "$tmp/h" \( -name Applications -o -iname '*cursio*' \) | head -n 1)" "$(hdiutil info | grep -cF 'install-smoke.' || true)"
}

good_app=$(app dev.cursio.terminal 0.1.0-alpha.99)
good=$(image "$good_app" Cursio-0.1.0-alpha.99-arm64.dmg 1)
name=$(basename "$good")

run_smoke 1 "$good"
expect "a good image: exit 0" "$rc" 0
has "...it says how many checks hold, for that image" "$said" "checks hold for $name"
has "...and what it did not try" "$said" "not tried here"
expect "...nothing is left: nothing in its temporary folder, no Applications or Cursio in its HOME, no image attached" "$(left)" "||0"

run_smoke 1
expect "no image: exit 1" "$rc" 1
has "...the usage is said" "$said" "usage: install_smoke.sh"
run_smoke 1 "$good" --frobnicate
expect "a word that it does not know: exit 1" "$rc" 1
has "...and it is named" "$said" "--frobnicate"
run_smoke 1 "$good" --rev abc123
expect "--rev without --run: exit 1" "$rc" 1
has "...it says --run is needed" "$said" "needs --run"
expect "...and it did nothing before it said so" "$(left)" "||0"

mkdir "$tmp/nosum"
cp "$good" "$tmp/nosum/"
run_smoke 1 "$tmp/nosum/$name"
expect "an image with no .sha256 beside it: exit 1" "$rc" 1
has "...it says so" "$said" "there is no $name.sha256 beside the image"
expect "...nothing is left" "$(left)" "||0"

mkdir "$tmp/wrongsum"
cp "$good" "$tmp/wrongsum/"
printf '%s  %s\n' 0000000000000000000000000000000000000000000000000000000000000000 "$name" > "$tmp/wrongsum/$name.sha256"
run_smoke 1 "$tmp/wrongsum/$name"
expect "a .sha256 that is not the sum of the image: exit 1" "$rc" 1
has "...it says that the line of the guide does not say OK" "$said" "does not say OK"
expect "...nothing is left" "$(left)" "||0"

mkdir "$tmp/x86name"
cp "$good" "$tmp/x86name/Cursio-0.1.0-alpha.99-x86_64.dmg"
(cd "$tmp/x86name" && shasum -a 256 Cursio-0.1.0-alpha.99-x86_64.dmg > Cursio-0.1.0-alpha.99-x86_64.dmg.sha256)
run_smoke 1 "$tmp/x86name/Cursio-0.1.0-alpha.99-x86_64.dmg"
expect "an image that is not called for Apple silicon: exit 1" "$rc" 1
has "...it says what it looks at" "$said" "Cursio-VERSION-arm64.dmg"
expect "...nothing is left" "$(left)" "||0"

other_id=$(image "$(app test.cursio.standin 0.1.0-alpha.99)" Cursio-0.1.0-alpha.99-arm64.dmg 0)
run_smoke 0 "$other_id"
expect "an app with another identifier: exit 1" "$rc" 1
has "...it says that the identifier is not Cursio's" "$said" "the identifier is not Cursio's"
expect "...nothing is left" "$(left)" "||0"

other_version=$(image "$good_app" Cursio-0.1.0-alpha.98-arm64.dmg 0 0.1.0-alpha.98)
run_smoke 0 "$other_version"
expect "an image called for a version that the app does not say: exit 1" "$rc" 1
has "...it says both versions" "$said" "the version in its Info.plist is 0.1.0-alpha.99, and the image is called for 0.1.0-alpha.98"
expect "...nothing is left" "$(left)" "||0"

echo "$((total - bad)) of $total cases went as they should"
[ "$bad" -eq 0 ]
