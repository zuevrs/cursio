#!/bin/sh
# What a person's install of a built disk image does, tried on the real image and not on a stand-in: the way of the guide (docs/INSTALL.md) and the way of
# the installer (release/install.sh), in folders that have a space in their names.
#
#   release/install_smoke.sh dist/Cursio-0.1.0-alpha.15-arm64.dmg [--run] [--rev COMMIT]
#
# The image and the .sha256 beside it are copied into a folder of their own, and the line of the guide (`shasum -a 256 -c`) is run there. Then release/check_dmg.sh looks
# at the image, the app is dragged out of it (`ditto`, as the drag copies it) and the installer is run on that folder into a prefix of its own, as it is run when a person is
# given the folder. Both copies are asked: signed (`codesign --verify --deep --strict`), for Apple silicon alone, the identifier of Cursio, the version that the image is called
# for, macOS 15.0 as the oldest; and the installed one: no quarantine mark, and the very files of the dragged one. A second run says that it reinstalled. An image cut in half
# and an image with a byte more, each with the sum of the whole one, are refused in one sentence, the app that was there is as it was and nothing is left. --uninstall removes the one app and
# nothing else.
#
# --run asks the installed program for `--version` and `--build` (no window opens, and the HOME is a folder of its own), and --rev COMMIT says which commit the build must be of: a
# build of a tree with changes is not. Without --run the program of the image is never started.
#
# What Cursio's files and the installer make is in one temporary folder, which is removed at the end: nothing in /Applications, in ~/Applications or in the HOME of the person who runs
# this (the tools of macOS that it uses keep their own caches in that HOME, python3 for one, as they always do). The installer is always given --prefix and a HOME of its own. It
# needs a Mac with Apple silicon and macOS 15 or newer, because the program in the image is for that, and only what macOS has. Exit 0 when every check holds, 1 at the first that does not.
set -eu

n=0
die() { echo "install_smoke.sh: FAIL $*" >&2; exit 1; }
ok() { n=$((n + 1)); echo "install_smoke.sh: ok   $*"; }

here=$(cd "$(dirname "$0")" && pwd)
dmg=""
run=0
rev=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --run) run=1 ;;
        --rev)
            [ "$#" -ge 2 ] || die "--rev needs a commit"
            rev="$2"
            shift
            ;;
        -*) die "I do not know the word $1 (usage: install_smoke.sh Cursio-VERSION-arm64.dmg [--run] [--rev COMMIT])" ;;
        *)
            [ -z "$dmg" ] || die "one image at a time"
            dmg="$1"
            ;;
    esac
    shift
done
[ -z "$rev" ] || [ "$run" = 1 ] || die "--rev is read from the program of the image, so it needs --run"

[ "$(uname -s)" = "Darwin" ] || die "this is a thing of macOS (hdiutil)"
[ -n "$dmg" ] && [ -f "$dmg" ] || die "usage: install_smoke.sh Cursio-VERSION-arm64.dmg [--run] [--rev COMMIT]   (the image is a file)"
[ "$(uname -m)" = "arm64" ] || die "this needs a Mac with Apple silicon: the program in the image is for it"
[ "$(id -u)" != 0 ] || die "do not run this as root"
major=$(sw_vers -productVersion | cut -d. -f1)
case "$major" in
    "" | *[!0-9]*) die "I cannot read the version of macOS" ;;
esac
[ "$major" -ge 15 ] || die "this needs macOS 15 or newer: the app in the image asks for it"
dmg="$(cd "$(dirname "$dmg")" && pwd -P)/$(basename "$dmg")"
name=$(basename "$dmg")
case "$name" in
    Cursio-*-arm64.dmg) ;;
    *) die "the image is called $name, and this looks at Cursio-VERSION-arm64.dmg" ;;
