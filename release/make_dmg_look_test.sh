#!/bin/sh
# The look of the disk image's window: the picture behind the icon, the window's size and the place of the icon, which release/make_dmg.sh
# puts into the image and release/check_dmg.sh looks at; the image's contents (the app alone and nothing beside it to read: no link to
# Applications, no note, and a DMG_EXTRA that an older caller still sets puts nothing in); and the plain image that is made, with one line
# that says so, when there is no look (DMG_LOOK=0, or no python3). A stand-in app (a copy of a program that macOS has, an Info.plist, the licences file, an ad hoc
# signature: nothing is compiled) is made into an image in each of the ways, and check_dmg.sh is run on each of them.
#
#   sh release/make_dmg_look_test.sh [MAKE_DMG [CHECK_DMG]]     prints one line for each case, and exits 1 when one went the wrong way
#
# MAKE_DMG and CHECK_DMG are other copies of the two scripts that stand in this folder (to see the cases fail on the older scripts, which
# know of no look). It needs macOS with hdiutil, codesign, lipo and python3, and nothing is mounted under /Volumes. Without them the test says so
# and stops with 0.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
make=${1:-$here/make_dmg.sh}
check=${2:-$here/check_dmg.sh}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/make-dmg-look.XXXXXX")
cleanup() {
    for m in "$tmp"/mnt-*; do hdiutil detach "$m" -force -quiet >/dev/null 2>&1 || true; done
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
bad=0
total=0
# What a caller's shell holds must not change a case.
unset DMG_LOOK DMG_PYTHON DMG_EXTRA DMG_VERSION DMG_VOLNAME DMG_FORMAT DMG_FS DMG_ZLIB_LEVEL SIGN_IDENTITY || true

if [ "$(uname -s)" != "Darwin" ] || ! command -v python3 >/dev/null 2>&1 || ! command -v hdiutil >/dev/null 2>&1 \
    || ! command -v codesign >/dev/null 2>&1 || ! command -v lipo >/dev/null 2>&1; then
    echo "SKIPPED: macOS with hdiutil, codesign, lipo and python3 is needed to make an image and to look at it"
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

# has NAME TEXT WORD: the text says the word. lacks NAME TEXT WORD: it does not.
has() {
    case "$2" in
        *"$3"*) expect "$1" yes yes ;;
        *) expect "$1" "no: $2" "a text with '$3' in it" ;;
    esac
}
lacks() {
    case "$2" in
        *"$3"*) expect "$1" "yes: $2" "a text without '$3'" ;;
        *) expect "$1" no no ;;
    esac
}

# The stand-in app: Cursio.app with a program macOS has, signed ad hoc.
app="$tmp/app"
mkdir -p "$app/Cursio.app/Contents/MacOS" "$app/Cursio.app/Contents/Resources"
cp /usr/bin/true "$app/Cursio.app/Contents/MacOS/cursio"
cat > "$app/Cursio.app/Contents/Info.plist" <<'PLIST'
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
printf 'Copyright (c) Hugeicons\n' > "$app/Cursio.app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
[ ! -f "$here/../icon/AppIcon.icns" ] || cp "$here/../icon/AppIcon.icns" "$app/Cursio.app/Contents/Resources/AppIcon.icns"
codesign --force --deep --sign - "$app/Cursio.app" >/dev/null 2>&1
printf 'a file that the layout has no place for\n' > "$tmp/notes.txt"

# make NAME [VAR=VALUE ...]: release/make_dmg.sh makes $tmp/NAME.dmg of the stand-in app, the way a release has it: the app alone; sets
# made_rc and made_said.
make_image() {
    name=$1
    shift
    made_rc=0
    made_said=$(env "$@" sh "$make" "$app/Cursio.app" "$tmp/$name.dmg" 2>&1) || made_rc=$?
}

# look IMAGE [VAR=VALUE ...]: release/check_dmg.sh on the image; sets rc and said.
look() {
    image=$1
    shift
    rc=0
    said=$(env "$@" sh "$check" "$image" 2>&1) || rc=$?
}

