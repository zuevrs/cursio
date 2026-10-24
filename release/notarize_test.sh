#!/bin/sh
# release/notarize.sh against a stand-in for `xcrun`, so that what it does with Apple's answers is seen before there is a key to send.
# The stand-in prints what notarytool would: Accepted, Invalid, no answer, or lines of progress around the answer. Nothing leaves the
# computer. What it cannot show is Apple's own service and the real words of notarytool: that stays for the first signed run.
#
#   sh release/notarize_test.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/notarize-test.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/runner"
printf 'a file' > "$tmp/Cursio.zip"

cat > "$tmp/bin/xcrun" <<'STUB'
#!/bin/sh
# STUB_ANSWER says what `xcrun notarytool submit` prints.
echo "$*" >> "$STUB_CALLS"
[ "$1" = notarytool ] || exit 1
case "$2" in
    submit)
        case "$STUB_ANSWER" in
            accepted) echo '{"id":"id-1","status":"Accepted"}' ;;
            invalid) echo '{"id":"id-2","status":"Invalid"}' ;;
            progress) echo 'Waiting for processing to complete.'; echo '{"id":"id-3","status":"Accepted"}'; echo 'Processing complete' ;;
            nothing) echo 'a line that is not JSON'; exit 1 ;;
        esac
        ;;
    log)
        for last in "$@"; do :; done
        echo '{"issues":[{"message":"the binary is not signed with a Developer ID"}]}' > "$last"
        ;;
esac
STUB
chmod +x "$tmp/bin/xcrun"

bad=0
total=0
# try NAME ANSWER WANT [WORD...]: WANT is ok or stop; each WORD must be in what the script printed.
try() {
    name=$1 answer=$2 want=$3
    shift 3
    : > "$tmp/calls"
    if said=$(PATH="$tmp/bin:$PATH" STUB_ANSWER="$answer" STUB_CALLS="$tmp/calls" RUNNER_TEMP="$tmp/runner" \
        NOTARY_KEY_P8_BASE64=$(printf 'the-key-itself' | base64) NOTARY_KEY_ID=KEYID1234 NOTARY_ISSUER_ID=issuer-uuid \
        sh "$here/notarize.sh" "$tmp/Cursio.zip" 2>&1); then got=ok; else got=stop; fi
    total=$((total + 1))
    verdict=ok
    [ "$got" = "$want" ] || verdict="FAIL (it went: $got)"
    for word in "$@"; do
        case "$said" in *"$word"*) ;; *) verdict="FAIL (it did not say '$word')" ;; esac
    done
    case "$said" in *the-key-itself*) verdict="FAIL (it printed the key)" ;; esac
    [ -z "$(ls "$tmp/runner")" ] || verdict="FAIL (it left a folder: $(ls "$tmp/runner"))"
    grep -q -e '--key ' -e '--key-id KEYID1234' "$tmp/calls" || verdict="FAIL (notarytool was not given the key)"
    [ "$verdict" = ok ] || bad=$((bad + 1))
    printf '%-4s %-48s %s\n' "$verdict" "$name" "$want"
    [ "$verdict" = ok ] || echo "     it said: $said"
}

try "Apple accepts"                                      accepted ok   "Accepted (submission id-1)"
try "lines of progress before and after the answer"      progress ok   "Accepted (submission id-3)"
try "Apple says Invalid: its log is shown, then stop"    invalid  stop "Invalid (submission id-2)" "the binary is not signed" "Apple did not accept Cursio.zip"
try "no answer at all"                                   nothing  stop "no answer" "Apple did not accept Cursio.zip"

# Without the three, it says which, and sends nothing.
total=$((total + 1))
if said=$(PATH="$tmp/bin:$PATH" STUB_ANSWER=accepted STUB_CALLS="$tmp/calls" env -u NOTARY_KEY_ID NOTARY_KEY_P8_BASE64=x NOTARY_ISSUER_ID=y \
    sh "$here/notarize.sh" "$tmp/Cursio.zip" 2>&1); then
    bad=$((bad + 1)); printf '%-4s %-48s %s\n' "FAIL" "a missing NOTARY_KEY_ID" "it should stop"
else
    case "$said" in *NOTARY_KEY_ID*) printf '%-4s %-48s %s\n' ok "a missing NOTARY_KEY_ID is named" stop ;;
        *) bad=$((bad + 1)); printf '%-4s %-48s %s\n' "FAIL" "a missing NOTARY_KEY_ID is named" "it did not name it: $said" ;; esac
fi

echo "$((total - bad)) of $total cases went as drawn"
[ "$bad" -eq 0 ]
