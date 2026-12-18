#!/bin/sh
# The cases of release/speech_package.sh and of the opt-in that bundle.sh has for it (CURSIO_SPEECH_PROGRAM), on stand-in programs. The stand-in of the approved program is a real
# Mach-O that clang makes, linked for macOS 26.0 as the approved one is: it names the release and the commit that pins.json says, links only what macOS has, and would write a file if
# anyone ran it, so that the last case can say that no program was run. Its size and its digest stand in a copy of pins.json, and the other programs are the ways a file can be wrong:
# not there, a folder, a link, empty, text, a Windows program, a Linux one, Intel, both CPUs, one that links a library of its own, one that says another release, one linked for a macOS
# that is newer than the pinned minimum, one cut short, one with a byte changed and one with a byte more. The licence texts are the real ones of release/speech_licences, and a case
# changes or takes away one in a copy. bundle.sh runs from a copy of the little it needs (a stand-in `cargo` writes the program of Cursio), so a case can say that it refuses before it
# builds, that a release refuses, that the Windows program is looked at on its own, that the app is handed to the signature with the program in it, and that a build with no word of it is
# the build that it was.
#
# Only stand-ins stand for the tools that do something or say something that depends on the Mac that runs the test: `codesign` (it signs nothing, writes down what it was asked, and fails
# for a file under Contents/MacOS that is not a program, as the real one does), `strip` (it does nothing), `sw_vers` (it says the macOS that a case names: 15, the minimum 26.0, newer,
# or nothing) and, for the cases of a program that does not say what it was linked for, `otool -l`. No program is linked again (CURSIO_LINK_SDK=0), no real build is made, nothing is
# installed, signed or stripped, and nothing is run but the tools that look. The macOS of the Mac that runs the test is never asked, so the cases are the same on macOS 15 and on 26.
#
#   sh release/speech_package_test.sh [REPO]     prints one line for each case, and exits 1 when one went the wrong way
#
# REPO is another checkout of the repository (to see a case fail on an older script). Without clang the test says so and stops with 0: it has nothing to make a program with.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=${1:-$(dirname "$here")}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/speech-package.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0
runs=0

if ! command -v clang >/dev/null 2>&1 || ! command -v lipo >/dev/null 2>&1 || ! command -v plutil >/dev/null 2>&1; then
    echo "SKIPPED: clang, lipo and plutil are needed to make the stand-in programs"
    exit 0
fi
for needed in release/speech_package.sh release/speech_licences/LICENSE tools/speech_compare/pins.json bundle.sh icon/put_icon.sh; do
    [ -f "$repo/$needed" ] || { echo "speech_package_test.sh: $repo/$needed is not there"; exit 1; }
done

# ---- the stand-ins for the tools that sign, strip and say the macOS of this Mac. None of the three is ever the real one here, and they are first on the PATH for every call below.
mkdir -p "$tmp/bin"
export MACOS_SAYS="$tmp/macos-says"
export FAKE_LOAD_COMMANDS="$tmp/fake-load-commands"
# macos VERSION: the stand-in `sw_vers` says VERSION from now on (a text that is no version is a Mac that says something that is none); nomacos: it says nothing and fails.
macos() { printf '%s\n' "$1" > "$MACOS_SAYS"; }
nomacos() { rm -f "$MACOS_SAYS"; }
macos 26.5.1
# As the real one does in the compatibility mode (SYSTEM_VERSION_COMPAT=1), it says 10.16 for a macOS of 11 and newer.
cat > "$tmp/bin/sw_vers" <<'FAKE'
#!/bin/sh
[ "${1:-}" = -productVersion ] && [ -f "$MACOS_SAYS" ] || exit 1
if [ "${SYSTEM_VERSION_COMPAT:-}" = 1 ]; then echo 10.16; exit 0; fi
cat "$MACOS_SAYS"
FAKE
# It signs nothing. It writes down what it was asked and what stood in MacOS then, and it fails for a file under Contents/MacOS that is not a program, as the real one does: it takes
# every file there for code to sign, which is why the licence texts are in Resources.
cat > "$tmp/bin/codesign" <<'FAKE'
#!/bin/sh
for app; do :; done
echo "$* | $(ls -A "$app/Contents/MacOS" 2>/dev/null | tr '\n' ' ')| $(find "$app/Contents/MacOS" -type f 2>/dev/null | wc -l | tr -d ' ')" >> "${SIGNS:-/dev/null}"
find "$app/Contents/MacOS" -type f 2>/dev/null | while read -r code; do
    lipo -archs "$code" >/dev/null 2>&1 || { echo "$code: code object is not signed at all" >&2; exit 1; }
done
FAKE
cat > "$tmp/bin/strip" <<'FAKE'
#!/bin/sh
echo "$*" >> "${STRIPS:-/dev/null}"
FAKE
# The real otool, except that `otool -l` says what is in $FAKE_LOAD_COMMANDS while that file is there: the load commands of a program that clang will not write.
cat > "$tmp/bin/otool" <<'FAKE'
#!/bin/sh
if [ "${1:-}" = -l ] && [ -f "${FAKE_LOAD_COMMANDS:-/nonexistent}" ]; then cat "$FAKE_LOAD_COMMANDS"; exit 0; fi
exec /usr/bin/otool "$@"
FAKE
chmod +x "$tmp/bin/sw_vers" "$tmp/bin/codesign" "$tmp/bin/strip" "$tmp/bin/otool"
PATH="$tmp/bin:$PATH"
export PATH
# A call that would reach the real tool stops the test here, before any case: nothing in this test signs, strips or asks the Mac for its macOS.
for tool in sw_vers codesign strip otool; do
    [ "$(command -v "$tool")" = "$tmp/bin/$tool" ] || { echo "speech_package_test.sh: $tool is not the stand-in ($(command -v "$tool" || echo none))"; exit 1; }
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