detach() {
    n=0
    until hdiutil detach "$1" -quiet >/dev/null 2>&1; do
        n=$((n + 1))
        if [ "$n" -ge 4 ]; then hdiutil detach "$1" -force -quiet >/dev/null 2>&1 || true; break; fi
        sleep 2
    done
}

# contents IMAGE: the names at the top of the image, hidden ones too.
contents() {
    m="$tmp/mnt-contents"
    mkdir -p "$m"
    hdiutil attach "$1" -readonly -noverify -nobrowse -noautoopen -mountpoint "$m" >/dev/null
    ls -A "$m" | tr '\n' ' '
    detach "$m"
}

# visible IMAGE: the names at the top of the image that Finder shows, which is all a person sees (the hidden ones are left out).
visible() {
    m="$tmp/mnt-visible"
    mkdir -p "$m"
    hdiutil attach "$1" -readonly -noverify -nobrowse -noautoopen -mountpoint "$m" >/dev/null
    ls -A "$m" | grep -v '^\.' | tr '\n' ' ' | sed 's/ $//'
    detach "$m"
}

# tamper IMAGE NAME COMMAND: $tmp/NAME.dmg is the image with COMMAND run in the folder of its volume.
tamper() {
    rw="$tmp/rw-$2.dmg"
    m="$tmp/mnt-$2"
    mkdir -p "$m"
    hdiutil convert "$1" -format UDRW -o "$rw" >/dev/null
    hdiutil attach "$rw" -readwrite -noverify -nobrowse -noautoopen -mountpoint "$m" >/dev/null
    # A command that finds nothing to change (an image with no look) leaves the image as it was, and the cases that follow say so.
    (cd "$m" && eval "$3") || true
    sync
    detach "$m"
    hdiutil convert "$rw" -format UDZO -o "$tmp/$2.dmg" >/dev/null
    rm -f "$rw"
}

# A folder of links to the tools the scripts use, and python3 not among them: what a Mac with no python3 looks like.
mkdir -p "$tmp/bin"
set --
for tool in sh uname dirname basename mkdir mktemp lipo hdiutil ditto ln cp du awk date rm sleep sync stat shasum cut cat tr sed head grep ls wc diskutil SetFile tiffutil codesign true env; do
    found=$(command -v "$tool" 2>/dev/null) || continue
    set -- "$@" "$found"
done
ln -s "$@" "$tmp/bin/"

# 1. The image with the look.
make_image look
expect "an image is made with the look" "$made_rc" 0
has "make_dmg.sh says the look is in the image" "$made_said" "the window's look is in the image"
lacks "and it does not say the image is plain" "$made_said" "plain image"
top=$(contents "$tmp/look.dmg")
has "the image holds the hidden folder of the picture" "$top" ".background"
has "the image holds the .DS_Store of the window" "$top" ".DS_Store"
# Mended to the new fact: the app is the whole of what a person sees in the image; there is no readme beside it and no icon of one.
expect "the app alone is what a person sees in the image" "$(visible "$tmp/look.dmg")" "Cursio.app"
lacks "the image holds no readme beside the app" "$top" "Read me"
lacks "the image holds no link to Applications: the app installs itself" "$top" "Applications"
look "$tmp/look.dmg"
expect "check_dmg.sh passes an image that has the look" "$rc" 0
has "and it says the picture and the window were looked at" "$said" "the .DS_Store names the picture, the window's size and the places of the icons"
has "and that the app installs itself" "$said" "no link to Applications: the app installs itself"
has "and that nothing stands beside the app" "$said" "beside the app: nothing"

# 2. The plain image, asked for with DMG_LOOK=0.
make_image plain DMG_LOOK=0
expect "DMG_LOOK=0 still makes the image" "$made_rc" 0
has "and make_dmg.sh says that it is the plain one" "$made_said" "making the plain image"
top=$(contents "$tmp/plain.dmg")
lacks "the plain image has no picture folder" "$top" ".background"
lacks "the plain image has no .DS_Store" "$top" ".DS_Store"
has "the plain image still has the app" "$top" "Cursio.app"
expect "the app alone is what a person sees in the plain image too" "$(visible "$tmp/plain.dmg")" "Cursio.app"
lacks "the plain image has no link to Applications either" "$top" "Applications"
look "$tmp/plain.dmg"
expect "check_dmg.sh fails a plain image when it is asked for the look" "$rc" 1
has "and it says the picture is not there" "$said" "the image has no .background/background.png"
look "$tmp/plain.dmg" DMG_LOOK=0
expect "check_dmg.sh passes the plain image when DMG_LOOK=0 says plain is meant" "$rc" 0

