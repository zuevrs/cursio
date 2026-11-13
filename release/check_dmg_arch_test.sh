#!/bin/sh
# The cases of the CPU in the name of a disk image, which release/check_dmg.sh holds to the program inside it: the update check of the program picks a
# release's file by that word (`-arm64.dmg` or `-x86_64.dmg`), so an image that wears the name of one CPU and holds the program of the other would be
# offered to the Macs that cannot run it. A stand-in app (a program that clang writes for each CPU, an Info.plist, the licences file, an ad hoc
# signature) is made into an image of each kind by release/make_dmg.sh, and check_dmg.sh is run on each of them.
#
#   sh release/check_dmg_arch_test.sh [CHECK_DMG]     prints one line for each case, and exits 1 when one went the wrong way
#
# CHECK_DMG is another copy of check_dmg.sh that stands in this folder (to see a case fail on an older script). It needs macOS with clang, lipo, hdiutil
# and codesign, and nothing is mounted under /Volumes. Without clang the test says so and stops with 0.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
check=${1:-$here/check_dmg.sh}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-dmg-arch.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

if ! command -v clang >/dev/null 2>&1 || ! command -v lipo >/dev/null 2>&1 || ! command -v hdiutil >/dev/null 2>&1; then
    echo "SKIPPED: clang, lipo and hdiutil are needed to make an app of each CPU and an image of it"
    exit 0
fi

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

# app CPU...: Cursio.app in a folder of its own with a program for each CPU named (two make one program for both), signed ad hoc. The folder is printed.
app() {
    dir="$tmp/app-$1${2:+-$2}"
    mkdir -p "$dir/Cursio.app/Contents/MacOS" "$dir/Cursio.app/Contents/Resources"
    printf 'int main(void) { return 0; }\n' > "$tmp/main.c"
    for cpu in "$@"; do clang -arch "$cpu" -o "$tmp/prog-$cpu" "$tmp/main.c"; done
    if [ "$#" = 2 ]; then lipo -create "$tmp/prog-$1" "$tmp/prog-$2" -output "$dir/Cursio.app/Contents/MacOS/cursio"; else cp "$tmp/prog-$1" "$dir/Cursio.app/Contents/MacOS/cursio"; fi
    cat > "$dir/Cursio.app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>cursio</string>
<key>CFBundleIdentifier</key><string>test.cursio.standin</string>
<key>CFBundleName</key><string>Cursio</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>9.9.9</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
</dict></plist>
PLIST
    printf 'Copyright (c) Hugeicons\n' > "$dir/Cursio.app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
    codesign --force --deep --sign - "$dir/Cursio.app" >/dev/null 2>&1
    echo "$dir"
}

# image DIR NAME: release/make_dmg.sh makes the image of the app in DIR under NAME, in a folder of its own, and prints its path.
image() {
    out="$tmp/dmg-$2/$2"
    mkdir -p "$tmp/dmg-$2"
    sh "$here/make_dmg.sh" "$1/Cursio.app" "$out" >/dev/null 2>&1
    echo "$out"
}

# look DMG: check_dmg.sh on the image; sets rc and said.
look() {
    rc=0
    said=$(sh "$check" "$1" 2>&1) || rc=$?
}

arm=$(app arm64)
intel=$(app x86_64)
both=$(app arm64 x86_64)

# The images that the pipeline makes: the name is the program's own CPU.
look "$(image "$arm" Cursio-9.9.9-arm64.dmg)"
expect "an image named arm64 that holds an arm64 program passes" "$rc" 0
look "$(image "$intel" Cursio-9.9.9-x86_64.dmg)"
expect "an image named x86_64 that holds an x86_64 program passes" "$rc" 0
has "and it says the program's CPU" "$said" "(x86_64, version 9.9.9)"

# The mistake of a person who renames a file, or a pipeline that names the file from one thing and builds from another: the update check would offer it to the wrong Macs.
cp "$tmp/dmg-Cursio-9.9.9-arm64.dmg/Cursio-9.9.9-arm64.dmg" "$tmp/Cursio-9.9.9-x86_64.dmg"
look "$tmp/Cursio-9.9.9-x86_64.dmg"
expect "an image named x86_64 that holds an arm64 program fails" "$rc" 1
has "and it says what the name says and what the program is" "$said" "the name of the image says x86_64 and the program inside is for arm64"
cp "$tmp/dmg-Cursio-9.9.9-x86_64.dmg/Cursio-9.9.9-x86_64.dmg" "$tmp/Cursio-9.9.9-arm64.dmg"
look "$tmp/Cursio-9.9.9-arm64.dmg"
expect "an image named arm64 that holds an x86_64 program fails" "$rc" 1
has "and it says what the name says and what the program is, the other way" "$said" "the name of the image says arm64 and the program inside is for x86_64"

# A program for both CPUs is neither CPU: it is not offered under the name of one.
look "$(image "$both" Cursio-9.9.9-universal.dmg)"
expect "an image named universal that holds a program for both passes: the name says no one CPU" "$rc" 0
cp "$tmp/dmg-Cursio-9.9.9-universal.dmg/Cursio-9.9.9-universal.dmg" "$tmp/Cursio-9.9.9-arm64.dmg"
look "$tmp/Cursio-9.9.9-arm64.dmg"
expect "an image named arm64 that holds a program for both fails" "$rc" 1
has "and it says the program is for both" "$said" "the name of the image says arm64 and the program inside is for x86_64 arm64"
cp "$tmp/dmg-Cursio-9.9.9-universal.dmg/Cursio-9.9.9-universal.dmg" "$tmp/Cursio-9.9.9.dmg"
look "$tmp/Cursio-9.9.9.dmg"
expect "an image whose name has no CPU in it is not judged by its name" "$rc" 0

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
