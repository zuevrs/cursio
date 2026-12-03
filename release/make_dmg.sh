#!/bin/sh
# Makes the disk image that people download: Cursio.app, and beside it a link named Applications that the app is dragged onto. That drag is all
# the install there is: nothing of Cursio runs from the image, and macOS asks once, when the app is opened for the first time.
#
#   ./bundle.sh                                  builds target/Cursio.app
#   release/make_dmg.sh target/Cursio.app        writes Cursio-<version>-<arch>.dmg and its .sha256 in the current folder
#   release/make_dmg.sh target/Cursio.app dist/x.dmg
#
# It needs only what macOS has: hdiutil, ditto, shasum, lipo and PlistBuddy (SetFile for the volume's icon, codesign for SIGN_IDENTITY, and
# python3 and tiffutil for the window's look: with no working python3 the image is made plain, and the script says so).
#
# How it is made, and why. An empty writable image is made and mounted at a folder of our own (not under /Volumes), filled with
# `ditto` (which keeps the signature, the links, the executable bits and the extended attributes), unmounted and compressed.
# `hdiutil create -srcfolder` is shorter, but it mounts under /Volumes, which a sandboxed run refuses; `hdiutil makehybrid` loses the
# executable bit and the link. Both were tried on 2026-10-24.
#
# Settings, all optional, in the environment:
#   DMG_VERSION   the version in the file name (default: CFBundleShortVersionString of the app)
#   DMG_VOLNAME   the name of the volume (default Cursio)
#   DMG_FORMAT    ULMO (lzma, the default: macOS 10.15 and later read it), UDZO (zlib, readable everywhere), ULFO (lzfse) or UDBZ (bzip2).
#                 For the 59 MiB app of 2026-10-24: ULMO 17 MiB in 5 s, UDBZ 21 MiB in 5 s, UDZO 23 MiB in 5 s, ULFO 23 MiB in 7 s.
#   DMG_FS        HFS+ (default) or APFS
#                 (There is no variable for a file beside the app: the image holds the app and the link to Applications and nothing to
#                 read. A DMG_EXTRA that an older caller still sets is not read.)
#   DMG_LOOK      0 makes the plain image: Finder's own window, no picture behind the icons (default: the look of release/dmg, which
#                 needs a python3 that runs: the window's size, the picture and the places of the icons are written into the image's
#                 .DS_Store, which Finder reads when the window opens)
#   DMG_PYTHON    the python3 that writes the look (default: python3 of the PATH)
#   SIGN_IDENTITY a codesign identity: the image is signed (with a secure timestamp) once it is made. Notarization is the caller's.
set -eu

die() { echo "make_dmg.sh: $*" >&2; exit 1; }
say() { echo "make_dmg.sh: $*"; }

[ "$(uname -s)" = "Darwin" ] || die "this is a thing of macOS (hdiutil)"
app="${1:-}"
[ -n "$app" ] && [ -d "$app" ] || die "usage: make_dmg.sh APP [OUT.dmg]   (APP is a built Cursio.app)"
app="${app%/}"
plist="$app/Contents/Info.plist"
[ -f "$plist" ] || die "$app has no Contents/Info.plist"
exe_name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")
exe="$app/Contents/MacOS/$exe_name"
[ -x "$exe" ] || die "$exe is not there"

version="${DMG_VERSION:-$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")}"
archs=$(lipo -archs "$exe")
case "$archs" in
    *" "*) arch=universal ;;
    *) arch="$archs" ;;
esac
vol="${DMG_VOLNAME:-Cursio}"
fmt="${DMG_FORMAT:-ULMO}"
fs="${DMG_FS:-HFS+}"
out="${2:-Cursio-$version-$arch.dmg}"
case "$out" in *.dmg) ;; *) out="$out.dmg" ;; esac
mkdir -p "$(dirname "$out")"