# lacks NAME TEXT WORD: the text does not say the word.
lacks() {
    case "$2" in
        *"$3"*) expect "$1" "it says: $2" "a text without '$3'" ;;
        *) expect "$1" yes yes ;;
    esac
}

# ---- the stand-ins
standin="$tmp/standin"
mkdir -p "$standin"
mark="$tmp/ran"
# The approved program: it says the release and the commit, and it leaves $mark if it is run. Another release, and one that links a library of its own.
cat > "$tmp/program.c" <<'C'
#include <stdio.h>
#ifndef RELEASE
#define RELEASE "0.6.0"
#define COMMIT "fcdf11c"
#endif
int main(void) {
    FILE *mark = fopen(MARK, "w");
    if (mark) { fputs("ran", mark); fclose(mark); }
    puts(RELEASE);
    puts(COMMIT);
    return 0;
}
C
printf 'int extra(void) { return 1; }\n' > "$tmp/extra.c"
# A clang that will not write a macOS that its SDK does not know of is no toolchain for the cases below: the test says so and stops with 0, as it does for a Mac with no clang.
printf 'int main(void) { return 0; }\n' > "$tmp/probe.c"
if ! clang -arch arm64 -mmacosx-version-min=27.0 -o "$tmp/probe" "$tmp/probe.c" >/dev/null 2>&1; then
    echo "SKIPPED: this clang does not link a program for a macOS that is newer than its SDK, which the stand-ins need"
    exit 0
fi
# What the approved program says it was linked for (`minos 26.0`): every stand-in says it as well, but the two that are linked for another macOS to show what is held to the number.
macos_26='-mmacosx-version-min=26.0'
clang -arch arm64 $macos_26 -dynamiclib -install_name '@rpath/libextra.dylib' -o "$tmp/libextra.dylib" "$tmp/extra.c"
printf '#include <stdio.h>\nint extra(void);\nint main(void) { FILE *mark = fopen(MARK, "w"); if (mark) { fclose(mark); } puts("0.6.0"); puts("fcdf11c"); return extra(); }\n' > "$tmp/linked.c"
clang -arch arm64 $macos_26 -DMARK="\"$mark\"" -o "$standin/good" "$tmp/program.c"
clang -arch x86_64 $macos_26 -DMARK="\"$mark\"" -o "$standin/intel" "$tmp/program.c"
lipo -create "$standin/good" "$standin/intel" -output "$standin/both"
clang -arch arm64 $macos_26 -DMARK="\"$mark\"" '-DRELEASE="0.7.0"' '-DCOMMIT="abcdef1"' -o "$standin/other_release" "$tmp/program.c"
clang -arch arm64 $macos_26 -DMARK="\"$mark\"" -o "$standin/linked" "$tmp/linked.c" -L"$tmp" -lextra
# The approved program as it would be if it were linked for macOS 27.0 (newer than what pins.json holds it to), and for macOS 15.0 (older: it asks for less than that).
clang -arch arm64 -mmacosx-version-min=27.0 -DMARK="\"$mark\"" -o "$standin/future" "$tmp/program.c"
clang -arch arm64 -mmacosx-version-min=15.0 -DMARK="\"$mark\"" -o "$standin/older" "$tmp/program.c"
minos_of_standin() { /usr/bin/otool -l "$1" | awk '/LC_BUILD_VERSION/{f=1} f&&$1=="minos"{print $2; exit}'; }
if [ "$(minos_of_standin "$standin/good")" != 26.0 ] || [ "$(minos_of_standin "$standin/future")" != 27.0 ] || [ "$(minos_of_standin "$standin/older")" != 15.0 ]; then
    echo "SKIPPED: this clang does not write the macOS that a stand-in is linked for (minos 26.0, 27.0 and 15.0 are wanted)"
    exit 0
fi
printf 'MZ the program of a Windows computer\n' > "$standin/windows.exe"
printf '\177ELF a program for Linux\n' > "$standin/linux"
printf 'a page that a download kept in place of the program\n' > "$standin/page.html"
: > "$standin/empty"
head -c "$(( $(wc -c < "$standin/good") / 2 ))" "$standin/good" > "$standin/cut"
# One byte of the middle changed (the next value, so that it is never the same), and one byte more.
middle=$(( $(wc -c < "$standin/good") / 2 ))
old=$(od -An -tu1 -j "$middle" -N 1 "$standin/good" | tr -d ' ')
cp "$standin/good" "$standin/changed"
printf "\\$(printf '%03o' $(( (old + 1) % 256 )))" | dd of="$standin/changed" bs=1 seek="$middle" conv=notrunc 2>/dev/null
cp "$standin/good" "$standin/longer"
printf 'x' >> "$standin/longer"
ln -s good "$standin/link"
mkdir "$standin/folder"

# The pins: the real ones, with the program of a stand-in in the place of the approved one.
pins_for() {
    cp "$repo/tools/speech_compare/pins.json" "$2"
    plutil -replace engine.checked_on_macos.binary_bytes -integer "$(wc -c < "$1" | tr -d ' ')" "$2"
    plutil -replace engine.checked_on_macos.binary_sha256 -string "$(shasum -a 256 "$1" | cut -d' ' -f1)" "$2"
}
pins_for "$standin/good" "$tmp/pins-good.json"
pins_for "$standin/other_release" "$tmp/pins-other-release.json"
pins_for "$standin/future" "$tmp/pins-future.json"
pins_for "$standin/older" "$tmp/pins-older.json"

