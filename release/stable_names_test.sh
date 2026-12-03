#!/bin/sh
# The cases of release/stable_names.sh, which gives the two files of a release a second name that never changes.
#
#   sh release/stable_names_test.sh      prints one line for each group of cases, and exits 1 when one went the wrong way
#
# It needs only what a Mac has (cp, cmp, awk, sed, find, shasum). A stand-in release is made in a temporary folder: a fake dmg and a fake zip (random
# bytes: the script copies bytes and reads no format), the .sha256 beside each as its maker writes it, SHA256SUMS as release.yml writes it, and the licences
# file. Nothing is fetched and nothing outside that folder is written.
#
# The check lines that a person types are NOT written in this file. One is read out of the notes in .github/workflows/release.yml and one out of
# docs/INSTALL.md, and each is run as it stands there, in a folder that holds only what that person downloaded: a line that stops working stops this test.
#
# The version of the stand-in release (0.1.0-alpha.7) is MADE UP to try the script. It is not the version of this build.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
script="$here/stable_names.sh"
workflow="$root/.github/workflows/release.yml"
install_page="$root/docs/INSTALL.md"
for needed in "$script" "$workflow" "$install_page"; do
    [ -f "$needed" ] || { echo "stable_names_test.sh: $needed is not there"; exit 1; }
done

tmp=$(mktemp -d "${TMPDIR:-/tmp}/stable-names-test.XXXXXX")
cleanup() {
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
out="$tmp/out"
err="$tmp/err"

v=0.1.0-alpha.7
dmg="Cursio-$v-arm64.dmg"
zip="cursio-$v-windows-x64.zip"
# The names that never change, which the Download buttons of the site point at. They are written here on purpose: the script has to give exactly these.
sdmg=Cursio-arm64.dmg
szip=cursio-windows-x64.zip

# ---- the stand-in release ------------------------------------------------------------------------------------------------------------

# make_release DIR: what the folder of a release holds when the zip has been put beside the dmg: random bytes for the two files, the .sha256 of each as its
# maker writes it (release.yml, and the packaging of the zip), and SHA256SUMS as release.yml writes it (the dmg and the licences, not the zip).
make_release() {
    rm -rf "$1"
    mkdir -p "$1"
    head -c 200000 /dev/urandom > "$1/$dmg"
    head -c 70000 /dev/urandom > "$1/$zip"
    printf 'the licences of the software inside\n' > "$1/THIRD-PARTY-LICENSES.txt"
    printf 'Cursio, a test version\n' > "$1/RELEASE_NOTES.md"
    (cd "$1" && shasum -a 256 "$dmg" > "$dmg.sha256" && shasum -a 256 "$zip" > "$zip.sha256" && shasum -a 256 "$dmg" THIRD-PARTY-LICENSES.txt > SHA256SUMS)
}

# ---- reading what the script did -----------------------------------------------------------------------------------------------------

# run ARGS...: the script (or any command) with these arguments. Its output is in $out, its error in $err and its status in $rc.
run() {
    rc=0
    "$@" > "$out" 2> "$err" || rc=$?
}
# person DIR 'LINE': a person who has only what is in DIR goes there and types LINE. Output in $out, error in $err, status in $rc.
person() {
    rc=0
    # A line that was not found is no line: an empty `sh -c` ends well, and would let every case below pass by typing nothing.
    if [ -z "$2" ]; then
        echo "no line to type" > "$err"
        : > "$out"
        rc=99
        return 0
    fi
    (cd "$1" && sh -c "$2") > "$out" 2> "$err" || rc=$?
}
# snap DIR: every name in DIR with the number of its place on the disk (a file that was written again has another one) and the sum of each file's bytes.
snap() {
    (cd "$1" && ls -iA | sort && find . -type f -exec shasum -a 256 {} + | sort)
}
# originals DIR: the sum of each file as the release made it: not SHA256SUMS, which the script adds to, and not the two copies.
originals() {
    (cd "$1" && find . -type f ! -name SHA256SUMS ! -name "$sdmg" ! -name "$szip" -exec shasum -a 256 {} + | sort)
}
# sum_of FILE: the SHA-256 of the file, and nothing else.
sum_of() {
    shasum -a 256 < "$1" | cut -d' ' -f1
}
count_of() {
    n=$(grep -c -- "$2" "$1" || true)
    printf '%s' "$n"
}

same() { [ "$1" = "$2" ]; }
differs() { [ "$1" != "$2" ]; }
has() { grep -qF -- "$2" "$1"; }
lacks() { ! grep -qF -- "$2" "$1"; }
gone() { [ ! -e "$1" ] && [ ! -L "$1" ]; }
contains() { case $1 in *"$2"*) return 0 ;; esac; return 1; }
lines() { wc -l < "$1" | tr -d ' '; }

