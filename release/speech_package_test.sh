#!/bin/sh
# The cases of release/speech_package.sh and of the opt-in that bundle.sh has for it (CURSIO_SPEECH_PROGRAM), on stand-in programs. The stand-in of the approved program is a real
# Mach-O that clang makes: it names the release and the commit that pins.json says, links only what macOS has, and would write a file if anyone ran it, so that the last case can say
# that no program was run. Its size and its digest stand in a copy of pins.json, and the other programs are the ways a file can be wrong: not there, a folder, a link, empty, text, a
# Windows program, a Linux one, Intel, both CPUs, one that links a library of its own, one that says another release, one cut short, one with a byte changed and one with a byte more.
# The licence texts are the real ones of release/speech_licences, and a case changes or takes away one in a copy. bundle.sh runs from a copy of the little it needs (a stand-in `cargo`
# writes the program of Cursio), so a case can say that it refuses before it builds, that a release refuses, that the Windows program is looked at on its own, that the app is still
# signed with the program in it, and that a build with no word of it is the build that it was. No real build is made, nothing is installed or signed for anyone but this test's
# own app, and nothing is run but the tools that look.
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
clang -arch arm64 -dynamiclib -install_name '@rpath/libextra.dylib' -o "$tmp/libextra.dylib" "$tmp/extra.c"
printf '#include <stdio.h>\nint extra(void);\nint main(void) { FILE *mark = fopen(MARK, "w"); if (mark) { fclose(mark); } puts("0.6.0"); puts("fcdf11c"); return extra(); }\n' > "$tmp/linked.c"
clang -arch arm64 -DMARK="\"$mark\"" -o "$standin/good" "$tmp/program.c"
clang -arch x86_64 -DMARK="\"$mark\"" -o "$standin/intel" "$tmp/program.c"
lipo -create "$standin/good" "$standin/intel" -output "$standin/both"
clang -arch arm64 -DMARK="\"$mark\"" '-DRELEASE="0.7.0"' '-DCOMMIT="abcdef1"' -o "$standin/other_release" "$tmp/program.c"
clang -arch arm64 -DMARK="\"$mark\"" -o "$standin/linked" "$tmp/linked.c" -L"$tmp" -lextra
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
has "the approved program: it says what the program was linked for, and that it was not run" "$said" "linked for macOS"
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

# run REPO [VAR=value ...]: bundle.sh of that copy, with a target folder that is new, the stand-ins first on the PATH, and none of the words that make a release or a flag.
# Sets rc, said, target and calls (the lines cargo was started with).
run() {
    runs=$((runs + 1))
    dir=$(repo_of "$1")
    shift
    target="$tmp/target-$runs"
    calls="$tmp/calls-$runs"
    : > "$calls"
    rc=0
    said=$(env -u CURSIO_MAC_ARCH -u CURSIO_LINUX -u CURSIO_WINDOWS_EXE -u CURSIO_RELEASE_REPO -u CURSIO_NATIVE_BROWSER -u CURSIO_LINK_SDK -u CURSIO_SPEECH_PROGRAM -u CURSIO_SIGN \
        -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_PROFILE_RELEASE_STRIP -u CARGO_INCREMENTAL -u CARGO_HOME \
        PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$target" CALLS="$calls" STANDIN="$standin" LIBS="$tmp/libs-$runs" \
        CURSIO_DEV_KEYCHAIN="$tmp/no-keychain" CURSIO_LINUX=0 CURSIO_SHIPPED_PLUGINS=0 "$@" sh "$dir/bundle.sh" 2>&1) || rc=$?
    calls=$(cat "$calls")
}
macos_of() { ls -A "$target/Cursio.app/Contents/MacOS" 2>/dev/null | tr '\n' ' '; }
remote_of() { ls "$target/Cursio.app/Contents/Resources/remote" 2>/dev/null | tr '\n' ' '; }
signed() { codesign --verify --deep --strict "$target/Cursio.app" 2>&1 && echo signed || echo "not signed"; }

run good
expect "no word of the speech program: the build is as it was (an app, cargo started once)" "$rc $(macos_of) $(printf '%s\n' "$calls" | grep -c .)" "0 cursio  1"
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
expect "CURSIO_SPEECH_PROGRAM: the app is signed with the program in it" "$(signed)" signed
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
has "a refused speech program: the build says which variable and that nothing was built" "$said" "CURSIO_SPEECH_PROGRAM is not the speech program that was approved, so nothing was built"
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

run other CURSIO_SPEECH_PROGRAM="$standin/good"
expect "pins of another program: the approved one of the first pins is refused" "$rc ${calls:-no call}" "1 no call"
expect "no case ran a program: the stand-ins were only looked at and copied" "$([ -e "$mark" ] && echo ran || echo "not run")" "not run"

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
