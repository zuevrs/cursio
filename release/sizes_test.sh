#!/bin/sh
# The cases of release/sizes.sh, each with a stand-in app, image and notes.
#
#   sh release/sizes_test.sh        prints one line for each case, and exits 1 when one went the wrong way
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/sizes-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

# The app, the image and the lock of a cut that weighs what the three numbers say: the program, one helper (two of them, the same) and the image.
cut() {
    rm -rf "$tmp/Cursio.app"
    mkdir -p "$tmp/Cursio.app/Contents/MacOS" "$tmp/Cursio.app/Contents/Resources/remote"
    head -c "$1" /dev/zero > "$tmp/Cursio.app/Contents/MacOS/cursio"
    head -c "$2" /dev/zero > "$tmp/Cursio.app/Contents/Resources/remote/cursio-linux-x86_64"
    head -c "$2" /dev/zero > "$tmp/Cursio.app/Contents/Resources/remote/cursio-linux-aarch64"
    head -c "$3" /dev/zero > "$tmp/Cursio.dmg"
    : > "$tmp/Cargo.lock"
    n=0
    while [ "$n" -lt "$4" ]; do printf '[[package]]\nname = "crate%s"\n\n' "$n" >> "$tmp/Cargo.lock"; n=$((n + 1)); done
}

# try NAME WANT_EXIT WANT_WORDS [PREVIOUS_TEXT]   runs the script on the cut that was made last; PREVIOUS_TEXT is the notes of the last cut
try() {
    name=$1 want=$2 words=$3 notes=${4-}
    set -- "$tmp/Cursio.app" "$tmp/Cursio.dmg"
    if [ -n "$notes" ]; then printf '%s\n' "$notes" > "$tmp/notes.md"; set -- "$@" "$tmp/notes.md"; fi
    set +e
    SIZES_LOCK="$tmp/Cargo.lock" SIZES_LINKED=300 sh "$here/sizes.sh" "$@" > "$tmp/out" 2>&1
    got=$?
    set -e
    total=$((total + 1))
    if [ "$got" = "$want" ] && grep -qF -e "$words" "$tmp/out"; then
        printf '%-4s %s\n' ok "$name"
    else
        printf '%-4s %s (wanted %s with %s, got %s)\n' FAIL "$name" "$want" "$words" "$got"
        sed 's/^/       /' "$tmp/out"
        bad=$((bad + 1))
    fi
}

# What the last cut weighed: 1,000,000 of program, 200,000 of helpers, 2,000,000 of image, 10 crates, 300 linked.
last='Release notes
<!-- Sizes: program=1000000 helpers=200000 image=2000000 crates=10 linked=300 -->'

cut 1000000 100000 2000000 10
try "1 no last cut: the figures are printed and nothing is compared" 0 "<!-- Sizes: program=1000000 helpers=200000 image=2000000 crates=10 linked=300 -->"
try "2 no last cut says that nothing is compared" 0 "nothing is compared"
try "3 the same weight is no growth" 0 "0.0%" "$last"
cut 1000000 100000 2096000 10
try "4 the image 4.8% bigger is no alarm" 0 "+4.8%" "$last"
cut 1000000 100000 2100000 10
try "5 5.0% is not more than 5%" 0 "+5.0%" "$last"
cut 1000000 100000 2100100 10
try "6 the image 5.0% and a hair bigger is said aloud" 3 "SIZE GREW MORE THAN 5% (image)" "$last"
cut 1060000 100000 2000000 10
try "7 the program 6% bigger is said aloud, and which" 3 "SIZE GREW MORE THAN 5% (program)" "$last"
cut 1000000 100000 2000000 11
try "8 a crate more in ten is 10%, said aloud" 3 "SIZE GREW MORE THAN 5% (crates)" "$last"
cut 1100000 100000 2200000 10
try "9 two that grew are both named" 3 "(program image)" "$last"
cut 800000 100000 1600000 10
try "10 smaller is shown with its minus and no alarm" 0 "-20.0%" "$last"
cut 1000000 100000 2000000 10
try "11 the figures of the notes are found in the middle of a text" 0 "0.0%" "# Notes
Some words before.
<!-- Sizes: program=1000000 helpers=200000 image=2000000 crates=10 linked=300 -->
Some words after."
try "12 notes with no line say that nothing is compared" 0 "nothing is compared" "only words"
try "13 the last of two lines is the one that counts" 3 "SIZE GREW MORE THAN 5% (program)" "<!-- Sizes: program=1 helpers=200000 image=2000000 crates=10 linked=300 -->
<!-- Sizes: program=900000 helpers=200000 image=2000000 crates=10 linked=300 -->"
try "14 a figure that is not a number is left out" 0 "program" "<!-- Sizes: program=lots helpers=200000 image=2000000 crates=10 linked=- -->"

# What is piped in is the notes.
total=$((total + 1))
if printf '%s\n' "$last" | SIZES_LOCK="$tmp/Cargo.lock" SIZES_LINKED=300 sh "$here/sizes.sh" "$tmp/Cursio.app" "$tmp/Cursio.dmg" - | grep -qF "0.0%"; then
    printf '%-4s %s\n' ok "15 notes can be piped in"
else
    printf '%-4s %s\n' FAIL "15 notes cannot be piped in"
    bad=$((bad + 1))
fi

# A bad call ends with 2 and says how to call.
total=$((total + 1))
set +e
sh "$here/sizes.sh" > "$tmp/out" 2>&1
got=$?
set -e
if [ "$got" = 2 ] && grep -qF "usage" "$tmp/out"; then printf '%-4s %s\n' ok "16 no arguments is a bad call"; else printf '%-4s %s\n' FAIL "16 no arguments is not told (got $got)"; bad=$((bad + 1)); fi
total=$((total + 1))
rm -f "$tmp/Cursio.app/Contents/MacOS/cursio"
set +e
sh "$here/sizes.sh" "$tmp/Cursio.app" "$tmp/Cursio.dmg" > "$tmp/out" 2>&1
got=$?
set -e
if [ "$got" = 2 ]; then printf '%-4s %s\n' ok "17 an app with no program is a bad call"; else printf '%-4s %s\n' FAIL "17 an app with no program is not told (got $got)"; bad=$((bad + 1)); fi

echo "$((total - bad)) of $total as wanted"
[ "$bad" -eq 0 ]