# group NAME ... expect WHAT COMMAND... ... endgroup: a group prints one line, and for each check that failed a line of its own before it.
total=0
bad=0
group() { gname=$1; gchecks=0; gfail=0; }
expect() {
    what=$1
    shift
    gchecks=$((gchecks + 1))
    if ! "$@" > /dev/null 2>&1; then
        gfail=$((gfail + 1))
        printf '     FAIL: %s\n' "$what"
        [ ! -s "$err" ] || sed 's/^/     it said: /' "$err" | head -3
    fi
}
endgroup() {
    total=$((total + 1))
    if [ "$gfail" -eq 0 ]; then
        printf '%-4s %s (%s checks)\n' ok "$gname" "$gchecks"
    else
        bad=$((bad + 1))
        printf '%-4s %s (%s of %s checks failed)\n' FAIL "$gname" "$gfail" "$gchecks"
    fi
}

# ---- 0 ---------------------------------------------------------------------------------------------------------------------------------
# The check line of the release notes is the one backticked command that starts with shasum in the sentence that says what SHA256SUMS lists. The line of the
# install page is the one that checks the dmg against the .sha256 beside it, with the version put in the place of its <version>.
group "0 the lines that a person types are found where they stand"
notes_check=$(grep -F 'SHA256SUMS lists' "$workflow" | sed -n 's/.*\\`\(shasum[^\\]*\)\\`.*/\1/p')
install_check=$(grep -x 'shasum -a 256 -c Cursio-<version>-arm64.dmg.sha256' "$install_page" | sed "s/<version>/$v/")
expect "the notes of release.yml say ONE check line, and it is a shasum of SHA256SUMS" same "$(printf '%s\n' "$notes_check" | grep -c 'SHA256SUMS$' || true)" 1
expect "the install page has ONE line that checks the dmg against its .sha256" same "$(printf '%s\n' "$install_check" | grep -c "$dmg.sha256\$" || true)" 1
endgroup

# ---- 1 ---------------------------------------------------------------------------------------------------------------------------------
group "1 each file gets a copy that is byte for byte the same, and nothing else changes"
d1="$tmp/r1"
make_release "$d1"
originals "$d1" > "$tmp/before1"
run sh "$script" "$d1" "$v"
expect "exit 0" same "$rc" 0
expect "Cursio-arm64.dmg is the dmg, byte for byte" cmp -s "$d1/$dmg" "$d1/$sdmg"
expect "cursio-windows-x64.zip is the zip, byte for byte" cmp -s "$d1/$zip" "$d1/$szip"
originals "$d1" > "$tmp/after1"
expect "every file of the release is as it was made, the .sha256 files too" cmp -s "$tmp/before1" "$tmp/after1"
expect "the folder has the nine files and nothing more: no half file, no hidden one" same "$(ls -A "$d1" | wc -l | tr -d ' ')" 9
expect "it said which copy it made, for the dmg" has "$out" "$sdmg is now a copy of $dmg"
expect "...and for the zip" has "$out" "$szip is now a copy of $zip"
endgroup

# ---- 2 ---------------------------------------------------------------------------------------------------------------------------------
group "2 SHA256SUMS keeps its lines and gets one line for each copy: the same hash, the other name"
d2="$tmp/r2"
make_release "$d2"
cp "$d2/SHA256SUMS" "$tmp/sums2"
run sh "$script" "$d2" "$v"
expect "exit 0" same "$rc" 0
expect "SHA256SUMS has four lines now, the two it had and one for each copy" same "$(lines "$d2/SHA256SUMS")" 4
expect "the first two are the lines it had, in the order it had them" same "$(head -2 "$d2/SHA256SUMS")" "$(cat "$tmp/sums2")"
expect "the third is the hash of the dmg under the name of its copy, as shasum writes a line" same "$(sed -n 3p "$d2/SHA256SUMS")" "$(sum_of "$d2/$dmg")  $sdmg"
expect "the fourth is the hash of the zip under the name of its copy" same "$(sed -n 4p "$d2/SHA256SUMS")" "$(sum_of "$d2/$zip")  $szip"
expect "every line holds for the folder, shasum -a 256 -c SHA256SUMS" sh -c "cd '$d2' && shasum -a 256 -c SHA256SUMS"
endgroup

