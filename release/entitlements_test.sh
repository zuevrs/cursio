#!/bin/sh
# release/Cursio.entitlements, tried the way the signing step uses it. `codesign` reads the file with a parser of Apple's own, and that parser is stricter than
# the tools that look at a plist (`plutil -lint` says ok to a file that it refuses): a comment that holds two hyphens in a row, which is what a flag written in it
# has, is not XML, and the signing step stopped on the first program with "Failed to parse entitlements" before anything was sealed. A small program that clang
# makes is sealed ad hoc with the options of that step (the hardened runtime and the file), and what it has is looked at. No certificate and no network are used,
# and nothing of the repository is touched.
#
#   sh release/entitlements_test.sh [FILE]     prints one line for each case, and exits 1 when one went the wrong way
#
# FILE is another copy of the entitlements (to see the cases fail on an older file). Without clang, codesign or xmllint the test says so and stops with 0: it has
# nothing to seal or nothing to read the file with.
set -u

here=$(cd "$(dirname "$0")" && pwd)
file=${1:-$here/Cursio.entitlements}
for tool in clang codesign xmllint; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "SKIPPED: $tool is needed to read the file the way the signing step does"
        exit 0
    fi
done
[ -f "$file" ] || { echo "entitlements_test.sh: there is no file $file" >&2; exit 2; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/entitlements.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

pass() { total=$((total + 1)); printf '%-4s %s\n' ok "$1"; }
fail() { total=$((total + 1)); bad=$((bad + 1)); printf '%-4s %s\n     %s\n' FAIL "$1" "$2"; }

# keys_of: the names of the keys that a plist holds, one on a line, sorted (a comment names none of them between key tags).
keys_of() { grep -o '<key>[^<]*</key>' | sort; }

answer=$(xmllint --noout "$file" 2>&1) && pass "the file is XML as a strict reader takes it (a comment holds no two hyphens in a row)" \
    || fail "the file is XML as a strict reader takes it" "$(printf '%s' "$answer" | head -n 2 | tr '\n' ' ')"

printf 'int main(void) { return 0; }\n' > "$tmp/main.c"
clang -o "$tmp/program" "$tmp/main.c" 2>/dev/null || { echo "entitlements_test.sh: clang made no program" >&2; exit 2; }

# The options of the step "Sign the app" of release.yml, with an ad hoc identity: it is the parse of the file and the seal that are tried, and a seal needs no certificate.
answer=$(codesign --force --options runtime --entitlements "$file" --sign - "$tmp/program" 2>&1) && pass "codesign seals a program with the hardened runtime and this file" \
    || fail "codesign seals a program with the hardened runtime and this file" "$(printf '%s' "$answer" | head -n 2 | tr '\n' ' ')"

if codesign -dvv "$tmp/program" 2>&1 | grep -q 'flags=.*runtime'; then
    pass "the sealed program says it has the hardened runtime"
else
    fail "the sealed program says it has the hardened runtime" "$(codesign -dvv "$tmp/program" 2>&1 | sed -n 's/.*flags=//p' | head -n 1)"
fi

have=$(codesign -d --entitlements - --xml "$tmp/program" 2>/dev/null | keys_of)
want=$(keys_of < "$file")
if [ -n "$want" ] && [ "$have" = "$want" ]; then
    pass "the entitlements of the sealed program are the keys of the file and no more ($(printf '%s' "$want" | sed 's/<[^>]*>//g' | tr '\n' ' '))"
else
    fail "the entitlements of the sealed program are the keys of the file and no more" "has: ${have:-none}; the file: ${want:-none}"
fi

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