# repo NAME PINS: a copy of what the script and bundle.sh read, with those pins: the scripts, the licence texts, and the little that bundle.sh needs to make an app.
repo_of() { echo "$tmp/repo-$1"; }
make_repo() {
    dir=$(repo_of "$1")
    mkdir -p "$dir/release" "$dir/tools/speech_compare" "$dir/icon"
    cp "$repo/bundle.sh" "$repo/Cargo.toml" "$dir/"
    cp "$repo/icon/put_icon.sh" "$repo/icon/AppIcon.icns" "$repo/icon/AppIconDark.icns" "$dir/icon/"
    cp "$repo/release/speech_package.sh" "$dir/release/"
    cp -R "$repo/release/speech_licences" "$dir/release/"
    cp "$2" "$dir/tools/speech_compare/pins.json"
}
make_repo good "$tmp/pins-good.json"
make_repo other "$tmp/pins-other-release.json"
make_repo future "$tmp/pins-future.json"
make_repo older "$tmp/pins-older.json"

# check REPO FILE: the script of that copy looks at FILE. Sets rc and said.
check() {
    rc=0
    said=$(sh "$(repo_of "$1")/release/speech_package.sh" check "$2" 2>&1) || rc=$?
}

# ---- the program is looked at, and refused when it is not the approved one
check good "$standin/good"
expect "the approved program: accepted" "$rc" 0
has "the approved program: it says what was looked at" "$said" "transcribe-cli is the program that was approved: arm64, release 0.6.0, commit fcdf11c"
has "the approved program: it says that the four licence texts are the pinned ones" "$said" "its 4 licence texts are the pinned ones"
has "the approved program: it says what the program was linked for, and what the app holds it to" "$said" "it was linked for macOS 26.0 or newer, and the app holds it to macOS 26.0 or newer"
has "the approved program: it says the macOS that this Mac has" "$said" "this Mac has macOS 26.5.1"
has "the approved program: the note says that nothing was run" "$said" "this check did not run it"
expect "the approved program: it was not run" "$([ -e "$mark" ] && echo ran || echo "not run")" "not run"

check good "$tmp/there-is-no-such-file"
expect "a file that is not there: refused" "$rc" 1
has "a file that is not there: it says so" "$said" "is not there"
check good "$standin/folder"
expect "a folder: refused" "$rc" 1
has "a folder: it says it is not a file" "$said" "is not a file"
check good "$standin/link"
expect "a link to the approved program: refused" "$rc" 1
has "a link: it asks for the file itself" "$said" "is a link: name the file itself"
check good "$standin/empty"
expect "an empty file: refused" "$rc" 1
has "an empty file: it is not a program of a Mac" "$said" "is not a program of a Mac"
check good "$standin/page.html"
expect "a page of text: refused" "$rc" 1
has "a page of text: it is not a program of a Mac" "$said" "is not a program of a Mac"
check good "$standin/windows.exe"
expect "the program of a Windows computer: refused" "$rc" 1
has "the program of a Windows computer: it is not a program of a Mac" "$said" "is not a program of a Mac"
check good "$standin/linux"
expect "a program for Linux: refused" "$rc" 1
check good "$standin/intel"
expect "a program for Intel Macs: refused" "$rc" 1
has "a program for Intel Macs: it says which CPU" "$said" "is for x86_64, and the program that was approved is for arm64 alone"
check good "$standin/both"
expect "a program for both CPUs: refused" "$rc" 1
has "a program for both CPUs: it says which" "$said" "is for x86_64 arm64"
check good "$standin/linked"
expect "a program that links a library of its own: refused" "$rc" 1
has "a program that links a library of its own: it names the library" "$said" "links @rpath/libextra.dylib, which macOS has not"
check other "$standin/other_release"
expect "a program of another release, though its size and digest are the pinned ones: refused" "$rc" 1
has "a program of another release: it says which release and commit were approved" "$said" "does not say release 0.6.0 of commit fcdf11c"
check good "$standin/other_release"
expect "a program of another release, against the pins of the approved one: refused" "$rc" 1
check good "$standin/cut"
expect "a program cut in half: refused" "$rc" 1
lacks "a program cut in half: it is not said to be the approved one" "$said" "is the program that was approved"
check good "$standin/changed"
expect "a program with one byte changed: refused" "$rc" 1
has "a program with one byte changed: it names the digest" "$said" "is not the program that was approved: its SHA-256 is"
check good "$standin/longer"
expect "a program with one byte more: refused" "$rc" 1
has "a program with one byte more: it says the size" "$said" "bytes, and the program that was approved is $(wc -c < "$standin/good" | tr -d ' ')"
rc=0
said=$(sh "$(repo_of good)/release/speech_package.sh" check 2>&1) || rc=$?
expect "no program named: a usage line, exit 2" "$rc" 2
rc=0
said=$(sh "$(repo_of good)/release/speech_package.sh" 2>&1) || rc=$?
expect "no command: a usage line, exit 2" "$rc" 2