# ---- 3 ---------------------------------------------------------------------------------------------------------------------------------
group "3 a second run changes nothing, and neither does a third"
d3="$tmp/r3"
make_release "$d3"
run sh "$script" "$d3" "$v"
snap "$d3" > "$tmp/snap3a"
run sh "$script" "$d3" "$v"
expect "exit 0" same "$rc" 0
expect "the second run says that both copies were there already" same "$(count_of "$out" 'is already a copy of')" 2
expect "...and that SHA256SUMS had the lines" same "$(count_of "$out" 'SHA256SUMS already has the line of each copy')" 1
snap "$d3" > "$tmp/snap3b"
expect "no file was written again, none was added and none changed (the places on the disk and the sums are the same)" cmp -s "$tmp/snap3a" "$tmp/snap3b"
run sh "$script" "$d3" "$v"
snap "$d3" > "$tmp/snap3c"
expect "the third run is the same" cmp -s "$tmp/snap3a" "$tmp/snap3c"
endgroup

# ---- 4 ---------------------------------------------------------------------------------------------------------------------------------
group "4 the check line of the notes passes for a person who has only a copy"
d4="$tmp/r4"
make_release "$d4"
run sh "$script" "$d4" "$v"
p4="$tmp/only_copy"
mkdir "$p4"
cp "$d4/$sdmg" "$d4/SHA256SUMS" "$p4/"
person "$p4" "$notes_check"
expect "the dmg's copy and SHA256SUMS: exit 0" same "$rc" 0
expect "...and it says OK for the copy" has "$out" "$sdmg: OK"
rm -f "$p4/$sdmg"
cp "$d4/$szip" "$p4/$szip"
person "$p4" "$notes_check"
expect "the zip's copy and SHA256SUMS: exit 0" same "$rc" 0
expect "...and it says OK for the zip's copy" has "$out" "$szip: OK"
endgroup

# ---- 5 ---------------------------------------------------------------------------------------------------------------------------------
group "5 the same line passes for a person who has only the versioned file, and the line of the install page still does"
p5="$tmp/only_versioned"
mkdir "$p5"
cp "$d4/$dmg" "$d4/SHA256SUMS" "$p5/"
person "$p5" "$notes_check"
expect "the versioned dmg and SHA256SUMS: exit 0" same "$rc" 0
expect "...and it says OK for the dmg" has "$out" "$dmg: OK"
p5b="$tmp/versioned_and_licences"
mkdir "$p5b"
cp "$d4/$dmg" "$d4/THIRD-PARTY-LICENSES.txt" "$d4/SHA256SUMS" "$p5b/"
person "$p5b" "$notes_check"
expect "the dmg, the licences and SHA256SUMS in one folder, as the notes say to save them: exit 0" same "$rc" 0
person "$p5b" "shasum -a 256 -c SHA256SUMS"
expect "the old line, with no --ignore-missing, would fail there: the line of the copy has no file (this is why the notes carry the flag)" same "$rc" 1
p5c="$tmp/dmg_and_sha256"
mkdir "$p5c"
cp "$d4/$dmg" "$d4/$dmg.sha256" "$p5c/"
person "$p5c" "$install_check"
expect "the dmg and its .sha256, with the line of the install page: exit 0" same "$rc" 0
expect "...and it says OK for the dmg" has "$out" "$dmg: OK"
person "$d4" "$notes_check"
expect "the whole folder of the release: exit 0" same "$rc" 0
endgroup

