#!/bin/sh
# The two files of a release, also under a name that never changes.
#
#   sh release/stable_names.sh DIR VERSION
#
# A release carries the dmg as Cursio-VERSION-arm64.dmg and the zip for Windows as cursio-VERSION-windows-x64.zip. Those names change with every version,
# so a link on a web page cannot know them. GitHub sends https://github.com/OWNER/REPO/releases/latest/download/NAME to the file called NAME in the newest
# release, so a Download button that points there starts the download itself, once the release also has each file under a name with no version in it:
#
#   Cursio-arm64.dmg         a copy of Cursio-VERSION-arm64.dmg
#   cursio-windows-x64.zip   a copy of cursio-VERSION-windows-x64.zip
#
# The versioned files stay exactly as they are. The update check of the program and release/install.sh build their names from the version and check
# them against the .sha256 beside them, and they read nothing else: these two names are read by a person's browser and by no program
# (src/update_check/asset_tests.rs holds that the program's own name functions never give one). They are never renamed: a button, or a link that
# somebody copied into a page or a post, cannot be mended afterwards.
#
# In DIR, for each of the two files that is there (one that is not there is left out and said so; it is no fault: the Intel build has no arm64 dmg, and
# the zip is put on a release by another step than the one that makes the dmg):
#   - the stable name becomes a byte-for-byte copy of the versioned file. A copy that already is one is left as it is.
#   - when DIR has a SHA256SUMS, it gets the line of the copy: the hash of the versioned file under the other name, written as the other lines are
#     (`HEX  NAME`, which `shasum -a 256` prints). A line that was there for that name is replaced where it stands and no other line is touched,
#     so a second run writes nothing at all.
#
# To check a file of a release whichever of the two names it has, a person runs this in the folder that holds it and SHA256SUMS:
#   shasum -a 256 --ignore-missing -c SHA256SUMS
# It passes with only the versioned file or only the copy, fails for a file that is not what the release made, and fails too when it finds no file
# of the list at all (a copy that a browser renamed), so it never passes by checking nothing.
#
# Needs only what a Mac has: cp, cmp, awk and shasum (sha256sum where there is no shasum, as on a plain Linux).
set -eu
LC_ALL=C
export LC_ALL

die() {
    printf 'stable_names: %s\n' "$1" >&2
    exit 2
}
say() {
    printf 'stable_names: %s\n' "$1"
}

case ${1:-} in
    -h | --help)
        printf 'usage: sh release/stable_names.sh DIR VERSION\n'
        exit 0
        ;;
esac
[ "$#" -eq 2 ] || die "usage: sh release/stable_names.sh DIR VERSION"
dir=$1
version=$2
[ -d "$dir" ] || die "$dir is not a folder"
# The version becomes a part of the name of a file that is looked for. It is held to the letters of a tag (no slash, no space, no dash in front).
case $version in
    '' | -* | *[!0-9A-Za-z.+-]*) die "'$version' is not a version" ;;
esac

# What is written is written beside its place in DIR and moved onto it, so that a name that people download never holds half a file.
cleanup() {
    rm -f "$dir"/.stable_names.$$.*
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
part="$dir/.stable_names.$$.part"

# sum_line NAME: the line that shasum -a 256 prints for a file of DIR, `HEX  NAME`.
sum_line() {
    if command -v shasum > /dev/null 2>&1; then
        (cd "$dir" && shasum -a 256 "$1")
    elif command -v sha256sum > /dev/null 2>&1; then
        (cd "$dir" && sha256sum "$1")
    else
        die "neither shasum nor sha256sum is here"
    fi
}

held=""
# make_copy VERSIONED STABLE: STABLE is a copy of VERSIONED, when VERSIONED is in DIR.
make_copy() {
    versioned=$1
    stable=$2
    if [ ! -f "$dir/$versioned" ]; then
        say "no $versioned in $dir, so no $stable"
        return 0
    fi
    [ ! -d "$dir/$stable" ] || die "$dir/$stable is a folder"
    if [ -f "$dir/$stable" ] && cmp -s "$dir/$versioned" "$dir/$stable"; then
        say "$stable is already a copy of $versioned"
    else
        cp "$dir/$versioned" "$part"
        mv -f "$part" "$dir/$stable"
        say "$stable is now a copy of $versioned"
    fi
    held="$held $stable"
}

make_copy "Cursio-$version-arm64.dmg" "Cursio-arm64.dmg"
make_copy "cursio-$version-windows-x64.zip" "cursio-windows-x64.zip"

[ -n "$held" ] || exit 0
sums="$dir/SHA256SUMS"
if [ ! -f "$sums" ]; then
    say "no SHA256SUMS in $dir, so no line for a copy"
    exit 0
fi

# Each copy has ONE line, with the hash of its own bytes (which are the versioned file's): the line of that name that is there is replaced where it
# stands (a second one is dropped), and a name that has none gets its line at the end.
cat "$sums" > "$part"
for name in $held; do
    fresh=$(sum_line "$name")
    awk -v name="$name" -v fresh="$fresh" '
        { rest = $0; sub(/^[0-9A-Fa-f]+ [ *]/, "", rest) }
        rest == name { if (!done) print fresh; done = 1; next }
        { print }
        END { if (!done) print fresh }
    ' "$part" > "$part.next"
    mv -f "$part.next" "$part"
done
if cmp -s "$sums" "$part"; then
    say "SHA256SUMS already has the line of each copy"
else
    mv -f "$part" "$sums"
    say "SHA256SUMS has the line of each copy"
fi