esac
version=${name#Cursio-}
version=${version%-arm64.dmg}
[ -f "$dmg.sha256" ] || die "there is no $name.sha256 beside the image"

work=$(mktemp -d "${TMPDIR:-/tmp}/install-smoke.XXXXXX")
down="$work/Down loads"    # the files of the release, as a person keeps them
hand="$work/By hand"       # the app as the drag copies it
apps="$work/Apps x"        # where the installer puts it
home="$work/home"          # the HOME of the installer and of the program
tdir="$work/tmp"           # the TMPDIR of the installer: it must be empty when the installer has ended
mnt="$work/mnt"
mounted=""
mkdir -p "$down" "$hand" "$home" "$tdir" "$mnt"
detach() {
    [ -n "$mounted" ] || return 0
    k=0
    until hdiutil detach "$mounted" -quiet > /dev/null 2>&1; do
        k=$((k + 1))
        if [ "$k" -ge 4 ]; then hdiutil detach "$mounted" -force -quiet > /dev/null 2>&1 || true; break; fi
        sleep 2
    done
    mounted=""
}
cleanup() { detach; rm -rf "$work"; }
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

field() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist" 2> /dev/null; }
not_attached() { ! hdiutil info | grep -qF "$(basename "$work")"; }
has_mark() { xattr -r "$1" 2> /dev/null | grep -qF com.apple.quarantine; }

# installer FOLDER WORDS...: release/install.sh over the files of FOLDER, with a HOME and a temporary folder of its own and the prefix that it is always given. Its
# status is in $rc, and its words in $work/out and $work/err.
installer() {
    folder="$1"
    shift
    rc=0
    : > "$work/out"
    : > "$work/err"
    env -u CURSIO_INSTALL_REPO -u CURSIO_INSTALL_UNAME -u CURSIO_INSTALL_OSVER HOME="$home" TMPDIR="$tdir" CURSIO_INSTALL_BASE="file://$folder" \
        sh "$here/install.sh" "$@" --prefix "$apps" > "$work/out" 2> "$work/err" || rc=$?
}

# is_cursio APP LABEL: the app is what the release says it is.
is_cursio() {
    codesign --verify --deep --strict "$1" > /dev/null 2> "$work/cs" || { cat "$work/cs" >&2; die "$2: the signature does not hold"; }
    [ "$(field "$1" CFBundleIdentifier)" = "dev.cursio.terminal" ] || die "$2: the identifier is not Cursio's"
    [ "$(field "$1" CFBundleShortVersionString)" = "$version" ] || die "$2: the version in its Info.plist is $(field "$1" CFBundleShortVersionString), and the image is called for $version"
    [ "$(field "$1" LSMinimumSystemVersion)" = "15.0" ] || die "$2: it does not ask for macOS 15.0 as the oldest"
    program="$1/Contents/MacOS/$(field "$1" CFBundleExecutable)"
    [ "$(lipo -archs "$program" 2> /dev/null)" = "arm64" ] || die "$2: the program is not for Apple silicon alone ($(lipo -archs "$program" 2>&1))"
    ok "$2: signed, Cursio's identifier, version $version, macOS 15.0 at the oldest, Apple silicon alone"
}

# the same copy of the app as the drag made, and nothing else in the prefix
as_dragged() {
    diff -r "$hand/Cursio.app" "$apps/Cursio.app" > /dev/null 2>&1 || die "$1: the app in the prefix is not the one that the drag copied"
    [ "$(ls -A "$apps")" = "Cursio.app" ] || die "$1: the prefix holds something else than the app"
    [ -z "$(ls -A "$tdir")" ] || die "$1: the installer left something in its temporary folder"
    not_attached || die "$1: the image is still attached"
}

# refused WHAT FOLDER: the installer is given FOLDER over the app that is there, and ends with status 1 in ONE sentence on stderr that names the checksum, and the app
# is as it was.
refused() {
    installer "$2"
    [ "$rc" = 1 ] || die "$1: the installer ended with status $rc and not 1"
    { [ "$(wc -l < "$work/err" | tr -d ' ')" = 1 ] && grep -qF "checksum" "$work/err"; } || die "$1: it did not say in one sentence that the checksum is not the release's: $(cat "$work/err")"
    [ ! -s "$work/out" ] || die "$1: it said something on its output"
    as_dragged "$1"
    ok "$1: refused in one sentence, the app as it was, nothing left"
}

cp "$dmg" "$dmg.sha256" "$down/"
printf '%s\n' "$version" > "$down/latest"
(cd "$down" && shasum -a 256 -c "$name.sha256") > "$work/sum" 2>&1 || { cat "$work/sum" >&2; die "the line of the guide, shasum -a 256 -c $name.sha256, does not say OK in a folder with a space in its name"; }
grep -qF "$name: OK" "$work/sum" || die "the line of the guide does not say OK for $name: $(cat "$work/sum")"
ok "shasum -a 256 -c $name.sha256 says OK, in a folder with a space in its name"

sh "$here/check_dmg.sh" "$down/$name" > "$work/check" 2>&1 || { tail -n 15 "$work/check" >&2; die "release/check_dmg.sh does not accept the image"; }
ok "release/check_dmg.sh: $(grep -c 'check_dmg.sh: ok' "$work/check") of its checks hold"

hdiutil attach "$down/$name" -readonly -noverify -nobrowse -noautoopen -mountpoint "$mnt" > /dev/null 2>&1 || die "the image would not open"
mounted="$mnt"
[ -d "$mnt/Cursio.app" ] || die "the image has no Cursio.app in it"
ditto "$mnt/Cursio.app" "$hand/Cursio.app" || die "the app could not be copied out of the image"
detach
not_attached || die "the image is still attached after it was let go"
is_cursio "$hand/Cursio.app" "the app as the drag copies it"

installer "$down"
[ "$rc" = 0 ] || die "the installer ended with status $rc: $(cat "$work/err")"
grep -qF "Installed Cursio $version in $apps/Cursio.app" "$work/out" || die "the installer did not say that it installed $version in $apps/Cursio.app: $(cat "$work/out")"
[ ! -s "$work/err" ] || die "the installer said something on stderr: $(cat "$work/err")"
is_cursio "$apps/Cursio.app" "the app that the installer put in a prefix with a space in its name"
! has_mark "$apps/Cursio.app" || die "the installed app carries the quarantine mark"
as_dragged "the installed app"
[ -z "$(ls -A "$home")" ] || die "the installer wrote in the HOME that it was given: $(ls -A "$home")"
ok "installed from the folder's own file latest: no quarantine mark, the files of the dragged copy, nothing left, the HOME untouched"

installer "$down" --version "$version"
[ "$rc" = 0 ] || die "the second run ended with status $rc: $(cat "$work/err")"
grep -qF "Reinstalled Cursio $version in $apps/Cursio.app" "$work/out" || die "the second run did not say that it reinstalled $version: $(cat "$work/out")"
as_dragged "the second run"
! has_mark "$apps/Cursio.app" || die "the second run left the quarantine mark"
ok "a second run with --version says that it reinstalled, and leaves the same app"

if [ "$run" = 1 ]; then
    exe="$apps/Cursio.app/Contents/MacOS/$(field "$apps/Cursio.app" CFBundleExecutable)"
    said=$(HOME="$home" TMPDIR="$tdir" "$exe" --version) || die "the installed program does not answer --version"
    [ "$said" = "cursio $version" ] || die "the installed program says '$said' for --version, and the image is called for $version"
    built=$(HOME="$home" TMPDIR="$tdir" "$exe" --build) || die "the installed program does not answer --build"
    ok "the installed program says '$said' and that it is of build $built"
    if [ -n "$rev" ]; then
        case "$built" in
            *+*) die "the build is of a tree with changes: $built" ;;
        esac
        case "$rev" in
            "$built"*) ;;
            *) case "$built" in "$rev"*) ;; *) die "the build is $built, and the commit asked for is $rev" ;; esac ;;
        esac
        ok "the build $built is of the commit $rev"
    fi
