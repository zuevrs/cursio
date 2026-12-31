#!/bin/sh
# Puts the program that recognizes speech on a Mac into an app that a person builds for themselves, and refuses any program but the one that was approved.
#
#   sh release/speech_package.sh check PROGRAM        looks at PROGRAM and at the licence texts; exit 0 when an app could be given them
#   sh release/speech_package.sh put PROGRAM APP [SIGNED_HELPER]    copies the CLI, notices and optional resident helper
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
# The system is held as well, because macOS does not hold it: a program that says `minos 26.0` starts on an older Mac all the same (a stand-in that said 99.0 ran on macOS 26). What pins.json says at
# `engine.checked_on_macos.minimum_system` is the oldest macOS the program may be started on, and the number that src/speech/local/pins.rs holds the app to (`program_minimum_system`; a test of
# that file says the two are one number). The program must not say a newer one, and this Mac must have that macOS or a newer one: a Mac that is older, or that does not say (`sw_vers` fails or does
# not say a version), is refused, because nothing is put in an app that would not start it. That the program works on an older macOS is not known and is not asked: it was tried on macOS 26.5.1 only.
#
# It signs nothing, installs nothing and turns nothing on: where the app looks for the program is src/speech/local/pins.rs, and the offer that uses it stays off until a row of
# `pins::program` says so. A release does not carry it (bundle.sh stops): its signature and its notarization are not made here.
#
# POSIX sh and the tools macOS has: plutil, lipo, otool, strings, shasum, stat, sw_vers, cp. `sh release/speech_package_test.sh` shows each case with stand-in programs and stand-ins for
# the tools that sign, strip and say the version of macOS.
set -u

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
pins="$root/tools/speech_compare/pins.json"
licences="$here/speech_licences"
# The name of the program and of the folder it stands in beside the program of Cursio: src/speech/local/pins.rs (`program_file`, `program_dir`) says the same.
program_name=transcribe-cli
resident_name=transcribe-resident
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

# is_version TEXT: whether TEXT is a version of macOS: two or three numbers with dots between them (26.0, 15.6.1) and nothing else, none of them of more than nine digits. It is the text that
# src/speech/local/pins.rs (`SystemVersion::parse`) takes for a version, so that a version is the same thing here and in the app.
is_version() {
    case "$1" in
        '' | *[!0-9.]* | .* | *. | *..* | *[0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]*) return 1 ;;
        *.*.*.*) return 1 ;;
        *.*) return 0 ;;
    esac
    return 1
}

