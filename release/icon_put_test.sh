#!/bin/sh
# The choices of icon/put_icon.sh, each in a throwaway folder with a stand-in for xcrun and for actool. Nothing of Xcode is used, so the cases
# go the same on a Mac that has Xcode and on one that has the Command Line Tools only.
#
#   sh release/icon_put_test.sh        prints one line for each case, and exits 1 when one went the wrong way
set -eu

here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/icon-put.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0

# The hash of the package of a checkout as Assets.car.made says it: every file of icon/AppIcon.icon, sorted, hashed, and the hashes hashed.
package_hash() { (cd "$1" && find icon/AppIcon.icon -type f | sort | xargs shasum -a 256 | shasum -a 256 | cut -d' ' -f1); }

# keep CAR WORDS ROOT: a kept file that holds WORDS and the file beside it, made from the package of ROOT by "Xcode 26.6".
keep() {
    mkdir -p "$(dirname "$1")"
    printf '%s' "$2" > "$1"
    printf 'Xcode 26.6 17F113\n2026-11-10\n%s\n' "$(package_hash "$3")" > "$1.made"
}

# A checkout with a small package and the kept file where the release keeps it.
root=$tmp/root
mkdir -p "$root/icon/AppIcon.icon/Assets" "$tmp/bin" "$tmp/xcode/usr/bin"
printf '{}\n' > "$root/icon/AppIcon.icon/icon.json"
printf 'a picture' > "$root/icon/AppIcon.icon/Assets/mascot.png"
keep "$root/release/icon/Assets.car" "the kept file" "$root"

# A Mac that has the Command Line Tools only: xcrun finds no actool.
printf '#!/bin/sh\nexit 1\n' > "$tmp/bin/xcrun"
# The actool of an Xcode. STUB_ACTOOL says what it does: good makes an Assets.car; warns says "warning" and exits with 0 and no file, as an
# Xcode older than 26 does.
cat > "$tmp/xcode/usr/bin/actool" <<'STUB'
#!/bin/sh
out=""
while [ $# -gt 0 ]; do
    [ "$1" = --compile ] && out=$2
    shift
done
case "$STUB_ACTOOL" in
    good) echo "from the stand-in actool" > "$out/Assets.car" ;;
    warns) echo "warning: the stand-in cannot read icon/AppIcon.icon" ;;
esac
STUB
chmod +x "$tmp/bin/xcrun" "$tmp/xcode/usr/bin/actool"

# put ROOT DEVELOPER_DIR ICON_ASSETS_CAR STUB_ACTOOL: put_icon in ROOT into an empty app folder; prints what it said and then the key it set.
# An empty word is a variable that is not set.
app=$tmp/app
put() {
    rm -rf "$app"
    mkdir -p "$app/Contents/Resources"
    (cd "$1" && DEVELOPER_DIR="$2" ICON_ASSETS_CAR="$3" STUB_ACTOOL="$4" PATH="$tmp/bin:$PATH" \
        sh -eu -c '. "$1"; put_icon "$2"; echo "icon_name=$icon_name"' sh "$here/../icon/put_icon.sh" "$app") 2>&1 || true
}

KEY='icon_name=<key>CFBundleIconName</key><string>AppIcon</string>'
# verdict NAME SAID CAR KEY WORD...: CAR is what the app's Assets.car holds (none: there is none), KEY is yes when CFBundleIconName was set.
# Each WORD must be in what put_icon said, and a WORD that begins with ! must not be.
verdict() {
    name=$1 said=$2 want_car=$3 want_key=$4
    shift 4
    got_car=none
    [ ! -f "$app/Contents/Resources/Assets.car" ] || got_car=$(cat "$app/Contents/Resources/Assets.car")
    got_key=no
    case "$said" in *"$KEY"*) got_key=yes ;; esac
    why=""
    [ "$got_car" = "$want_car" ] || why="Assets.car holds '$got_car', not '$want_car'"
    [ "$got_key" = "$want_key" ] || why="the key is set: $got_key, not $want_key"
    for word in "$@"; do
        case "$word" in
            '!'*) case "$said" in *"${word#!}"*) why="it said '${word#!}'" ;; esac ;;
            *) case "$said" in *"$word"*) ;; *) why="it did not say '$word'" ;; esac ;;
        esac
    done
    total=$((total + 1))
    if [ -z "$why" ]; then
        printf '%-4s %s\n' ok "$name"
    else
        bad=$((bad + 1))
        printf '%-4s %s (%s)\n     it said: %s\n' FAIL "$name" "$why" "$said"
    fi
}