# ---- 6 ---------------------------------------------------------------------------------------------------------------------------------
group "6 and the line fails when it should: a changed copy, a changed file, a file of the list that is not there at all"
p6="$tmp/changed_copy"
mkdir "$p6"
cp "$d4/$sdmg" "$d4/SHA256SUMS" "$p6/"
printf 'x' >> "$p6/$sdmg"
person "$p6" "$notes_check"
expect "a copy that has one more byte: not 0" same "$rc" 1
expect "...and it says FAILED for it" has "$out" "$sdmg: FAILED"
p6b="$tmp/changed_versioned"
mkdir "$p6b"
cp "$d4/$dmg" "$d4/SHA256SUMS" "$p6b/"
printf 'x' >> "$p6b/$dmg"
person "$p6b" "$notes_check"
expect "a versioned dmg that has one more byte: not 0" same "$rc" 1
p6c="$tmp/renamed_copy"
mkdir "$p6c"
cp "$d4/$sdmg" "$p6c/Cursio-arm64 (1).dmg"
cp "$d4/SHA256SUMS" "$p6c/"
person "$p6c" "$notes_check"
expect "a copy that a browser renamed: not 0, it checked nothing" same "$rc" 1
p6d="$tmp/sums_alone"
mkdir "$p6d"
cp "$d4/SHA256SUMS" "$p6d/"
person "$p6d" "$notes_check"
expect "SHA256SUMS and no file of its list: not 0" same "$rc" 1
endgroup

# ---- 7 ---------------------------------------------------------------------------------------------------------------------------------
group "7 a file that is not there is left out: no copy, no line, and no fault"
d7a="$tmp/r7a"
make_release "$d7a"
rm -f "$d7a/$zip" "$d7a/$zip.sha256"
run sh "$script" "$d7a" "$v"
expect "a release with the dmg and no zip: exit 0" same "$rc" 0
expect "...the dmg has its copy" cmp -s "$d7a/$dmg" "$d7a/$sdmg"
expect "...the zip has none" gone "$d7a/$szip"
expect "...and says why, in its own words" has "$out" "no $zip in $d7a, so no $szip"
expect "...SHA256SUMS has three lines, the one more for the dmg's copy" same "$(lines "$d7a/SHA256SUMS")" 3
d7b="$tmp/r7b"
mkdir "$d7b"
head -c 50000 /dev/urandom > "$d7b/Cursio-$v-x86_64.dmg"
printf 'the licences\n' > "$d7b/THIRD-PARTY-LICENSES.txt"
(cd "$d7b" && shasum -a 256 "Cursio-$v-x86_64.dmg" > "Cursio-$v-x86_64.dmg.sha256" && shasum -a 256 "Cursio-$v-x86_64.dmg" THIRD-PARTY-LICENSES.txt > SHA256SUMS)
snap "$d7b" > "$tmp/snap7b"
run sh "$script" "$d7b" "$v"
expect "the run for Intel Macs, which has no arm64 dmg: exit 0" same "$rc" 0
snap "$d7b" > "$tmp/snap7b2"
expect "...and nothing in the folder changed" cmp -s "$tmp/snap7b" "$tmp/snap7b2"
d7c="$tmp/r7c"
mkdir "$d7c"
run sh "$script" "$d7c" "$v"
expect "an empty folder: exit 0" same "$rc" 0
expect "...and it is still empty" same "$(ls -A "$d7c" | wc -l | tr -d ' ')" 0
d7d="$tmp/r7d"
make_release "$d7d"
rm -f "$d7d/SHA256SUMS"
run sh "$script" "$d7d" "$v"
expect "a release with no SHA256SUMS: exit 0" same "$rc" 0
expect "...both copies are made" same "$(cmp -s "$d7d/$dmg" "$d7d/$sdmg" && cmp -s "$d7d/$zip" "$d7d/$szip" && echo both)" both
expect "...and no SHA256SUMS is made" gone "$d7d/SHA256SUMS"
d7e="$tmp/r7e"
make_release "$d7e"
snap "$d7e" > "$tmp/snap7e"
run sh "$script" "$d7e" 0.1.0-alpha.6
expect "files of ANOTHER version than the one asked for: exit 0" same "$rc" 0
snap "$d7e" > "$tmp/snap7e2"
expect "...nothing is copied and nothing changes" cmp -s "$tmp/snap7e" "$tmp/snap7e2"
endgroup