# version_at_least A B: whether the version A is the version B or a newer one, by the first two numbers of each: a patch number never decides. Both are versions (`is_version`).
version_at_least() {
    a_major=${1%%.*}
    a_rest=${1#*.}
    a_minor=${a_rest%%.*}
    b_major=${2%%.*}
    b_rest=${2#*.}
    b_minor=${b_rest%%.*}
    [ "$a_major" -gt "$b_major" ] || { [ "$a_major" -eq "$b_major" ] && [ "$a_minor" -ge "$b_minor" ]; }
}

# minos_of FILE: the oldest macOS that FILE says it was linked for (the `minos` of its build version), nothing where it says none. FILE is read and never run.
minos_of() {
    otool -l "$1" 2>/dev/null | awk '/LC_BUILD_VERSION/{f=1} f&&$1=="minos"{print $2; exit}'
}

# this_mac_version: the macOS of this Mac, from sw_vers, and a failure where it does not say or does not say a version. SYSTEM_VERSION_COMPAT=0, so that a shell that was started in the
# compatibility mode (it says 10.16 for every macOS from 11 on) does not make macOS 26 an old one.
this_mac_version() {
    version=$(SYSTEM_VERSION_COMPAT=0 sw_vers -productVersion 2>/dev/null) || return 1
    is_version "$version" || return 1
    echo "$version"
}

# check_program FILE: stops with the first thing that is wrong with FILE as the approved program, or with this Mac as the place to put it in an app. Sets release, short, program_bytes,
# program_sha, minimum (the oldest macOS that pins.json holds the program to), minos (what the program says) and this_mac.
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
    minimum=$(pin engine.checked_on_macos.minimum_system) || exit 1
    is_version "$minimum" || refuse "tools/speech_compare/pins.json has no version at engine.checked_on_macos.minimum_system"
    minos=$(minos_of "$file")
    is_version "$minos" || refuse "$file does not say which macOS it was linked for, so the oldest system that it may be started on is not known"
    version_at_least "$minimum" "$minos" || refuse "$file was linked for macOS $minos or newer, and tools/speech_compare/pins.json holds it to macOS $minimum: the app would start it on a system that it was not made for"
    got=$(size_of "$file")
    [ "$got" = "$program_bytes" ] || refuse "$file is $got bytes, and the program that was approved is $program_bytes"
    got=$(digest_of "$file")
    [ "$got" = "$program_sha" ] || refuse "$file is not the program that was approved: its SHA-256 is $got, not $program_sha"
    this_mac=$(this_mac_version) || refuse "this Mac did not say which macOS it has (sw_vers), so it is not known that the program can be started here, and it is not put in an app"
    version_at_least "$this_mac" "$minimum" || refuse "this Mac has macOS $this_mac, and the program that was approved is held to macOS $minimum or newer: Cursio does not start it on an older system, so it is not put in an app made here"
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

# The optional helper is built locally from the pinned library. Only the signed bytes go into the app.
check_resident() {
    [ ! -L "$1" ] && [ -f "$1" ] || refuse "the resident helper must be a regular file"
    [ "$(lipo -archs "$1")" = arm64 ] || refuse "the resident helper must be arm64"
    linked=$(minos_of "$1")
    is_version "$linked" && version_at_least "$minimum" "$linked" || refuse "unsupported resident helper deployment target"
    libraries=$(otool -L "$1") || refuse "cannot read the resident helper dependencies"
    if printf '%s\n' "$libraries" | tail -n +2 | awk '{print $1}' | grep -qv -e '^/System/Library/' -e '^/usr/lib/'; then
        refuse "the resident helper requires a library outside macOS"
    fi
    strings -a "$1" | grep -q -F -- '--resident-stdio-v1' || refuse "the resident helper lacks the speech protocol"
}

find_resident() {
    resident="$(dirname "$1")/$resident_name"
    if [ -e "$resident" ] || [ -L "$resident" ]; then
        check_resident "$resident"
    else
        resident=""
    fi
}

# the_facts FILE: what was looked at, what the program says it was linked for, and the system that it is held to and that this Mac has.
the_facts() {
    echo "speech_package: $program_name is the program that was approved: arm64, release $release, commit $short, $program_bytes bytes; its $notice_count licence texts are the pinned ones"
    # Check only the opt-in flag. The app still requires a successful model-load handshake.
    if [ -n "$resident" ]; then
        echo "speech_package: resident protocol advertised, runtime handshake required"
    else
        echo "speech_package: one-shot recognition only"
    fi
    echo "speech_package: note: it was linked for macOS $(minos_of "$1") or newer, and the app holds it to macOS $minimum or newer; this Mac has macOS $this_mac; this check did not run it"
}

case "${1:-}" in
    check)
        [ $# = 2 ] || { echo "usage: speech_package.sh check PROGRAM" >&2; exit 2; }
        check_program "$2"
        check_notices "$licences"
        find_resident "$2"
        the_facts "$2"
        ;;
    put)
        [ $# = 3 ] || [ $# = 4 ] || { echo "usage: speech_package.sh put PROGRAM APP [SIGNED_HELPER]" >&2; exit 2; }
        program=$2
        app=$3
        check_program "$program"
        find_resident "$program"
        if [ $# = 4 ]; then
            resident=$4
            check_resident "$resident"
            is_digest "${CURSIO_SPEECH_RESIDENT_SHA256:-}" || refuse "missing signed resident helper digest"
        fi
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
        expected=$notice_count
        if [ -n "$resident" ]; then
            copy="$notice_folder/$resident_name"
            cp -X "$resident" "$copy" && chmod 755 "$copy" || refuse "cannot stage resident helper"
            if [ $# = 3 ]; then
                codesign --force --sign "${CURSIO_SIGN:--}" "$copy" || refuse "cannot sign resident helper"
            fi
            codesign --verify "$copy" || refuse "invalid resident signature"
            signed=$(digest_of "$copy")
            is_digest "$signed" && [ "$signed" = "${CURSIO_SPEECH_RESIDENT_SHA256:-$signed}" ] || refuse "resident helper changed after signing"
            expected=$((expected + 1))
        fi
        # What is in the app is what was looked at: the copies are looked at again, and each folder holds these files and no other.
        check_program "$program_folder/$program_name"
        check_notices "$notice_folder"
        [ "$(ls -A "$program_folder" | wc -l | tr -d ' ')" = 1 ] || refuse "$program_folder holds a file that is not the program"
        [ "$(ls -A "$notice_folder" | wc -l | tr -d ' ')" = "$expected" ] || refuse "$notice_folder holds unexpected files"
        trap - EXIT
        the_facts "$program_folder/$program_name"
        echo "speech_package: it is in the app: the program in MacOS/$folder_name beside the program of Cursio, and the licence texts in Resources/$folder_name"
        ;;
    *)
        echo "usage: speech_package.sh check PROGRAM | put PROGRAM APP" >&2
        exit 2
        ;;
esac