# 3. A Mac with no python3 on its PATH makes the plain image and says so.
made_rc=0
made_said=$(env PATH="$tmp/bin" /bin/sh "$make" "$app/Cursio.app" "$tmp/nopython.dmg" 2>&1) || made_rc=$?
expect "with no python3 on the PATH the image is still made" "$made_rc" 0
has "and make_dmg.sh says why it is the plain one" "$made_said" "no python3 that runs was found: making the plain image"
top=$(contents "$tmp/nopython.dmg")
lacks "the image made with no python3 has no .DS_Store" "$top" ".DS_Store"

# 4. A DMG_EXTRA that an older caller still sets puts nothing into the image: the image holds the app alone, and the checker does not read it.
make_image leftover DMG_EXTRA="$tmp/notes.txt"
expect "an image is made when DMG_EXTRA is still set" "$made_rc" 0
has "and the look is in it" "$made_said" "the window's look is in the image"
expect "and DMG_EXTRA puts nothing beside the app" "$(visible "$tmp/leftover.dmg")" "Cursio.app"
look "$tmp/leftover.dmg" DMG_EXTRA="$tmp/notes.txt"
expect "check_dmg.sh passes it, whatever DMG_EXTRA says" "$rc" 0

# 5. Something beside the app, which the image may not hold: a file that a person could read or open.
tamper "$tmp/look.dmg" extra 'cp "$tmp/notes.txt" .'
look "$tmp/extra.dmg"
expect "check_dmg.sh fails an image that holds a file beside the app" "$rc" 1
has "and it names the file" "$said" "notes.txt is in the image and the layout has no place for it"
tamper "$tmp/plain.dmg" extraplain 'cp "$tmp/notes.txt" .'
look "$tmp/extraplain.dmg" DMG_LOOK=0
expect "check_dmg.sh fails a plain image that holds a file beside the app, though no look reads it" "$rc" 1
has "and it names the file, and says only the app may be there" "$said" "notes.txt is in the image beside the app: only the app may be there"

# 6. The look damaged after it was made.
tamper "$tmp/look.dmg" nostore 'rm .DS_Store'
look "$tmp/nostore.dmg"
expect "check_dmg.sh fails an image whose .DS_Store is gone" "$rc" 1
has "and it says so" "$said" "the image has no .DS_Store"
# A store with the head of one and nothing after it. (A .DS_Store with no such head is taken off the volume by macOS soon after it is written, as seen
# on macOS 15.6, so such a case would find no store at all and not one that cannot be read.)
tamper "$tmp/look.dmg" junkstore 'printf "\000\000\000\001Bud1 and then bytes that are not the rest of a store" > .DS_Store'
look "$tmp/junkstore.dmg"
expect "check_dmg.sh fails an image whose .DS_Store is not one" "$rc" 1
has "and it says it cannot be read" "$said" ".DS_Store cannot be read"
tamper "$tmp/look.dmg" nopicture 'printf "not a png" > .background/background.png'
look "$tmp/nopicture.dmg"
expect "check_dmg.sh fails an image whose picture is not a picture" "$rc" 1
has "and it names the file" "$said" ".background/background.png is not a PNG"

tamper "$tmp/look.dmg" linked 'ln -s /Applications Applications'
look "$tmp/linked.dmg"
expect "check_dmg.sh fails an image that has a link to Applications again" "$rc" 1
has "and it says the app installs itself" "$said" "there is an Applications in the image: the app installs itself"
tamper "$tmp/look.dmg" aliased 'ln -s Cursio.app "Cursio alias"'
look "$tmp/aliased.dmg"
expect "check_dmg.sh fails an image that has a link of any name at its top" "$rc" 1
has "and it says that nothing is to be dragged" "$said" "there is a link at the top of the image"

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