# The pins and the texts that the script reads are checked as well: a pins file or a text that is not what it says stops it, and the program is not run.
make_repo nonotices "$tmp/pins-good.json"
plutil -remove engine.notices "$(repo_of nonotices)/tools/speech_compare/pins.json"
check nonotices "$standin/good"
expect "pins that name no licence texts: refused" "$rc" 1
has "pins that name no licence texts: it says what is missing" "$said" "does not say engine.notices.files"
make_repo nosha "$tmp/pins-good.json"
plutil -replace engine.checked_on_macos.binary_sha256 -string "not-a-digest" "$(repo_of nosha)/tools/speech_compare/pins.json"
check nosha "$standin/good"
expect "pins with no real digest for the program: refused" "$rc" 1
rm "$(repo_of good)/tools/speech_compare/pins.json"
check good "$standin/good"
expect "no pins file: refused" "$rc" 1
cp "$tmp/pins-good.json" "$(repo_of good)/tools/speech_compare/pins.json"
rm "$(repo_of good)/release/speech_licences/LICENSE-ggml"
check good "$standin/good"
expect "a licence text that is not there: refused" "$rc" 1
has "a licence text that is not there: it names it" "$said" "the licence text LICENSE-ggml is not in"
cp "$repo/release/speech_licences/LICENSE-ggml" "$(repo_of good)/release/speech_licences/LICENSE-ggml"
printf ' ' >> "$(repo_of good)/release/speech_licences/LICENSE-miniz"
check good "$standin/good"
expect "a licence text with a byte more: refused" "$rc" 1
has "a licence text with a byte more: it says it is not the pinned one" "$said" "the licence text LICENSE-miniz in"
cp "$repo/release/speech_licences/LICENSE-miniz" "$(repo_of good)/release/speech_licences/LICENSE-miniz"
mv "$(repo_of good)/release/speech_licences/LICENSE" "$tmp/LICENSE.kept"
ln -s "$tmp/LICENSE.kept" "$(repo_of good)/release/speech_licences/LICENSE"
check good "$standin/good"
expect "a licence text that is a link: refused" "$rc" 1
rm "$(repo_of good)/release/speech_licences/LICENSE"
cp "$repo/release/speech_licences/LICENSE" "$(repo_of good)/release/speech_licences/LICENSE"
check good "$standin/good"
expect "everything put back: accepted again" "$rc" 0

# The texts in the repository are the ones that pins.json pins, and the program that is approved is the one that the pins of the repository say: what a person runs it against.
for name in $(cd "$repo/release/speech_licences" && ls); do
    pinned=$(plutil -p "$repo/tools/speech_compare/pins.json" | grep -c "\"name\" => \"$name\"" || true)
    expect "the licence text $name is one that pins.json names" "$pinned" 1
done
rc=0
said=$(sh "$repo/release/speech_package.sh" check "$standin/good" 2>&1) || rc=$?
expect "the real pins do not take a stand-in for the approved program" "$rc" 1
has "the real pins hold the approved program to macOS 26.0: the number is in them" "$(plutil -extract engine.checked_on_macos.minimum_system raw -o - "$repo/tools/speech_compare/pins.json")" "26.0"

# ---- the system: macOS does not hold a program to the macOS that it says (a program that says `minos 26.0` starts on an older Mac all the same), so the script does. The program is held to
# the minimum that pins.json says (26.0), the one that src/speech/local/pins.rs holds the app to, and the Mac that puts it in an app must have that macOS or a newer one.
# The program: it must say a macOS, and not a newer one than the minimum. One that asks for less (macOS 15.0) is held to the minimum all the same.
check future "$standin/future"
expect "a program linked for macOS 27.0, newer than the minimum of pins.json (26.0), though its size and digest are the pinned ones: refused" "$rc" 1
has "a program linked for a newer macOS: it says which, and what pins.json holds it to" "$said" "was linked for macOS 27.0 or newer, and tools/speech_compare/pins.json holds it to macOS 26.0"
lacks "a program linked for a newer macOS: it is not said to be the approved one" "$said" "is the program that was approved"
check older "$standin/older"
expect "a program linked for macOS 15.0 asks for less than the minimum: accepted" "$rc" 0
has "a program linked for macOS 15.0: it says what the app holds it to all the same" "$said" "it was linked for macOS 15.0 or newer, and the app holds it to macOS 26.0 or newer"
make_repo lowmin "$tmp/pins-good.json"
plutil -replace engine.checked_on_macos.minimum_system -string 15.0 "$(repo_of lowmin)/tools/speech_compare/pins.json"
check lowmin "$standin/good"
expect "pins that hold the program to macOS 15.0, which is older than it was linked for: refused" "$rc" 1
has "pins that hold the program to an older macOS: it says which" "$said" "was linked for macOS 26.0 or newer, and tools/speech_compare/pins.json holds it to macOS 15.0"
make_repo nomin "$tmp/pins-good.json"
plutil -remove engine.checked_on_macos.minimum_system "$(repo_of nomin)/tools/speech_compare/pins.json"
check nomin "$standin/good"
expect "pins that say no minimum system: refused" "$rc" 1
has "pins that say no minimum system: it says what is missing" "$said" "does not say engine.checked_on_macos.minimum_system"
make_repo badmin "$tmp/pins-good.json"
plutil -replace engine.checked_on_macos.minimum_system -string "twenty-six" "$(repo_of badmin)/tools/speech_compare/pins.json"
check badmin "$standin/good"
expect "pins whose minimum system is no version: refused" "$rc" 1
has "pins whose minimum system is no version: it says so" "$said" "has no version at engine.checked_on_macos.minimum_system"
# A program that does not say what it was linked for (its load commands, as a stand-in `otool -l` says them: clang writes no such program) is not known to start anywhere.
fake_load() { printf '%s\n' "$1" > "$FAKE_LOAD_COMMANDS"; }
fake_load "Load command 9
      cmd LC_VERSION_MIN_MACOSX
  cmdsize 16
  version 10.13
      sdk 10.13"
