#!/bin/sh
# The cases of release/check_tag.sh, each with a copy of Cargo.toml that says what the case needs and the variables that a runner sets.
# The first five are the ones that the release workflow was drawn with: a pull request, a tag that matches, a tag that does not,
# a draft asked for from a branch, and a pre-release tag that matches. The rest are the ways a tag or a version goes wrong by a letter.
#
#   sh release/check_tag_test.sh        prints one line for each case, and exits 1 when one went the wrong way
#
# The versions of the cases (0.1.0, 0.1.0-alpha.1 and the like) are MADE UP to try the script, and none of them is the version of this build: a bump of
# Cargo.toml leaves them as they are. Only case 17 reads the real Cargo.toml and makes its tag from it, so it follows the bump by itself.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/check-tag.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

# try NAME WANT VERSION MODE REF_TYPE REF_NAME [LINE...]
# WANT is ok or stop. For ok each LINE must be a whole line of the output file; for stop each LINE must be in what the script says,
# and the output file must be empty (nothing is handed on to the later steps of a run that stops).
try() {
    name=$1 want=$2 ver=$3 mode=$4 rtype=$5 rname=$6
    shift 6
    if [ -n "$ver" ]; then
        printf '[package]\nname = "cursio"\nversion = "%s"\nedition = "2024"\n\n[dependencies]\nserde = { version = "1" }\n' "$ver" > "$tmp/Cargo.toml"
    else
        printf '[package]\nname = "cursio"\nedition = "2024"\n' > "$tmp/Cargo.toml"
    fi
    : > "$tmp/out"
    if said=$(MODE="$mode" GITHUB_REF_TYPE="$rtype" GITHUB_REF_NAME="$rname" GITHUB_OUTPUT="$tmp/out" sh "$here/check_tag.sh" "$tmp/Cargo.toml" 2>&1); then
        got=ok
    else
        got=stop
    fi
    total=$((total + 1))
    verdict=ok
    [ "$got" = "$want" ] || verdict="FAIL (it went: $got)"
    if [ "$verdict" = ok ]; then
        for line in "$@"; do
            if [ "$want" = ok ]; then
                grep -qx -F -e "$line" "$tmp/out" || verdict="FAIL (no output line '$line')"
            else
                case "$said" in *"$line"*) ;; *) verdict="FAIL (it did not say '$line')" ;; esac
            fi
        done
        if [ "$want" = stop ] && [ -s "$tmp/out" ]; then verdict="FAIL (it wrote output and then stopped)"; fi
    fi
    [ "$verdict" = ok ] || bad=$((bad + 1))
    printf '%-4s %-62s %s\n' "$verdict" "$name" "$want"
    [ "$verdict" = ok ] || echo "     it said: $said"
}

# The five of the drawing.
try "1 pull request: a trial, no tag asked for"                   ok   0.1.0-alpha.1 trial branch "7/merge" "mode=trial" "version=0.1.0-alpha.1" "tag=" "pre=true"
try "2 tag v0.1.0, Cargo.toml 0.1.0: a draft"                     ok   0.1.0         draft tag    v0.1.0 "mode=draft" "version=0.1.0" "tag=v0.1.0" "pre=false"
try "3 tag v0.1.0-alpha.1, Cargo.toml 0.1.0"                      stop 0.1.0         draft tag    v0.1.0-alpha.1 "the tag must be v0.1.0"
try "4 a draft asked for from a branch"                           stop 0.1.0         draft branch main "runs from a tag"
try "5 tag v0.1.0-alpha.1, Cargo.toml 0.1.0-alpha.1: a pre-release" ok 0.1.0-alpha.1 draft tag    v0.1.0-alpha.1 "mode=draft" "version=0.1.0-alpha.1" "tag=v0.1.0-alpha.1" "pre=true"

# A letter wrong.
try "6 the tag lacks its v"                                       stop 0.1.0-alpha.1 draft tag    0.1.0-alpha.1 "the tag must be v0.1.0-alpha.1"
try "7 a tag that only begins like the version (alpha.10)"        stop 0.1.0-alpha.1 draft tag    v0.1.0-alpha.10 "the tag must be v0.1.0-alpha.1"
try "8 a tag that is the version and more (.1.1)"                 stop 0.1.0-alpha.1 draft tag    v0.1.0-alpha.1.1 "the tag must be v0.1.0-alpha.1"
try "9 a tag of the plain version, Cargo.toml says alpha"         stop 0.1.0-alpha.1 draft tag    v0.1.0 "the tag must be v0.1.0-alpha.1"
try "10 a trial does not ask for a tag, a bad one is not looked at" ok 0.1.0         trial tag    vwhatever "mode=trial" "version=0.1.0" "tag=" "pre=false"

# The version itself.
try "11 a version with two numbers"                               stop 1.0           trial branch main "must be like 0.1.0"
try "12 a version with a build label (+)"                         stop 0.1.0+x       trial branch main "must be like 0.1.0"
try "13 a version with a space"                                   stop "0.1.0 beta"  trial branch main "must be like 0.1.0"
try "14 no version line at all"                                   stop ""            trial branch main "no version line"
try "15 a MODE that is neither trial nor draft"                   stop 0.1.0         publish tag  v0.1.0 "must be trial or draft"
try "16 no MODE at all"                                           stop 0.1.0         ""      tag  v0.1.0 "must be trial or draft"

# What a stranger can do with the name of a ref (t6 of the security audit). The runner says by GITHUB_REF_TYPE whether a ref is a tag or a
# branch, so a branch that is named exactly like the tag never makes a draft; a word of the shell in a tag is only ever compared and
# printed in quotes; and a tag with a line break in it cannot write a second line (`mode=trial`) into the file that later steps read.
try "18 a draft from a BRANCH that is named exactly like the tag"  stop 0.1.0         draft  branch v0.1.0 "runs from a tag"
try "19 a tag with a word of the shell in it"                     stop 0.1.0         draft  tag  'v0.1.0$(touch pwned)' "the tag must be v0.1.0"
try "20 a tag with a line break and a line of output in it"       stop 0.1.0         draft  tag  "$(printf 'v0.1.0\nmode=trial')" "the tag must be v0.1.0"

# The real Cargo.toml of this repository, with the tag a person would push for it: what a release run is about to meet.
repo="$here/../Cargo.toml"
if [ -f "$repo" ]; then
    real=$(grep -m1 '^version' "$repo" | cut -d'"' -f2)
    total=$((total + 1))
    : > "$tmp/out"
    if MODE=draft GITHUB_REF_TYPE=tag GITHUB_REF_NAME="v$real" GITHUB_OUTPUT="$tmp/out" sh "$here/check_tag.sh" "$repo" > /dev/null 2>&1 \
        && grep -qx -F -e "version=$real" "$tmp/out"; then
        printf '%-4s %-62s %s\n' ok "17 this repository's Cargo.toml ($real) with the tag v$real" ok
    else
        bad=$((bad + 1))
        printf '%-4s %-62s %s\n' "FAIL" "17 this repository's Cargo.toml ($real) with the tag v$real" "it should pass"
    fi
fi

echo "$((total - bad)) of $total cases went as drawn"
[ "$bad" -eq 0 ]
