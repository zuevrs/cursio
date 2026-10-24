#!/bin/sh
# Sends one file (a zip of the app, or the dmg) to Apple's notary service, waits for the answer, and stops unless it is Accepted.
# When Apple refuses, what Apple says is wrong with the file is printed before it stops.
#
#   NOTARY_KEY_P8_BASE64=... NOTARY_KEY_ID=... NOTARY_ISSUER_ID=... sh release/notarize.sh FILE
#
# The three come from the secrets of the same names (docs/RELEASE.md). The key is written to a folder of its own for as long as the
# call takes and taken away at the end. This is run only by .github/workflows/release.yml, and only once the six secrets exist.
# It has never been run: it needs Apple's service and a key. Read it with that in mind.
set -eu

file="${1:-}"
[ -n "$file" ] && [ -f "$file" ] || { echo "usage: notarize.sh FILE" >&2; exit 2; }
: "${NOTARY_KEY_P8_BASE64:?is not set}" "${NOTARY_KEY_ID:?is not set}" "${NOTARY_ISSUER_ID:?is not set}"

tmp=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/notary.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
key="$tmp/AuthKey.p8"
printf '%s' "$NOTARY_KEY_P8_BASE64" | base64 --decode > "$key"

# `submit --wait` exits 0 also when Apple says Invalid, so the answer is read from what it prints, not from its exit status.
xcrun notarytool submit "$file" --key "$key" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER_ID" \
    --wait --timeout 60m --output-format json > "$tmp/answer.json" || true
# The first { to the end of the first JSON object: a line of progress before it, or after it, does no harm.
field() {
    python3 -c '
import json, sys
text = open(sys.argv[1]).read()
start = text.find("{")
answer = json.JSONDecoder().raw_decode(text[start:])[0] if start >= 0 else {}
print(answer.get(sys.argv[2], ""))' "$tmp/answer.json" "$1" 2> /dev/null || true
}
status=$(field status)
id=$(field id)
echo "notarization of $(basename "$file"): ${status:-no answer} (submission ${id:-unknown})"
if [ "$status" != "Accepted" ]; then
    if [ -n "$id" ]; then
        xcrun notarytool log "$id" --key "$key" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER_ID" "$tmp/log.json" || true
        [ ! -f "$tmp/log.json" ] || cat "$tmp/log.json"
    fi
    echo "::error::Apple did not accept $(basename "$file"): ${status:-no answer}"
    exit 1
fi