check good "$standin/good"
expect "a program with no minos (the old form of the field): refused" "$rc" 1
has "a program with no minos: it says that it does not say what it was linked for" "$said" "does not say which macOS it was linked for"
fake_load "      cmd LC_BUILD_VERSION
    minos tomorrow
      sdk 26.2"
check good "$standin/good"
expect "a program whose minos is no version: refused" "$rc" 1
has "a program whose minos is no version: it says the same" "$said" "does not say which macOS it was linked for"
fake_load "      cmd LC_BUILD_VERSION
    minos 26.1
      sdk 26.2"
check good "$standin/good"
expect "a program linked for macOS 26.1, one step above the minimum: refused" "$rc" 1
has "a program linked for macOS 26.1: it says which" "$said" "was linked for macOS 26.1 or newer, and tools/speech_compare/pins.json holds it to macOS 26.0"
fake_load "      cmd LC_BUILD_VERSION
    minos 26.0.9
      sdk 26.2"
check good "$standin/good"
expect "a program linked for macOS 26.0.9: a patch number does not decide, accepted" "$rc" 0
rm -f "$FAKE_LOAD_COMMANDS"
check good "$standin/good"
expect "the real load commands again: accepted" "$rc" 0

# This Mac, as the stand-in `sw_vers` says it: macOS 15 and older refuse, the minimum and newer accept, and a Mac that does not say a version is not known, so it refuses as well.
for says in 26.0 26.0.1 26.1 26.5.1 27.0 40.1; do
    macos "$says"
    check good "$standin/good"
    expect "macOS $says on this Mac, the minimum or newer: accepted" "$rc" 0
    has "macOS $says: it says the macOS that this Mac has" "$said" "this Mac has macOS $says;"
done
for says in 15.0 15.6 15.6.1 15.99 14.7.2 25.9 10.16; do
    macos "$says"
    check good "$standin/good"
    expect "macOS $says on this Mac, older than the minimum: refused" "$rc" 1
    has "macOS $says: it says which macOS this Mac has, and what the program is held to" "$said" "this Mac has macOS $says, and the program that was approved is held to macOS 26.0 or newer"
    lacks "macOS $says: it is not said to be the approved one" "$said" "is the program that was approved"
done
for says in "" 26 26.x "macOS 26.0" "26.0 beta" tomorrow 26.0.1.2 -26.0; do
    macos "$says"
    check good "$standin/good"
    expect "a Mac that says '$says', which is no version: refused, as a Mac that is not known" "$rc" 1
    has "a Mac that says '$says': it says that it did not say which macOS" "$said" "this Mac did not say which macOS it has"
done
nomacos
check good "$standin/good"
expect "a Mac whose sw_vers fails: refused, as a Mac that is not known" "$rc" 1
has "a Mac whose sw_vers fails: it says that it did not say which macOS" "$said" "this Mac did not say which macOS it has"
# A shell in the compatibility mode is told by sw_vers that every macOS from 11 on is 10.16: the script asks for the real one, so macOS 26.5.1 is not an old Mac there.
macos 26.5.1
SYSTEM_VERSION_COMPAT=1
export SYSTEM_VERSION_COMPAT
check good "$standin/good"
expect "a shell in the compatibility mode on macOS 26.5.1: the real macOS is asked, accepted" "$rc" 0
unset SYSTEM_VERSION_COMPAT
expect "the stand-in sw_vers is the one that is used, not the Mac that runs this test: the real macOS is not asked" "$(sw_vers -productVersion)" "26.5.1"
# The stand-in codesign fails for a text under Contents/MacOS, as the real one does: it is why the licence texts are in Resources.
mkdir -p "$tmp/codesign-app/Contents/MacOS"
cp "$standin/good" "$tmp/codesign-app/Contents/MacOS/cursio"
rc=0
codesign --force --sign - "$tmp/codesign-app" >/dev/null 2>&1 || rc=$?
expect "the stand-in codesign signs a program under Contents/MacOS" "$rc" 0
cp "$repo/release/speech_licences/LICENSE" "$tmp/codesign-app/Contents/MacOS/LICENSE"
rc=0
codesign --force --sign - "$tmp/codesign-app" >/dev/null 2>&1 || rc=$?
expect "the stand-in codesign fails for a text under Contents/MacOS, as the real one does" "$rc" 1
rm -rf "$tmp/codesign-app"

# ---- put: what is in the app is the program and its texts, and nothing is left behind when it stops
app_of() { echo "$tmp/app-$1"; }
make_app() {
    mkdir -p "$(app_of "$1")/Contents/MacOS" "$(app_of "$1")/Contents/Resources"
    cp "$standin/good" "$(app_of "$1")/Contents/MacOS/cursio"
}
put() {
    rc=0
    said=$(sh "$(repo_of "$1")/release/speech_package.sh" put "$2" "$(app_of "$3")" 2>&1) || rc=$?
}
folder_of() { echo "$(app_of "$1")/Contents/MacOS/speech"; }
texts_of() { echo "$(app_of "$1")/Contents/Resources/speech"; }
listing() { ls -A "$1" 2>/dev/null | tr '\n' ' '; }
TEXTS="LICENSE LICENSE-ggml LICENSE-miniz LICENSE-silero_vad "
both_there() { [ -e "$(folder_of "$1")" ] || [ -e "$(texts_of "$1")" ] && echo folder || echo none; }

