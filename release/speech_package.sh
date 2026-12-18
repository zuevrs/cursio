#!/bin/sh
# Puts the program that recognizes speech on a Mac into an app that a person builds for themselves, and refuses any program but the one that was approved.
#
#   sh release/speech_package.sh check PROGRAM        looks at PROGRAM and at the licence texts; exit 0 when an app could be given them
#   sh release/speech_package.sh put PROGRAM APP      looks, then puts PROGRAM in APP/Contents/MacOS/speech and the licence texts in APP/Contents/Resources/speech, and looks at the copies
#
# bundle.sh asks for both when CURSIO_SPEECH_PROGRAM names a file: `check` before it builds anything, and `put` before it signs the app. Without the variable none of this runs and
# the app is made as it always was: no program, no model, no address. The model is never here: Cursio downloads it when a person presses the button that says so (NOTICES.md).
#
# What is approved is `engine.checked_on_macos` of tools/speech_compare/pins.json: the `transcribe-cli` that its recipe builds at the pinned commit, of that size and that SHA-256. The
# file is looked at as a file and never run, not even to ask its version. It must be a plain file (not a link), a Mach-O of arm64 and nothing else, link only what macOS has (a library
# that stood beside it would not be in the app), say the release and the commit that pins.json names, and be those bytes. A file that fails any of that stops the build with the first
# reason. Its licence texts are in release/speech_licences: the four that the engine's own binary package carries (transcribe.cpp, ggml, miniz and Silero VAD), byte for byte as the
# pinned commit has them, and NOTICES.md says that a package that has the program carries them. A missing or changed text stops the build as well. The texts are not in the folder of
# the program: codesign takes every file under Contents/MacOS for a program to sign, and an app that has a text there is not signed at all. They are sealed as resources, in the
# folder of the same name. Each folder holds what was looked at and no other file, and a bundle that stops leaves neither of them behind.
#
# It signs nothing, installs nothing and turns nothing on: where the app looks for the program is src/speech/local/pins.rs, and the offer that uses it stays off until a row of
# `pins::program` says so. A release does not carry it (bundle.sh stops): its signature and its notarization are not made here.
#
# POSIX sh and the tools macOS has: plutil, lipo, otool, strings, shasum, stat, cp. `sh release/speech_package_test.sh` shows each case with stand-in programs.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
pins="$root/tools/speech_compare/pins.json"
licences="$here/speech_licences"
# The name of the program and of the folder it stands in beside the program of Cursio: src/speech/local/pins.rs (`program_file`, `program_dir`) says the same.
program_name=transcribe-cli
folder_name=speech

refuse() {
    echo "speech_package: $*" >&2
    exit 1
}

# pin KEY: what pins.json says at KEY. Used as `x=$(pin KEY) || exit 1`, so that a key that is not there stops the run with its name.
pin() {
    plutil -extract "$1" raw -o - "$pins" 2>/dev/null || refuse "tools/speech_compare/pins.json does not say $1"
}

is_digest() {
    case "$1" in
        *[!0-9a-f]*) return 1 ;;
    esac
    [ "${#1}" = 64 ]
}

size_of() {
    stat -f %z "$1" 2>/dev/null
}

digest_of() {
    shasum -a 256 "$1" 2>/dev/null | cut -d' ' -f1
}

# check_program FILE: stops with the first thing that is wrong with FILE as the approved program. Sets release, short, program_bytes and program_sha.
check_program() {
    file=$1
    [ -n "$file" ] || refuse "no program is named"
    [ ! -L "$file" ] || refuse "$file is a link: name the file itself"
    [ -e "$file" ] || refuse "$file is not there"
    [ -f "$file" ] || refuse "$file is not a file"
    [ -r "$file" ] || refuse "$file cannot be read"
    release=$(pin engine.release) || exit 1
    commit=$(pin engine.commit) || exit 1
    program_bytes=$(pin engine.checked_on_macos.binary_bytes) || exit 1
    program_sha=$(pin engine.checked_on_macos.binary_sha256) || exit 1
    is_digest "$program_sha" || refuse "tools/speech_compare/pins.json has no SHA-256 at engine.checked_on_macos.binary_sha256"
    short=$(printf %s "$commit" | cut -c1-7)
    [ -n "$release" ] && [ "${#short}" = 7 ] || refuse "tools/speech_compare/pins.json has no release or commit of the engine"
    archs=$(lipo -archs "$file" 2>/dev/null) || archs=""
    [ -n "$archs" ] || refuse "$file is not a program of a Mac (lipo cannot read it)"
    [ "$archs" = arm64 ] || refuse "$file is for $archs, and the program that was approved is for arm64 alone"
    others=$(otool -L "$file" 2>/dev/null | tail -n +2 | awk '{print $1}' | grep -v -e '^/System/Library/' -e '^/usr/lib/')
    [ -z "$others" ] || refuse "$file links $(echo "$others" | head -n 1), which macOS has not: a program that needs a library beside it would not be whole in the app"
    for word in "$release" "$short"; do
        strings -a "$file" 2>/dev/null | grep -q -x -F -- "$word" || refuse "$file does not say release $release of commit $short: it is not the build that was approved"
    done
    got=$(size_of "$file")
    [ "$got" = "$program_bytes" ] || refuse "$file is $got bytes, and the program that was approved is $program_bytes"
    got=$(digest_of "$file")
    [ "$got" = "$program_sha" ] || refuse "$file is not the program that was approved: its SHA-256 is $got, not $program_sha"
}