# ---- 8 ---------------------------------------------------------------------------------------------------------------------------------
group "8 a copy and a line left from another release are replaced where they stand, and not added to"
d8="$tmp/r8"
make_release "$d8"
head -c 1000 /dev/urandom > "$d8/$sdmg"
stale=$(printf 'stale' | shasum -a 256 | cut -d' ' -f1)
(cd "$d8" && shasum -a 256 "$dmg" > S && printf '%s  %s\n' "$stale" "$sdmg" >> S && shasum -a 256 THIRD-PARTY-LICENSES.txt >> S && printf '%s *%s\n' "$stale" "$sdmg" >> S && mv S SHA256SUMS)
run sh "$script" "$d8" "$v"
expect "exit 0" same "$rc" 0
expect "the stale copy is the dmg now" cmp -s "$d8/$dmg" "$d8/$sdmg"
expect "SHA256SUMS has four lines: the dmg, its copy, the licences and the zip's copy" same "$(lines "$d8/SHA256SUMS")" 4
expect "the line of the copy stands second, where the old one stood, with the new hash" same "$(sed -n 2p "$d8/SHA256SUMS")" "$(sum_of "$d8/$dmg")  $sdmg"
expect "only ONE line names the copy: the second old line, in the other form, is gone" same "$(count_of "$d8/SHA256SUMS" "$sdmg\$")" 1
expect "every line holds for the folder" sh -c "cd '$d8' && shasum -a 256 -c SHA256SUMS"
run sh "$script" "$d8" "$v"
snap "$d8" > "$tmp/snap8a"
run sh "$script" "$d8" "$v"
snap "$d8" > "$tmp/snap8b"
expect "and then a run changes nothing again" cmp -s "$tmp/snap8a" "$tmp/snap8b"
endgroup

# ---- 9 ---------------------------------------------------------------------------------------------------------------------------------
group "9 wrong arguments are refused with exit 2, and nothing is written"
d9="$tmp/r9"
make_release "$d9"
snap "$d9" > "$tmp/snap9a"
run sh "$script"
expect "no argument: exit 2, and the usage is said" same "$rc$(has "$err" 'usage: sh release/stable_names.sh DIR VERSION' && echo said)" 2said
run sh "$script" "$d9"
expect "a folder and no version: exit 2" same "$rc" 2
run sh "$script" "$d9" "$v" extra
expect "one argument too many: exit 2" same "$rc" 2
run sh "$script" "$tmp/nowhere" "$v"
expect "a folder that is not there: exit 2, and it is named" same "$rc$(has "$err" "$tmp/nowhere is not a folder" && echo named)" 2named
for wrong in "" "../x" "a/b" "-x" "1 2" 'a*' '$(x)' "a;b"; do
    run sh "$script" "$d9" "$wrong"
    expect "the version '$wrong': exit 2" same "$rc" 2
done
snap "$d9" > "$tmp/snap9b"
expect "after all of them the folder is as it was" cmp -s "$tmp/snap9a" "$tmp/snap9b"
run sh "$script" --help
expect "--help: exit 0, and the usage on the output" same "$rc$(has "$out" 'usage: sh release/stable_names.sh DIR VERSION' && echo said)" 0said
endgroup

# ---- 10 --------------------------------------------------------------------------------------------------------------------------------
group "10 it is plain sh: every shell that is here makes the folder the way sh does"
base10="$tmp/base10"
make_release "$base10"
made=""
for shell in sh dash bash; do
    command -v "$shell" > /dev/null 2>&1 || continue
    cp -R "$base10" "$tmp/r10-$shell"
    run "$shell" "$script" "$tmp/r10-$shell" "$v"
    expect "$shell: exit 0" same "$rc" 0
    expect "$shell: both copies, and the line of each in SHA256SUMS" same "$(cmp -s "$tmp/r10-$shell/$dmg" "$tmp/r10-$shell/$sdmg" && cmp -s "$tmp/r10-$shell/$zip" "$tmp/r10-$shell/$szip" && lines "$tmp/r10-$shell/SHA256SUMS")" 4
    (cd "$tmp/r10-$shell" && find . -type f -exec shasum -a 256 {} + | sort) > "$tmp/sums10-$shell"
    made="$made $shell"
done
expect "sh is one of them" contains " $made " " sh "
for shell in $made; do
    expect "$shell made the same bytes as sh" cmp -s "$tmp/sums10-sh" "$tmp/sums10-$shell"
done
endgroup

echo "$((total - bad)) of $total groups went as drawn"
[ "$bad" -eq 0 ]