make_app one
put good "$standin/good" one
expect "put: the approved program goes in the app" "$rc" 0
expect "put: the folder of the program holds the program and nothing else" "$(listing "$(folder_of one)")" "transcribe-cli "
expect "put: the folder of the licence texts, in the resources, holds the four texts and nothing else" "$(listing "$(texts_of one)")" "$TEXTS"
expect "put: the program in the app is the program that was named" "$(cmp -s "$standin/good" "$(folder_of one)/transcribe-cli" && echo same || echo different)" same
expect "put: the program in the app can be run by the app (the execute bit is set)" "$([ -x "$(folder_of one)/transcribe-cli" ] && echo yes || echo no)" yes
texts=same
for name in LICENSE LICENSE-ggml LICENSE-miniz LICENSE-silero_vad; do
    cmp -s "$repo/release/speech_licences/$name" "$(texts_of one)/$name" || texts="$name differs"
done
expect "put: the licence texts in the app are the repository's, byte for byte" "$texts" same
expect "put: nothing else of the app was touched" "$(ls "$(app_of one)/Contents/MacOS" | tr '\n' ' ')|$(ls "$(app_of one)/Contents/Resources" | tr '\n' ' ')" "cursio speech |speech "
has "put: it says that it is in the app" "$said" "it is in the app: the program in MacOS/speech beside the program of Cursio, and the licence texts in Resources/speech"
expect "put: the program that was put in the app was not run" "$([ -e "$mark" ] && echo ran || echo "not run")" "not run"

put good "$standin/good" one
expect "put: a folder that is there already is not written over" "$rc" 1
expect "put: and what was in them is still there" "$(listing "$(folder_of one)")|$(listing "$(texts_of one)")" "transcribe-cli |$TEXTS"
mkdir -p "$tmp/not-an-app"
rc=0
said=$(sh "$(repo_of good)/release/speech_package.sh" put "$standin/good" "$tmp/not-an-app" 2>&1) || rc=$?
expect "put: a folder that is not an app of bundle.sh is refused, and nothing is made in it" "$rc $(ls -A "$tmp/not-an-app" | wc -l | tr -d ' ')" "1 0"
make_app four
mkdir "$(texts_of four)"
put good "$standin/good" four
expect "put: a folder of texts that is there already is refused too, and the folder of the program is not made" "$rc $([ -e "$(folder_of four)" ] && echo folder || echo none)" "1 none"
make_app two
put good "$standin/intel" two
expect "put: a program that is not the approved one is refused, and the app has no folder" "$rc $(both_there two)" "1 none"
make_app six
macos 15.6
put good "$standin/good" six
expect "put: on macOS 15.6 the approved program is refused, and the app has no folder of either kind" "$rc $(both_there six)" "1 none"
has "put: and it says which macOS this Mac has" "$said" "this Mac has macOS 15.6"
macos 26.0
put good "$standin/good" six
expect "put: on macOS 26.0, the minimum, the same program goes in" "$rc $(listing "$(folder_of six)")" "0 transcribe-cli "
macos 26.5.1
# A copy that fails half way (a stand-in `cp` that cannot write the third text) leaves no folder: half of a package is never in an app.
mkdir -p "$tmp/shim"
cat > "$tmp/shim/cp" <<'SHIM'
#!/bin/sh
case "$*" in *LICENSE-miniz*) echo "cp: no room" >&2; exit 1 ;; esac
exec /bin/cp "$@"
SHIM
chmod +x "$tmp/shim/cp"
make_app three
rc=0
said=$(PATH="$tmp/shim:$PATH" sh "$(repo_of good)/release/speech_package.sh" put "$standin/good" "$(app_of three)" 2>&1) || rc=$?
expect "put: a copy that fails half way stops, and leaves no folder of either kind" "$rc $(both_there three)" "1 none"
has "put: and it says which text it could not copy" "$said" "the licence text LICENSE-miniz could not be copied"
# A copy that leaves a file of its own beside the program (the `._` file that a plain cp makes on a disk that keeps no extended attributes) is refused, and leaves no folder.
mkdir -p "$tmp/shim-sidecar"
cat > "$tmp/shim-sidecar/cp" <<'SHIM'
#!/bin/sh
/bin/cp "$@" || exit 1
for last; do :; done
case "$last" in */transcribe-cli) : > "$(dirname "$last")/._transcribe-cli" ;; esac
SHIM
chmod +x "$tmp/shim-sidecar/cp"
make_app five
rc=0
said=$(PATH="$tmp/shim-sidecar:$PATH" sh "$(repo_of good)/release/speech_package.sh" put "$standin/good" "$(app_of five)" 2>&1) || rc=$?
expect "put: a file that is not the program in its folder is refused, and no folder is left" "$rc $(both_there five)" "1 none"
has "put: and it says so" "$said" "holds a file that is not the program"

# ---- bundle.sh: the opt-in, in a copy of the little that it needs
cat > "$tmp/cargo" <<'CARGO'
#!/bin/sh
echo "$*" >> "$CALLS"
dir="$CARGO_TARGET_DIR/release"
mkdir -p "$dir"
cp "$STANDIN/good" "$dir/cursio"
CARGO
cat > "$tmp/rustc" <<'RUSTC'
#!/bin/sh
echo "$LIBS/none"
RUSTC
mkdir -p "$tmp/bin"
mv "$tmp/cargo" "$tmp/rustc" "$tmp/bin/"
chmod +x "$tmp/bin/cargo" "$tmp/bin/rustc"