fi

size=$(wc -c < "$dmg" | tr -d ' ')
mkdir -p "$work/Cut in half" "$work/One byte more"
head -c $((size / 2)) "$dmg" > "$work/Cut in half/$name"
cp "$dmg" "$work/One byte more/$name"
printf 'x' >> "$work/One byte more/$name"
for d in "Cut in half" "One byte more"; do
    cp "$dmg.sha256" "$work/$d/"
    printf '%s\n' "$version" > "$work/$d/latest"
done
refused "an image cut in half, with the sum of the whole one" "$work/Cut in half"
refused "an image with one byte more, with the sum of the whole one" "$work/One byte more"

installer "$down" --uninstall
[ "$rc" = 0 ] || die "--uninstall ended with status $rc: $(cat "$work/err")"
grep -qF "Removed $apps/Cursio.app" "$work/out" || die "--uninstall did not say that it removed the app: $(cat "$work/out")"
[ -z "$(ls -A "$apps")" ] || die "--uninstall left something in the prefix: $(ls -A "$apps")"
[ -d "$hand/Cursio.app" ] || die "--uninstall touched the copy that is not in the prefix"
[ -z "$(ls -A "$tdir")" ] || die "--uninstall left something in its temporary folder"
ok "--uninstall removed the app and nothing else"

echo "install_smoke.sh: $n checks hold for $name"
echo "install_smoke.sh: not tried here: the first open through Gatekeeper on a Mac that has never seen Cursio, an image that a browser saved (it carries the quarantine mark), the window of the app, and an Intel Mac"