said=$(put "$root" "" "" "")
verdict "1 no actool and a fresh kept file: copied, the key set, the note says so" "$said" "the kept file" yes \
    "note: no actool here; taking the precompiled release/icon/Assets.car (Xcode 26.6)"

# The package changed after the kept file was made: another hash.
cp -R "$root" "$tmp/changed"
printf 'one more line\n' >> "$tmp/changed/icon/AppIcon.icon/icon.json"
said=$(put "$tmp/changed" "" "" "")
verdict "2 no actool and the package changed since: not copied, no key, the note says OLD" "$said" none no \
    "note: release/icon/Assets.car is OLD (icon/AppIcon.icon changed since); the old form of the icon is used" "!taking the precompiled"

said=$(put "$root" "$tmp/xcode" "" good)
verdict "3 a working actool: its own compile wins over a fresh kept file" "$said" "from the stand-in actool" yes "!precompiled" "!OLD"

# Extra cases, for what put_icon does besides.
keep "$tmp/other/Assets.car" "the other kept file" "$root"
said=$(put "$root" "$tmp/xcode" "$tmp/other/Assets.car" warns)
verdict "4 an actool that only warns, ICON_ASSETS_CAR names another file: that one is taken" "$said" "the other kept file" yes \
    "could not be compiled (warning: the stand-in cannot read" "taking the precompiled $tmp/other/Assets.car (Xcode 26.6)"

said=$(put "$root" "" "$tmp/none/Assets.car" "")
verdict "5 no actool and no kept file: the old form, in the old words" "$said" none no \
    "note: no actool (Xcode) here; the old form of the icon is used" "!taking the precompiled" "!OLD"

# icon/make_assets_car.sh, run with a stand-in Xcode in a copy of the package, makes the two files that put_icon then takes: both read the hash alike.
mkdir -p "$tmp/made/icon" "$tmp/made_xcode/usr/bin"
cp -R "$root/icon/AppIcon.icon" "$tmp/made/icon/"
cp "$here/../icon/put_icon.sh" "$here/../icon/make_assets_car.sh" "$tmp/made/icon/"
cp "$tmp/xcode/usr/bin/actool" "$tmp/made_xcode/usr/bin/actool"
printf '#!/bin/sh\nprintf "Xcode 26.6\\nBuild version 17F113\\n"\n' > "$tmp/made_xcode/usr/bin/xcodebuild"
chmod +x "$tmp/made_xcode/usr/bin/xcodebuild"
(cd "$tmp/made" && DEVELOPER_DIR="$tmp/made_xcode" STUB_ACTOOL=good sh icon/make_assets_car.sh > /dev/null)
said=$(put "$tmp/made" "" "" "")
verdict "6 make_assets_car.sh makes the two files and put_icon takes them" "$said" "from the stand-in actool" yes \
    "taking the precompiled release/icon/Assets.car (Xcode 26.6)"

# bundle.sh is what runs put_icon: without these two lines no build has the new form.
total=$((total + 1))
if grep -qxF '. icon/put_icon.sh' "$here/../bundle.sh" && grep -qxF 'put_icon "$app"' "$here/../bundle.sh"; then
    printf '%-4s %s\n' ok "7 bundle.sh sources icon/put_icon.sh and calls put_icon on the app"
else
    printf '%-4s %s\n' FAIL "7 bundle.sh does not source icon/put_icon.sh and call put_icon on the app"
    bad=$((bad + 1))
fi

echo "$((total - bad)) of $total cases went as drawn"
[ "$bad" -eq 0 ]