# run REPO [VAR=value ...]: bundle.sh of that copy, with a target folder that is new, the stand-ins first on the PATH, and none of the words that make a release or a flag. The program is not
# linked again (CURSIO_LINK_SDK=0), and the stand-in `codesign` and `strip` write down what they were asked.
# Sets rc, said, target, calls (the lines cargo was started with), signs (the lines codesign was asked with) and strips.
run() {
    runs=$((runs + 1))
    dir=$(repo_of "$1")
    shift
    target="$tmp/target-$runs"
    calls="$tmp/calls-$runs"
    signs="$tmp/signs-$runs"
    strips="$tmp/strips-$runs"
    : > "$calls"
    : > "$signs"
    : > "$strips"
    rc=0
    said=$(env -u CURSIO_MAC_ARCH -u CURSIO_LINUX -u CURSIO_WINDOWS_EXE -u CURSIO_RELEASE_REPO -u CURSIO_NATIVE_BROWSER -u CURSIO_LINK_SDK -u CURSIO_SPEECH_PROGRAM -u CURSIO_SIGN \
        -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_PROFILE_RELEASE_STRIP -u CARGO_INCREMENTAL -u CARGO_HOME \
        PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$target" CALLS="$calls" SIGNS="$signs" STRIPS="$strips" STANDIN="$standin" LIBS="$tmp/libs-$runs" \
        CURSIO_DEV_KEYCHAIN="$tmp/no-keychain" CURSIO_LINUX=0 CURSIO_LINK_SDK=0 CURSIO_SHIPPED_PLUGINS=0 "$@" sh "$dir/bundle.sh" 2>&1) || rc=$?
    calls=$(cat "$calls")
    signs=$(cat "$signs")
    strips=$(cat "$strips")
}
macos_of() { ls -A "$target/Cursio.app/Contents/MacOS" 2>/dev/null | tr '\n' ' '; }
remote_of() { ls "$target/Cursio.app/Contents/Resources/remote" 2>/dev/null | tr '\n' ' '; }
# What the stand-in codesign was handed: one line for one app, with what stood in MacOS then. Nothing is signed, so what is looked at is that the app was handed over with the program in it.
handed() { printf '%s\n' "$signs" | grep -c . | tr -d '\n'; printf ' |%s' "$(printf '%s\n' "$signs" | sed 's/^[^|]*|//')"; }

run good
expect "no word of the speech program: the build is as it was (an app, cargo started once)" "$rc $(macos_of) $(printf '%s\n' "$calls" | grep -c .)" "0 cursio  1"
expect "no word of the speech program: the app is handed to the signature once, with the program of Cursio alone" "$(handed)" "1 | cursio | 1"
lacks "no word of the speech program: the build says nothing of it" "$said" "speech_package"
lacks "no word of the speech program: nor of the variable" "$said" "CURSIO_SPEECH_PROGRAM"
plain_resources=$(cd "$target/Cursio.app/Contents/Resources" && find . -type f | LC_ALL=C sort | tr '\n' ' ')
plain_plist=$(shasum -a 256 < "$target/Cursio.app/Contents/Info.plist")
run good CURSIO_SPEECH_PROGRAM=
expect "an empty CURSIO_SPEECH_PROGRAM says nothing: the same app" "$rc $(macos_of)" "0 cursio "
lacks "an empty CURSIO_SPEECH_PROGRAM: the build says nothing of it" "$said" "speech_package"

run good CURSIO_SPEECH_PROGRAM="$standin/good"
expect "CURSIO_SPEECH_PROGRAM: the app has the folder beside the program of Cursio" "$rc $(macos_of)" "0 cursio speech "
expect "CURSIO_SPEECH_PROGRAM: the folder of the program holds the program, and the resources hold the four licence texts" "$(listing "$target/Cursio.app/Contents/MacOS/speech")|$(listing "$target/Cursio.app/Contents/Resources/speech")" "transcribe-cli |$TEXTS"
expect "CURSIO_SPEECH_PROGRAM: the program in the app is the one that was named" "$(cmp -s "$standin/good" "$target/Cursio.app/Contents/MacOS/speech/transcribe-cli" && echo same || echo different)" same
expect "CURSIO_SPEECH_PROGRAM: it stands where the program of Cursio looks for it (Contents/MacOS/speech/transcribe-cli)" "$([ -x "$target/Cursio.app/Contents/MacOS/speech/transcribe-cli" ] && echo yes || echo no)" yes
expect "CURSIO_SPEECH_PROGRAM: cargo is started as it was, once" "$calls" "build --release --features native-browser"
expect "CURSIO_SPEECH_PROGRAM: the rest of the app is the app that it was (the resources but the texts, and Info.plist)" "$(cd "$target/Cursio.app/Contents/Resources" && find . -type f ! -path './speech/*' | LC_ALL=C sort | tr '\n' ' ') $(shasum -a 256 < "$target/Cursio.app/Contents/Info.plist")" "$plain_resources $plain_plist"
expect "CURSIO_SPEECH_PROGRAM: the app is handed to the signature once, with the program in it (nothing is signed here: the stand-in codesign writes it down)" "$(handed)" "1 | cursio speech | 2"
lacks "CURSIO_SPEECH_PROGRAM: the signature does not fail on a file that is not a program (the texts are not in MacOS)" "$said" "could not be signed"
has "CURSIO_SPEECH_PROGRAM: the build says that it is in the app" "$said" "it is in the app: the program in MacOS/speech"

run good CURSIO_SPEECH_PROGRAM="$standin/good" CURSIO_WINDOWS_EXE="$standin/windows.exe"
expect "both opt-ins: the program for Windows is in the remote folder and the speech program in its own" "$rc $(remote_of)| $(macos_of)" "0 cursio-windows-x86_64.exe | cursio speech "
run good CURSIO_SPEECH_PROGRAM="$standin/good" CURSIO_WINDOWS_EXE="$standin/page.html"
expect "a file that is not the program for Windows still stops the build, with its own words, whatever the speech program is" "$rc" 1
has "that stop is the Windows one" "$said" "CURSIO_WINDOWS_EXE is not the program of a Windows computer"
run good CURSIO_SPEECH_PROGRAM="$standin/windows.exe" CURSIO_WINDOWS_EXE="$standin/windows.exe"
expect "the program of a Windows computer is no speech program for a Mac, though it is the right file for Windows: refused, and nothing is built" "$rc ${calls:-no call}" "1 no call"
run good CURSIO_WINDOWS_EXE="$standin/windows.exe"
expect "the Windows opt-in alone is as it was: its program in the app, no speech folder" "$rc $(remote_of)| $(macos_of)" "0 cursio-windows-x86_64.exe | cursio "

run good CURSIO_SPEECH_PROGRAM="$standin/intel"
expect "a speech program that is not the approved one: refused before anything is built, and no app is made" "$rc ${calls:-no call} $([ -e "$target/Cursio.app" ] && echo app || echo no-app)" "1 no call no-app"
has "a refused speech program: the build says which variable and that nothing was built" "$said" "the speech program that CURSIO_SPEECH_PROGRAM names cannot go into an app made here, so nothing was built"
has "a refused speech program: and why" "$said" "is for x86_64"
run good CURSIO_SPEECH_PROGRAM="$standin/changed" CURSIO_WINDOWS_EXE="$standin/windows.exe"
expect "a damaged speech program is not made good by a good Windows program" "$rc ${calls:-no call}" "1 no call"
run good CURSIO_SPEECH_PROGRAM="$tmp/there-is-no-such-file"
expect "a speech program that is not there: refused before anything is built" "$rc ${calls:-no call}" "1 no call"
run good CURSIO_RELEASE_REPO=owner/name CURSIO_SPEECH_PROGRAM="$standin/good"
expect "a release does not carry it: refused before anything is built, though the program is the approved one" "$rc ${calls:-no call} $([ -e "$target/Cursio.app" ] && echo app || echo no-app)" "1 no call no-app"
has "a release: the build says so" "$said" "a release does not carry the speech program"
run good CURSIO_RELEASE_REPO=owner/name
expect "a release with no word of it is as it was: built, with no speech folder" "$rc $(macos_of)" "0 cursio "

# The system, in a build: macOS 15 is refused before anything is built, the minimum and newer are not, and a Mac that does not say is refused too. A release is refused for its own reason first.
macos 15.6
run good CURSIO_SPEECH_PROGRAM="$standin/good"
expect "on macOS 15.6 the approved speech program is refused before anything is built, and no app is made" "$rc ${calls:-no call} $([ -e "$target/Cursio.app" ] && echo app || echo no-app)" "1 no call no-app"
has "on macOS 15.6: the build says why" "$said" "this Mac has macOS 15.6, and the program that was approved is held to macOS 26.0 or newer"
has "on macOS 15.6: and that nothing was built" "$said" "cannot go into an app made here, so nothing was built"
run good
expect "on macOS 15.6 a build with no word of the speech program is as it was" "$rc $(macos_of)" "0 cursio "
run good CURSIO_RELEASE_REPO=owner/name CURSIO_SPEECH_PROGRAM="$standin/good"
expect "a release on macOS 15.6: refused, as a release is on any Mac" "$rc ${calls:-no call}" "1 no call"
has "a release on macOS 15.6: the refusal is still the release's own" "$said" "a release does not carry the speech program"
lacks "a release on macOS 15.6: the system is not what it says" "$said" "this Mac has macOS"
macos 26.0
run good CURSIO_SPEECH_PROGRAM="$standin/good"
expect "on macOS 26.0, the minimum, the approved speech program goes in the app" "$rc $(macos_of)" "0 cursio speech "
macos 27.0
run good CURSIO_SPEECH_PROGRAM="$standin/good"
expect "on macOS 27.0, a newer one, the approved speech program goes in the app" "$rc $(macos_of)" "0 cursio speech "
nomacos
run good CURSIO_SPEECH_PROGRAM="$standin/good"
expect "on a Mac that does not say its macOS: refused before anything is built" "$rc ${calls:-no call}" "1 no call"
has "on a Mac that does not say its macOS: the build says why" "$said" "this Mac did not say which macOS it has"
run good
expect "on a Mac that does not say its macOS a build with no word of the speech program is as it was" "$rc $(macos_of)" "0 cursio "
macos 26.5.1

run other CURSIO_SPEECH_PROGRAM="$standin/good"
expect "pins of another program: the approved one of the first pins is refused" "$rc ${calls:-no call}" "1 no call"
expect "no app of this test was signed: the stand-in codesign signs nothing, and no signature is in any of them" "$(find "$tmp" -name _CodeSignature | wc -l | tr -d ' ')" 0
expect "no case ran a program: the stand-ins were only looked at and copied" "$([ -e "$mark" ] && echo ran || echo "not run")" "not run"

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