work=$(mktemp -d "${TMPDIR:-/tmp}/cursio-dmg.XXXXXX")
mounted=""
unmount() {
    [ -n "$mounted" ] || return 0
    n=0
    # Spotlight or a Finder window may hold the volume for a moment right after the copy.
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

# `hdiutil` now and then says "Resource busy" on a runner that has just made another image: try again.
retry() {
    n=0
    until "$@"; do
        n=$((n + 1))
        [ "$n" -lt 3 ] || return 1
        echo "make_dmg.sh: again ($n): $1 $2" >&2
        sleep 5
    done
}

stage="$work/stage"
mkdir -p "$stage"
ditto "$app" "$stage/$(basename "$app")"
# The place to drag the app to: a link to the folder of the system's own, which Finder shows with that folder's icon and the small arrow of a link.
# The `ditto` that fills the image keeps it a link, so the image carries no copy of Applications.
ln -s /Applications "$stage/Applications"
# The window's look: the picture behind the icons (a PNG pair, and one TIFF of both so that a Retina screen gets the sharp one) goes in
# a hidden folder, and release/dmg/write_look.py writes the window's size and the places of the icons into the image's .DS_Store once the
# files are on the volume (Finder finds the picture again by the numbers the volume gave it, which only a mounted volume knows). Nothing
# here may stop the image: with DMG_LOOK=0, with no python3 that runs, or when the look cannot be written, the plain image is made and one
# line says so.
here=$(cd "$(dirname "$0")" && pwd)
look=""
py=""
# Importing the modules of release/dmg must not leave bytecode folders in the checkout.
export PYTHONDONTWRITEBYTECODE=1
if [ "${DMG_LOOK:-1}" = "0" ]; then
    say "DMG_LOOK=0: making the plain image (no picture behind the icons, no window layout)"
else
    py="${DMG_PYTHON:-$(command -v python3 || true)}"
    if [ -z "$py" ] || ! "$py" -c 'import sys; sys.exit(0 if sys.version_info >= (3, 6) else 1)' >/dev/null 2>&1; then
        say "no python3 that runs was found: making the plain image (no picture behind the icons, no window layout)"
    elif [ ! -f "$here/dmg/background.png" ] || [ ! -f "$here/dmg/background@2x.png" ] || [ ! -f "$here/dmg/write_look.py" ]; then
        say "release/dmg has no picture or no writer: making the plain image (no picture behind the icons, no window layout)"
    else
        look=1
        mkdir "$stage/.background"
        cp "$here/dmg/background.png" "$here/dmg/background@2x.png" "$stage/.background/"
        if command -v tiffutil >/dev/null 2>&1; then
            tiffutil -cathidpicheck "$here/dmg/background.png" "$here/dmg/background@2x.png" -out "$stage/.background/background.tiff" >/dev/null 2>&1 \
                || rm -f "$stage/.background/background.tiff"
        fi
    fi
fi
# The volume shows the app's icon in Finder: the hidden file, and the "custom icon" bit of the volume's folder, which only SetFile (of
# Xcode's tools) sets. Without SetFile the file would only be weight, so it is not put in.
icon="$app/Contents/Resources/AppIcon.icns"
volume_icon=""
if [ -f "$icon" ] && command -v SetFile > /dev/null 2>&1; then
    cp "$icon" "$stage/.VolumeIcon.icns"
    volume_icon=1
fi

# The room: what is to go in, a quarter more and 16 MiB for the file system's own use. Compression takes the empty rest out again.
kb=$(du -sk "$stage" | awk '{print $1}')
mb=$(( kb * 125 / 100 / 1024 + 16 ))
rw="$work/rw.dmg"
rm -f "$out"
start=$(date +%s)
# stdout (the progress) is dropped, stderr (the reason of a failure) stays: `-quiet` took the reason away as well.
retry hdiutil create -size "${mb}m" -fs "$fs" -volname "$vol" -type UDIF -ov "$rw" >/dev/null

mkdir -p "$work/mnt"
retry hdiutil attach "$rw" -readwrite -noverify -nobrowse -noautoopen -mountpoint "$work/mnt" >/dev/null
mounted="$work/mnt"
[ -d "$mounted" ] || die "the image could not be mounted"
ditto "$stage" "$mounted"
if [ -n "$volume_icon" ]; then SetFile -a C "$mounted" || say "the volume's icon could not be set; the image is made without it"; fi
if [ -n "$look" ]; then
    # Written and read back on the mounted volume: the look is in the image only when it checks out.
    if "$py" "$here/dmg/write_look.py" write "$mounted" --volume "$vol" --app "$(basename "$app")" >/dev/null \
        && "$py" "$here/dmg/write_look.py" verify "$mounted" --volume "$vol" --app "$(basename "$app")" --lenient >/dev/null; then
        say "the window's look is in the image (picture, window size, places of the icons)"
    else
        rm -rf "$mounted/.background" "$mounted/.DS_Store"
        say "the window's look could not be written: making the plain image (no picture behind the icons, no window layout)"
    fi
fi
sync
unmount
# shellcheck disable=SC2046
retry hdiutil convert "$rw" -format "$fmt" $([ "$fmt" = "UDZO" ] && echo "-imagekey zlib-level=${DMG_ZLIB_LEVEL:-9}") -o "$out" >/dev/null
seconds=$(( $(date +%s) - start ))

hdiutil verify -quiet "$out" >/dev/null || die "hdiutil verify says $out is not whole"
if [ -n "${SIGN_IDENTITY:-}" ]; then
    codesign --force --timestamp --sign "$SIGN_IDENTITY" "$out"
    say "signed with the identity given"
fi
(
    cd "$(dirname "$out")"
    shasum -a 256 "$(basename "$out")" > "$(basename "$out").sha256"
)
bytes=$(stat -f %z "$out")
say "made $out: $((bytes / 1024 / 1024)) MiB ($bytes bytes), $fmt on $fs, $archs, $seconds s"
say "sha256 $(cut -d' ' -f1 "$out.sha256")"
