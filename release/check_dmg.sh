#!/bin/sh
# Looks at a disk image the way a person who downloads it would, and says whether it is the app that was built.
#
#   release/check_dmg.sh Cursio-0.1.0-alpha.1-arm64.dmg [target/Cursio.app]
#
# It checks that the image is whole (`hdiutil verify`), mounts it read-only at a folder of its own (nothing under /Volumes), lists
# what is in it, checks the link to /Applications and the executable bit, checks that the CPU in the name of the image (`-arm64.dmg`, `-x86_64.dmg`)
# is the CPU of the program inside (the update check of the program picks a release's file by that word), checks that the licences of other people's software are in
# the app and carry the one of the icons (THIRD-PARTY-LICENSES.txt, b898), checks that the app asks for macOS 15.0 as the oldest
# system (release/check_minimum.sh), checks the app's signature (`codesign --verify --deep --strict`), compares the app with the
# one that was built when that is given (`diff -r`: no output is the same), lets the image go and then looks that it is no longer
# attached. Exit 0 when every one holds, 1 at the first that does not. Needs only what macOS has.
#
# The version in the name of the image above is an example. The script holds no version of its own: it says the one that the app tells in its Info.plist and
# looks at the image it is given, so a bump of Cargo.toml changes nothing here.
set -eu

die() { echo "check_dmg.sh: FAIL $*" >&2; exit 1; }
ok() { echo "check_dmg.sh: ok   $*"; }

[ "$(uname -s)" = "Darwin" ] || die "this is a thing of macOS (hdiutil)"
dmg="${1:-}"
built="${2:-}"
[ -n "$dmg" ] && [ -f "$dmg" ] || die "usage: check_dmg.sh DMG [BUILT_APP]   (DMG is a file)"
[ -z "$built" ] || [ -d "$built" ] || die "$built is not a folder"
dmg="$(cd "$(dirname "$dmg")" && pwd -P)/$(basename "$dmg")"

work=$(mktemp -d "${TMPDIR:-/tmp}/cursio-check.XXXXXX")
mnt="$work/mnt"
mounted=""
unmount() {
    [ -n "$mounted" ] || return 0
    n=0
    until hdiutil detach "$mounted" -quiet >/dev/null 2>&1; do
        n=$((n + 1))
        if [ "$n" -ge 4 ]; then hdiutil detach "$mounted" -force -quiet >/dev/null 2>&1 || true; break; fi
        sleep 2
    done
    mounted=""
}
cleanup() { unmount; rm -rf "$work"; }
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

attached() { hdiutil info | grep -F 'image-path' | grep -F -e "$dmg" > /dev/null; }
! attached || die "$dmg is attached already: eject it first (hdiutil detach)"

hdiutil verify -quiet "$dmg" > /dev/null || die "hdiutil verify says the image is not whole"
ok "hdiutil verify: the checksum of the image is valid"

mkdir -p "$mnt"
hdiutil attach "$dmg" -readonly -noverify -nobrowse -noautoopen -mountpoint "$mnt" > /dev/null || die "the image would not mount"
mounted="$mnt"
echo "check_dmg.sh: in the image:"
ls -la "$mnt" | sed 's/^/    /'

app=$(ls -d "$mnt"/*.app 2> /dev/null | head -1 || true)
[ -n "$app" ] || die "there is no .app in the image"
[ "$(ls -d "$mnt"/*.app | wc -l | tr -d ' ')" = "1" ] || die "there is more than one .app in the image"
[ -L "$mnt/Applications" ] && [ "$(readlink "$mnt/Applications")" = "/Applications" ] || die "the link to /Applications is missing or points elsewhere"
ok "one app, and the link to /Applications"

exe_name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app/Contents/Info.plist")
[ -x "$app/Contents/MacOS/$exe_name" ] || die "$exe_name inside the app is not executable"
archs=$(lipo -archs "$app/Contents/MacOS/$exe_name")
ok "the program inside is executable ($archs, version $(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist"))"

# The CPU in the name of the image is the program's: an image that wears the name of one CPU and holds the program of another would be offered to the Macs that
# cannot run it. A program for both CPUs is neither of them, and a name with no CPU in it (`-universal.dmg`, none) is not judged.
case "$(basename "$dmg")" in
    *-arm64.dmg) named=arm64 ;;
    *-x86_64.dmg) named=x86_64 ;;
    *) named="" ;;
esac
[ -z "$named" ] || [ "$archs" = "$named" ] || die "the name of the image says $named and the program inside is for $archs: the update check picks the file of a release by that word"
[ -z "$named" ] || ok "the CPU in the name of the image is the program's ($named)"

notices="$app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
[ -s "$notices" ] || die "THIRD-PARTY-LICENSES.txt is not in the app (Contents/Resources), or it is empty"
grep -qF 'Copyright (c) Hugeicons' "$notices" || die "THIRD-PARTY-LICENSES.txt in the app does not carry the licence of the icons (Hugeicons): it was made by a release/gen_notices.py that has no icons() in it"
ok "THIRD-PARTY-LICENSES.txt is in the app and carries the licence of the icons"

sh "$(dirname "$0")/check_minimum.sh" "$app/Contents/Info.plist" || die "the app says another oldest macOS than 15.0"
ok "the oldest macOS the app asks for is 15.0"

codesign --verify --deep --strict "$app" || die "codesign says the signature of the app in the image does not hold"
ok "codesign --verify --deep --strict: the signature holds"

if [ -n "$built" ]; then
    different=$(diff -r "$built" "$app" 2>&1 || true)
    [ -z "$different" ] || { echo "$different" | head -20 >&2; die "the app in the image is not the one that was built"; }
    ok "diff -r with $built: no difference"
fi

unmount
! attached || die "the image is still attached after it was ejected"
ok "ejected: the image is no longer attached"
