#!/bin/sh
# Looks at a disk image the way a person who downloads it would, and says whether it is the app that was built.
#
#   release/check_dmg.sh Cursio-0.1.0-alpha.1-arm64.dmg [target/Cursio.app]
#
# It checks that the image is whole (`hdiutil verify`), mounts it read-only at a folder of its own (nothing under /Volumes), lists
# what is in it, checks that there is ONE app, and beside it the link `Applications` that points at /Applications (the person drags the app onto it:
# that is the whole install), and that nothing else stands beside the two (no other link or alias, no note, nothing to read), checks the executable bit, checks that the CPU in the name of the image (`-arm64.dmg`, `-x86_64.dmg`)
# is the CPU of the program inside (the update check of the program picks a release's file by that word), checks that the licences of other people's software are in
# the app and carry the one of the icons (THIRD-PARTY-LICENSES.txt, b898), checks that the app asks for macOS 15.0 as the oldest
# system (release/check_minimum.sh), checks the app's signature (`codesign --verify --deep --strict`), compares the app with the
# one that was built when that is given (`diff -r`: no output is the same), lets the image go and then looks that it is no longer
# attached. It also looks at the window that the image opens: the picture behind the icons (.background/background.png and its 2x, of the window's size,
# with no word on them), the .DS_Store that names it and gives the window's size and the places of both icons (read back by
# release/dmg/write_look.py, which checks them against release/dmg/layout.json and the volume's own numbers), and that nothing else new is in the image; DMG_LOOK=0 in the environment accepts a
# plain image, one made with DMG_LOOK=0 or on a Mac with no python3. Exit 0 when every one holds, 1 at the first that does not. Needs only
# what macOS has (python3 for the window's look).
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
[ -d "$app" ] && [ ! -L "$app" ] || die "$(basename "$app") in the image is a link, not the app itself"
# The place to drag the app to: a link, not a copy and not an alias, named Applications and pointing at the folder of the system's own. (Anything else
# beside the app and the link is looked for below.)
[ -L "$mnt/Applications" ] || die "there is no link named Applications in the image: the app has nothing to be dragged onto"
[ "$(readlink "$mnt/Applications")" = "/Applications" ] || die "Applications in the image points at $(readlink "$mnt/Applications"), and not at /Applications"
[ -z "$(find "$mnt" -mindepth 1 -maxdepth 1 -type l ! -name Applications 2> /dev/null)" ] || die "there is another link at the top of the image than Applications: nothing else in the image is to be dragged"
ok "one app, and the link Applications -> /Applications beside it: the drag is the whole install"

# The window's look: the files release/make_dmg.sh puts in, and what the .DS_Store in them says.
here=$(cd "$(dirname "$0")" && pwd)
if [ "${DMG_LOOK:-1}" = "0" ]; then
    ok "DMG_LOOK=0: the window's look is not looked at"
else
    [ -f "$mnt/.background/background.png" ] || die "the image has no .background/background.png: it was made plain (DMG_LOOK=0 here accepts a plain image)"
    [ -f "$mnt/.DS_Store" ] || die "the image has no .DS_Store: its window opens in Finder's own look (DMG_LOOK=0 here accepts a plain image)"
    ok ".background/background.png and .DS_Store are in the image"
    py="${DMG_PYTHON:-$(command -v python3 || true)}"
    if [ -z "$py" ] || ! "$py" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 6) else 1)' >/dev/null 2>&1; then
        die "the window's look cannot be read back without a python3 that runs (DMG_LOOK=0 here skips it)"
    fi
    volume=$(diskutil info "$mnt" 2>/dev/null | sed -n 's/^ *Volume Name: *//p' | head -1)
    PYTHONDONTWRITEBYTECODE=1 "$py" "$here/dmg/write_look.py" verify "$mnt" ${volume:+--volume "$volume"} --app "$(basename "$app")" \
        || die "the window's look in the image is not the one release/dmg/layout.json asks for"
    ok "the .DS_Store names the picture and gives the window's size and the places of both icons as the layout says, the picture is of the window's size and holds no word, and nothing else is in the image"
fi

# What stands beside the app: the link, and nothing else a person could see. A note, a file or a Finder alias would be one more thing to read, to open or
# to drag. (This looks too when DMG_LOOK=0 accepts a plain image, which the look's own check above does not.)
ls -A "$mnt" > "$work/top"
while IFS= read -r name; do
    case "$name" in
        .*) continue ;;
        "$(basename "$app")") continue ;;
        Applications) continue ;;
    esac
    die "$name is in the image beside the app: only the app and the link Applications may be there"
done < "$work/top"
ok "beside the app: the link Applications, and nothing else"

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