# check_notices DIR: stops unless DIR holds each licence text that pins.json names, of its size and its digest. Sets notice_count.
check_notices() {
    notice_count=$(pin engine.notices.files) || exit 1
    case "$notice_count" in
        '' | *[!0-9]*) refuse "tools/speech_compare/pins.json has no list of licence texts" ;;
    esac
    [ "$notice_count" -gt 0 ] || refuse "tools/speech_compare/pins.json names no licence text"
    index=0
    while [ "$index" -lt "$notice_count" ]; do
        name=$(pin "engine.notices.files.$index.name") || exit 1
        want_bytes=$(pin "engine.notices.files.$index.bytes") || exit 1
        want_sha=$(pin "engine.notices.files.$index.sha256") || exit 1
        is_digest "$want_sha" || refuse "tools/speech_compare/pins.json has no SHA-256 for the licence text $name"
        case "$name" in
            '' | */* | .*) refuse "tools/speech_compare/pins.json names a licence text '$name', which is not a plain file name" ;;
        esac
        [ ! -L "$1/$name" ] && [ -f "$1/$name" ] || refuse "the licence text $name is not in $1"
        [ "$(size_of "$1/$name")" = "$want_bytes" ] && [ "$(digest_of "$1/$name")" = "$want_sha" ] || refuse "the licence text $name in $1 is not the one that is pinned"
        index=$((index + 1))
    done
}

# the_facts FILE: what was looked at, and what the program says it was linked for.
the_facts() {
    minos=$(otool -l "$1" 2>/dev/null | awk '/LC_BUILD_VERSION/{f=1} f&&$1=="minos"{print $2; exit}')
    echo "speech_package: $program_name is the program that was approved: arm64, release $release, commit $short, $program_bytes bytes; its $notice_count licence texts are the pinned ones"
    echo "speech_package: note: it was linked for macOS ${minos:-?} or newer; this check did not run it"
}

case "${1:-}" in
    check)
        [ $# = 2 ] || { echo "usage: speech_package.sh check PROGRAM" >&2; exit 2; }
        check_program "$2"
        check_notices "$licences"
        the_facts "$2"
        ;;
    put)
        [ $# = 3 ] || { echo "usage: speech_package.sh put PROGRAM APP" >&2; exit 2; }
        program=$2
        app=$3
        check_program "$program"
        check_notices "$licences"
        [ -f "$app/Contents/MacOS/cursio" ] && [ -d "$app/Contents/Resources" ] || refuse "$app is not an app that bundle.sh made"
        program_folder="$app/Contents/MacOS/$folder_name"
        notice_folder="$app/Contents/Resources/$folder_name"
        for folder in "$program_folder" "$notice_folder"; do
            [ ! -e "$folder" ] && [ ! -L "$folder" ] || refuse "$folder is there already"
        done
        # Whatever goes wrong from here on leaves neither folder: half of a package is never in an app.
        trap 'rm -rf "$program_folder" "$notice_folder"' EXIT
        mkdir "$program_folder" "$notice_folder" || refuse "the folders of the speech program could not be made in $app"
        cp -X "$program" "$program_folder/$program_name" && chmod 755 "$program_folder/$program_name" || refuse "the program could not be copied into $program_folder"
        index=0
        while [ "$index" -lt "$notice_count" ]; do
            name=$(pin "engine.notices.files.$index.name") || exit 1
            cp -X "$licences/$name" "$notice_folder/$name" && chmod 644 "$notice_folder/$name" || refuse "the licence text $name could not be copied into $notice_folder"
            index=$((index + 1))
        done
        # What is in the app is what was looked at: the copies are looked at again, and each folder holds these files and no other.
        check_program "$program_folder/$program_name"
        check_notices "$notice_folder"
        [ "$(ls -A "$program_folder" | wc -l | tr -d ' ')" = 1 ] || refuse "$program_folder holds a file that is not the program"
        [ "$(ls -A "$notice_folder" | wc -l | tr -d ' ')" = "$notice_count" ] || refuse "$notice_folder holds a file that is not one of the licence texts"
        trap - EXIT
        the_facts "$program_folder/$program_name"
        echo "speech_package: it is in the app: the program in MacOS/$folder_name beside the program of Cursio, and the licence texts in Resources/$folder_name"
        ;;
    *)
        echo "usage: speech_package.sh check PROGRAM | put PROGRAM APP" >&2
        exit 2
        ;;
esac
