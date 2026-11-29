#!/bin/sh
# The look of the disk image's window: the picture behind the icon, the window's size and the place of the icon, which release/make_dmg.sh
# puts into the image and release/check_dmg.sh looks at; the image's contents (the app alone, no link to Applications, the readme only
# where DMG_EXTRA says so); and the plain image that is made, with one line that says so, when there is no look (DMG_LOOK=0, or no python3). A stand-in app (a copy of a program that macOS has, an Info.plist, the licences file, an ad hoc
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

# make NAME [VAR=VALUE ...]: release/make_dmg.sh makes $tmp/NAME.dmg of the stand-in app, with the readme beside it as a release has; sets
# made_rc and made_said.
make_image() {
    name=$1
    shift
    made_rc=0
    made_said=$(env DMG_EXTRA="$here/Read me first.txt" "$@" sh "$make" "$app/Cursio.app" "$tmp/$name.dmg" 2>&1) || made_rc=$?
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

# attributes IMAGE FILE: the names of the extended attributes that FILE has inside the image (a custom icon is two of them).
attributes() {
    m="$tmp/mnt-attributes"
    mkdir -p "$m"
    hdiutil attach "$1" -readonly -noverify -nobrowse -noautoopen -mountpoint "$m" >/dev/null
    ls -@l "$m/$2" 2>/dev/null | awk 'NR > 1 { print $1 }' | tr '\n' ' '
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

# finder_info IMAGE FILE: the first line of the hex of FILE's Finder info inside the image (its flags are the ninth and tenth byte).
finder_info() {
    m="$tmp/mnt-finder"
    mkdir -p "$m"
    hdiutil attach "$1" -readonly -noverify -nobrowse -noautoopen -mountpoint "$m" >/dev/null
    xattr -px com.apple.FinderInfo "$m/$2" 2>/dev/null | head -1
    detach "$m"
}

# 1. The image with the look.
make_image look
expect "an image is made with the look" "$made_rc" 0
has "make_dmg.sh says the look is in the image" "$made_said" "the window's look is in the image"
lacks "and it does not say the image is plain" "$made_said" "plain image"
top=$(contents "$tmp/look.dmg")
has "the image holds the hidden folder of the picture" "$top" ".background"
has "the image holds the .DS_Store of the window" "$top" ".DS_Store"
has "the image holds the readme beside the app" "$top" "Read me first.txt"
lacks "the image holds no link to Applications: the app installs itself" "$top" "Applications"
kept=$(attributes "$tmp/look.dmg" "Read me first.txt")
has "the readme has an icon of its own, a resource fork" "$kept" "com.apple.ResourceFork"
has "and the flag in its Finder info that makes Finder draw it" "$kept" "com.apple.FinderInfo"
flags=$(finder_info "$tmp/look.dmg" "Read me first.txt")
has "and its Finder info says to show its name without the .txt" "$flags" "00 00 00 00 00 00 00 00 04 10"
look "$tmp/look.dmg"
expect "check_dmg.sh passes an image that has the look" "$rc" 0
has "and it says the picture and the window were looked at" "$said" "the .DS_Store names the picture, the window's size and the places of the icons"
has "and that the app installs itself" "$said" "no link to Applications: the app installs itself"
look "$tmp/look.dmg" DMG_EXTRA="$here/Read me first.txt"
expect "check_dmg.sh passes an image whose readme is the one DMG_EXTRA names" "$rc" 0
look "$tmp/look.dmg" DMG_EXTRA=
expect "check_dmg.sh fails an image that holds a readme when DMG_EXTRA says there is none" "$rc" 1
has "and it names the readme" "$said" "Read me first.txt is in the image beside the app"

# 2. The plain image, asked for with DMG_LOOK=0.
make_image plain DMG_LOOK=0
expect "DMG_LOOK=0 still makes the image" "$made_rc" 0
has "and make_dmg.sh says that it is the plain one" "$made_said" "making the plain image"
top=$(contents "$tmp/plain.dmg")
lacks "the plain image has no picture folder" "$top" ".background"
lacks "the plain image has no .DS_Store" "$top" ".DS_Store"
has "the plain image still has the app" "$top" "Cursio.app"
lacks "the plain image has no link to Applications either" "$top" "Applications"
lacks "the readme of the plain image keeps Finder's own icon" "$(attributes "$tmp/plain.dmg" "Read me first.txt")" "com.apple.ResourceFork"
look "$tmp/plain.dmg"
expect "check_dmg.sh fails a plain image when it is asked for the look" "$rc" 1
has "and it says the picture is not there" "$said" "the image has no .background/background.png"
look "$tmp/plain.dmg" DMG_LOOK=0
expect "check_dmg.sh passes the plain image when DMG_LOOK=0 says plain is meant" "$rc" 0

# 3. A Mac with no python3 on its PATH makes the plain image and says so.
made_rc=0
made_said=$(env PATH="$tmp/bin" DMG_EXTRA="$here/Read me first.txt" /bin/sh "$make" "$app/Cursio.app" "$tmp/nopython.dmg" 2>&1) || made_rc=$?
expect "with no python3 on the PATH the image is still made" "$made_rc" 0
has "and make_dmg.sh says why it is the plain one" "$made_said" "no python3 that runs was found: making the plain image"
top=$(contents "$tmp/nopython.dmg")
lacks "the image made with no python3 has no .DS_Store" "$top" ".DS_Store"

# 4. Something else in the image, which the layout has no place for.
make_image extra DMG_EXTRA="$tmp/notes.txt"
expect "an image with another file beside the app is made" "$made_rc" 0
has "and the other file does not take the look away from it" "$made_said" "the window's look is in the image"
look "$tmp/extra.dmg"
expect "check_dmg.sh fails an image that holds something the layout has no place for" "$rc" 1
has "and it names the file" "$said" "notes.txt is in the image and the layout has no place for it"

# 5. An image with no readme is whole: the readme is only for a build that is not notarized.
make_image bare DMG_EXTRA=
expect "an image with no readme is made" "$made_rc" 0
lacks "the image with no readme holds no readme" "$(contents "$tmp/bare.dmg")" "Read me first.txt"
look "$tmp/bare.dmg"
expect "check_dmg.sh passes it" "$rc" 0
look "$tmp/bare.dmg" DMG_EXTRA=
expect "check_dmg.sh passes it when DMG_EXTRA says there is no readme" "$rc" 0
look "$tmp/bare.dmg" DMG_EXTRA="$here/Read me first.txt"
expect "check_dmg.sh fails it when DMG_EXTRA names a readme that is not there" "$rc" 1
has "and it says so" "$said" "DMG_EXTRA names Read me first.txt and the image does not hold it"

# 5b. A plain image with something beside the app is found as well, though no look reads it.
make_image extraplain DMG_LOOK=0 DMG_EXTRA="$tmp/notes.txt"
look "$tmp/extraplain.dmg" DMG_LOOK=0
expect "check_dmg.sh fails a plain image that holds another file beside the app" "$rc" 1
has "and it names the file" "$said" "notes.txt is in the image beside the app"

# 6. The look damaged after it was made.
tamper "$tmp/look.dmg" nostore 'rm .DS_Store'
look "$tmp/nostore.dmg"
expect "check_dmg.sh fails an image whose .DS_Store is gone" "$rc" 1
has "and it says so" "$said" "the image has no .DS_Store"
tamper "$tmp/look.dmg" junkstore 'printf "not a store, only a file of the same name and some length to it" > .DS_Store'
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

tamper "$tmp/look.dmg" noicon 'xattr -d com.apple.ResourceFork "Read me first.txt"'
look "$tmp/noicon.dmg"
expect "check_dmg.sh fails an image whose readme lost its icon" "$rc" 1
has "and it names the readme" "$said" "Read me first.txt has no icon of its own"

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
