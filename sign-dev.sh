#!/bin/sh
# Makes the certificate that signs the builds you run while you work on Cursio, so that macOS keeps what you allowed
# it (the screen, the microphone, speech) from one build to the next. A build without it is signed ad hoc, which is a
# new thing for the system each time, and it asks again.
#
#   ./sign-dev.sh            makes the certificate, once, and says what is left to do
#   ./sign-dev.sh --trust    has the system trust it for signing code (it asks for your password, as it does for
#                            any certificate that is trusted by hand)
#   ./sign-dev.sh --status   says where things stand
#   ./sign-dev.sh --remove   deletes the keychain file, with the certificate and its key
#
# Everything is in a keychain file of its own, ~/Library/Keychains/cursio-dev.keychain-db: your login keychain is
# not read and not changed, and the file is not in the list of keychains the system looks in (./bundle.sh is told
# where it is). The keychain has no password, which is as safe as the file is: it only holds this one certificate
# and its key, and only `codesign` is let use the key without asking. The certificate is good for signing code and
# nothing else, and it is yours alone: it says nothing to anyone else about what the code is.
#
# ./bundle.sh signs with it by itself once it is there and trusted (CURSIO_SIGN names another certificate to use).
set -eu

[ "$(uname -s)" = "Darwin" ] || { echo "sign-dev.sh: signing of builds is a thing of macOS"; exit 1; }

NAME="Cursio Dev Signing"
KC="${CURSIO_DEV_KEYCHAIN:-$HOME/Library/Keychains/cursio-dev.keychain-db}"
work=""
cert=""
cleanup() {
    [ -z "$work" ] || rm -rf "$work"
    [ -z "$cert" ] || rm -f "$cert"
}
trap cleanup EXIT

have_identity() { [ -f "$KC" ] && security find-identity -p codesigning "$KC" 2>/dev/null | grep -q "\"$NAME\""; }
trusted() { [ -f "$KC" ] && security find-identity -v -p codesigning "$KC" 2>/dev/null | grep -q "\"$NAME\""; }

status() {
    if ! have_identity; then
        echo "There is no certificate yet: ./sign-dev.sh makes it."
    elif trusted; then
        echo "The certificate \"$NAME\" is there and trusted: ./bundle.sh signs builds with it."
    else
        echo "The certificate \"$NAME\" is there, but the system does not trust it for signing yet:"
        echo "run ./sign-dev.sh --trust (the system asks for your password once). Until then builds are signed ad hoc."
    fi
}

make() {
    if have_identity; then
        status
        return
    fi
    umask 077
    work=$(mktemp -d "${TMPDIR:-/tmp}/cursio-sign.XXXXXX")
    # `security create-keychain` puts the new keychain in the list of the ones the system looks in: it is taken
    # out again, so that the list is as it was.
    before=$(security list-keychains -d user | sed 's/^[[:space:]]*"//; s/"[[:space:]]*$//')
    cat > "$work/openssl.cnf" <<'CNF'
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Cursio Dev Signing
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
subjectKeyIdentifier = hash
CNF
    /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -keyout "$work/key.pem" -out "$work/cert.pem" -days 3650 \
        -config "$work/openssl.cnf" 2>/dev/null
    secret=$(/usr/bin/openssl rand -hex 16)
    /usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/identity.p12" \
        -passout "pass:$secret" 2>/dev/null
    mkdir -p "$(dirname "$KC")"
    security create-keychain -p "" "$KC"
    # The list as it was (one keychain to a line; a path may have spaces in it).
    old_ifs=$IFS
    IFS='
'
    set -f
    # shellcheck disable=SC2086
    set -- $before
    set +f
    IFS=$old_ifs
    security list-keychains -d user -s "$@" >/dev/null
    security set-keychain-settings "$KC"
    security unlock-keychain -p "" "$KC"
    security import "$work/identity.p12" -k "$KC" -P "$secret" -T /usr/bin/codesign >/dev/null
    security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "" "$KC" >/dev/null 2>&1 || true
    echo "Made the certificate \"$NAME\" in $KC"
    status
}

case "${1:-}" in
    "") make ;;
    --status) status ;;
    --trust)
        have_identity || make
        cert=$(mktemp "${TMPDIR:-/tmp}/cursio-cert.XXXXXX")
        security find-certificate -c "$NAME" -p "$KC" > "$cert"
        # The system asks for your password here: it is for the system, not for this script.
        security add-trusted-cert -p codeSign -k "$KC" "$cert"
        status
        ;;
    --remove)
        if [ -f "$KC" ]; then
            security delete-keychain "$KC" && echo "Deleted $KC"
        else
            echo "There is nothing to delete."
        fi
        ;;
    *)
        echo "usage: ./sign-dev.sh [--trust | --status | --remove]"
        exit 2
        ;;
esac
