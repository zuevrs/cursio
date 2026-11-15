#!/bin/sh
# The cases of release/install.sh, the install of Cursio that has no Gatekeeper wall.
#
#   sh release/install_test.sh        prints one line for each group of cases, and exits 1 when one went the wrong way
#
# It needs only what macOS has (hdiutil, ditto, xattr, shasum, curl). A stand-in release is made in a temporary folder: a dummy Cursio.app that
# carries the quarantine mark, its disk image and its .sha256. The installer reads it through CURSIO_INSTALL_BASE (a file:// folder), and a stand-in
# `curl` answers the cases that are about GitHub's own words (a 404, a redirect to another host). Nothing is fetched from a network, no real Cursio is
# installed or opened, and nothing under /Applications or ~/Applications is touched: every run gives --prefix or --dry-run, a HOME of its own and a
# temporary folder of its own, so a leftover of the installer shows up in them.
#
# The versions of the stand-in releases (0.1.0-alpha.8 and 0.1.0-alpha.9) are MADE UP to try the script. They are not the version of this build.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
install="$here/install.sh"
[ -f "$install" ] || { echo "install_test.sh: $install is not there"; exit 1; }
[ "$(uname -s)" = "Darwin" ] || { echo "install_test.sh: this is a thing of macOS (hdiutil)"; exit 1; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/install-test.XXXXXX")
home="$tmp/home"      # the HOME of every run: it must stay empty (no rc file, no ~/Applications)
tdir="$tmp/tmp"       # the TMPDIR of every run: it must be empty when the run has ended
rel="$tmp/release"    # the stand-in release page: `latest` and a folder for each tag
cwd="$tmp"            # where a run starts
out="$tmp/out"
err="$tmp/err"
mkdir -p "$home" "$tdir" "$rel"
v8=0.1.0-alpha.8
v9=0.1.0-alpha.9

detach_wait() {
    n=0
    until hdiutil detach "$1" -quiet > /dev/null 2>&1; do
        n=$((n + 1))
        if [ "$n" -ge 4 ]; then hdiutil detach "$1" -force -quiet > /dev/null 2>&1 || true; break; fi
        sleep 2
    done
}
# An image that a run of the installer (or this test) left attached keeps its folder alive. It is let go before the folder is emptied or removed, so
# that one broken run fails the checks of its own group and not those of every group after it.
let_go_leaks() {
    for m in "$tdir"/cursio-install.*/image "$tmp"/mnt-*; do
        if [ -d "$m" ]; then hdiutil detach "$m" -force -quiet > /dev/null 2>&1 || true; fi
    done
}
cleanup() {
    let_go_leaks
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# ---- the stand-in release ------------------------------------------------------------------------------------------------------------

# make_app DIR VERSION: DIR/Cursio.app, a program and an Info.plist with Cursio's identifier, both marked as a browser would mark a download.
make_app() {
    app="$1/Cursio.app"
    rm -rf "$1"
    mkdir -p "$app/Contents/MacOS"
    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>
<key>CFBundleExecutable</key><string>cursio</string>
<key>CFBundleShortVersionString</key><string>$2</string>
</dict></plist>
EOF
    printf '#!/bin/sh\necho "stand-in Cursio %s"\n' "$2" > "$app/Contents/MacOS/cursio"
    chmod 755 "$app/Contents/MacOS/cursio"
    xattr -w com.apple.quarantine '0081;5f000000;Safari;' "$app" "$app/Contents/MacOS/cursio"
}

# make_image APP OUT.dmg [NAME]: the image of an app, which holds it under the name Cursio.app or under NAME. Made as release/make_dmg.sh makes it (an
# empty image mounted at a folder of our own and filled with ditto; `hdiutil create -srcfolder` mounts under /Volumes, which a sandboxed run refuses).
make_image() {
    rw="$tmp/rw.dmg"
    mnt="$tmp/mnt-build"
    rm -f "$rw" "$2"
    mkdir -p "$mnt"
    hdiutil create -size 6m -fs HFS+ -volname Cursio -type UDIF -ov "$rw" > /dev/null
    hdiutil attach "$rw" -readwrite -noverify -nobrowse -noautoopen -mountpoint "$mnt" > /dev/null
    ditto "$1" "$mnt/${3:-Cursio.app}"
    ln -s /Applications "$mnt/Applications"
    sync
    detach_wait "$mnt"
    hdiutil convert "$rw" -format UDZO -o "$2" > /dev/null
    rm -rf "$rw" "$mnt"
}

# make_release VERSION: rel/vVERSION/ with the image and its .sha256, written as `shasum -a 256 NAME` writes it in the release's own folder.
make_release() {
    d="$rel/v$1"
    mkdir -p "$d"
    make_app "$tmp/src-$1" "$1"
    make_image "$tmp/src-$1/Cursio.app" "$d/Cursio-$1-arm64.dmg"
    (cd "$d" && shasum -a 256 "Cursio-$1-arm64.dmg" > "Cursio-$1-arm64.dmg.sha256")
}

# make_odd_release DIR KIND: a release whose image opens and then turns out wrong: the Cursio.app in it has another identifier (foreign), or the image
# holds an app of another name and no Cursio.app (noapp).
make_odd_release() {
    d="$1/v0.1.0-alpha.6"
    mkdir -p "$d"
    make_app "$tmp/src-odd" 0.1.0-alpha.6
    case $2 in
        foreign)
            sed -i '' 's|dev.cursio.terminal|com.example.other|' "$tmp/src-odd/Cursio.app/Contents/Info.plist"
            make_image "$tmp/src-odd/Cursio.app" "$d/Cursio-0.1.0-alpha.6-arm64.dmg"
            ;;
        noapp) make_image "$tmp/src-odd/Cursio.app" "$d/Cursio-0.1.0-alpha.6-arm64.dmg" Other.app ;;
    esac
    (cd "$d" && shasum -a 256 "Cursio-0.1.0-alpha.6-arm64.dmg" > "Cursio-0.1.0-alpha.6-arm64.dmg.sha256")
    printf 'v0.1.0-alpha.6\n' > "$1/latest"
}

echo "install_test.sh: making the stand-in releases (about 30 seconds)" >&2
make_release "$v8"
make_release "$v9"
printf 'v%s\n' "$v9" > "$rel/latest"
make_odd_release "$tmp/release-foreign" foreign
make_odd_release "$tmp/release-noapp" noapp

# ---- the stand-in curl ---------------------------------------------------------------------------------------------------------------

fake="$tmp/fake"
mkdir -p "$fake/bin" "$fake/files"
cp "$rel/v$v9"/* "$fake/files/"
cat > "$fake/bin/curl" <<'EOF'
#!/bin/sh
# A curl that never touches a network. What GitHub would say is in FAKE_DIR: latest.code and latest.where for the page of the latest release,
# dl.code and dl.where for a file of a release (in `where`, NAME stands for the name of the file that was asked for), and files/NAME for the
# files that a fetch is given. Every call is written to FAKE_DIR/log, one line each.
printf '%s\n' "$*" >> "$FAKE_DIR/log"
[ "$1" = "-q" ] || { echo "stand-in curl: -q is not the first word" >&2; exit 2; }
head=0 out="" last=""
while [ $# -gt 0 ]; do
    case $1 in
        --head) head=1 ;;
        --output) out=$2; shift ;;
        --write-out) shift ;;
    esac
    last=$1
    shift
done
name=${last##*/}
name=${name%%\?*}
if [ "$head" = 1 ]; then
    case $last in
        */releases/latest) which=latest ;;
        */releases/download/*) which=dl ;;
        *) exit 22 ;;
    esac
    code=$(cat "$FAKE_DIR/$which.code")
    where=$(sed "s|NAME|$name|" "$FAKE_DIR/$which.where")
    printf '%s %s' "$code" "$where"
    exit 0
fi
[ -f "$FAKE_DIR/files/$name" ] || exit 22
cp "$FAKE_DIR/files/$name" "$out"
EOF
chmod 755 "$fake/bin/curl"

# web LATEST_CODE LATEST_WHERE DL_CODE DL_WHERE: what the stand-in curl answers from now on; the log of its calls starts again.
web() {
    printf '%s' "$1" > "$fake/latest.code"
    printf '%s' "$2" > "$fake/latest.where"
    printf '%s' "$3" > "$fake/dl.code"
    printf '%s' "$4" > "$fake/dl.where"
    : > "$fake/log"
}

# ---- running the installer and reading what it did -----------------------------------------------------------------------------------

# inst [VAR=VALUE ...] COMMAND...: runs the command with a HOME and a TMPDIR of the test's own and none of the installer's hooks but the ones given.
# Its output is in $out and $err and its status in $rc. The TMPDIR is emptied first, so what is in it afterwards is of this run only.
inst() {
    rc=0
    : > "$out"
    : > "$err"
    let_go_leaks
    rm -rf "$tdir" 2> /dev/null || true
    mkdir -p "$tdir"
    (cd "$cwd" && env -u CURSIO_INSTALL_BASE -u CURSIO_INSTALL_UNAME -u CURSIO_INSTALL_OSVER HOME="$home" TMPDIR="$tdir" "$@") > "$out" 2> "$err" || rc=$?
}
inst_web() { inst PATH="$fake/bin:$PATH" FAKE_DIR="$fake" "$@"; }

same() { [ "$1" = "$2" ]; }
has() { grep -qF -- "$2" "$1"; }
lacks() { ! grep -qF -- "$2" "$1"; }
empty() { [ ! -s "$1" ]; }
gone() { [ ! -e "$1" ] && [ ! -L "$1" ]; }
empty_dir() { [ -z "$(ls -A "$1")" ]; }
lines() { wc -l < "$1" | tr -d ' '; }
has_mark() { xattr -p com.apple.quarantine "$1" > /dev/null 2>&1; }
no_mark() { ! has_mark "$1" && ! xattr -r "$1" 2> /dev/null | grep -qF com.apple.quarantine; }
not_attached() { ! hdiutil info | grep -qF "$(basename "$tmp")"; }
# app_is PREFIX VERSION: the app in PREFIX is the stand-in of that version. It is READ and never run: a copy that still carried the quarantine mark
# (a broken installer, tried on purpose) hung for minutes when it was run, so a run would hang this test instead of failing it.
app_is() {
    [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$1/Cursio.app/Contents/Info.plist" 2> /dev/null)" = "$2" ] &&
        [ -x "$1/Cursio.app/Contents/MacOS/cursio" ] &&
        grep -qF "stand-in Cursio $2" "$1/Cursio.app/Contents/MacOS/cursio"
}
last_word_of_line() { sed -n "${2}p" "$1" | awk '{print $NF}'; }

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

base="file://$rel"

# ---- 1 ---------------------------------------------------------------------------------------------------------------------------------
group "1 installs the newest release into a prefix, with no quarantine mark and nothing left behind"
p1="$tmp/apps1"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix "$p1"
expect "exit 0" same "$rc" 0
expect "ONE line on stdout" same "$(lines "$out")" 1
expect "the line says what was done and where" has "$out" "Installed Cursio $v9 in $p1/Cursio.app."
expect "the line says how to open it" has "$out" "open \"$p1/Cursio.app\""
expect "nothing on stderr" empty "$err"
expect "the app is there, with its program, of that version" app_is "$p1" "$v9"
expect "(control) the app in the release carried the mark" has_mark "$tmp/src-$v9/Cursio.app"
mkdir -p "$tmp/mnt-ctl"
hdiutil attach "$rel/v$v9/Cursio-$v9-arm64.dmg" -readonly -noverify -nobrowse -noautoopen -mountpoint "$tmp/mnt-ctl" < /dev/null > /dev/null || true
carried=no
if has_mark "$tmp/mnt-ctl/Cursio.app"; then carried=yes; fi
detach_wait "$tmp/mnt-ctl"
expect "(control) the app in the image carried it too" same "$carried" yes
expect "xattr -p says the mark is absent from the app" no_mark "$p1/Cursio.app"
expect "...and from the program inside it" no_mark "$p1/Cursio.app/Contents/MacOS/cursio"
expect "the prefix holds the app and nothing else" same "$(ls -A "$p1")" "Cursio.app"
expect "the temporary folder is gone" empty_dir "$tdir"
expect "the image is no longer attached" not_attached
expect "nothing was written in the home folder (no rc file)" empty_dir "$home"
endgroup

# ---- 2 ---------------------------------------------------------------------------------------------------------------------------------
group "2 a wrong or unreadable checksum refuses, and nothing is left behind"
p2="$tmp/apps2"
bad_rel="$tmp/release-bad"
mkdir -p "$bad_rel/v0.1.0-alpha.7"
cp "$rel/v$v9/Cursio-$v9-arm64.dmg" "$bad_rel/v0.1.0-alpha.7/Cursio-0.1.0-alpha.7-arm64.dmg"
printf 'v0.1.0-alpha.7\n' > "$bad_rel/latest"
sum=$(shasum -a 256 "$rel/v$v9/Cursio-$v9-arm64.dmg" | cut -d' ' -f1)
dmg7=Cursio-0.1.0-alpha.7-arm64.dmg
# The control: the same folder with the RIGHT sum installs, so each refusal below is the sum's doing and not a fault of the stand-in.
printf '%s  %s\n' "$sum" "$dmg7" > "$bad_rel/v0.1.0-alpha.7/$dmg7.sha256"
inst CURSIO_INSTALL_BASE="file://$bad_rel" sh "$install" --prefix "$p2"
expect "(control) the right sum installs: exit 0" same "$rc" 0
expect "(control) ...and the app is there" test -d "$p2/Cursio.app"
rm -rf "$p2"
check_refused() { # check_refused WHAT SUMFILE_CONTENT
    printf '%s' "$2" > "$bad_rel/v0.1.0-alpha.7/$dmg7.sha256"
    inst CURSIO_INSTALL_BASE="file://$bad_rel" sh "$install" --prefix "$p2"
    expect "$1: exit 1" same "$rc" 1
    expect "$1: it says so" has "$err" "checksum"
    expect "$1: nothing on stdout" empty "$out"
    expect "$1: no prefix and no app were made" gone "$p2"
    expect "$1: the temporary folder is gone" empty_dir "$tdir"
    expect "$1: the image was never attached" not_attached
}
check_refused "a sum of another file" "$(printf '%064d' 0)  $dmg7
"
check_refused "a sum that names another file" "$sum  Other-0.1.0-alpha.7-arm64.dmg
"
check_refused "a line that is not a sum" "not a sum at all
"
check_refused "an empty file" ""
rm "$bad_rel/v0.1.0-alpha.7/$dmg7.sha256"
inst CURSIO_INSTALL_BASE="file://$bad_rel" sh "$install" --prefix "$p2"
expect "no .sha256 at all: exit 3" same "$rc" 3
expect "no .sha256 at all: nothing was made" gone "$p2"
expect "no .sha256 at all: the temporary folder is gone" empty_dir "$tdir"
endgroup

# ---- 3 ---------------------------------------------------------------------------------------------------------------------------------
group "3 a Mac that cannot run Cursio is refused in one sentence, before anything is asked"
p3="$tmp/apps3"
nowhere="file://$tmp/nowhere"
refuse() { # refuse WHAT UNAME OSVER WORD
    inst CURSIO_INSTALL_BASE="$nowhere" CURSIO_INSTALL_UNAME="$2" CURSIO_INSTALL_OSVER="$3" sh "$install" --prefix "$p3"
    expect "$1: exit 2" same "$rc" 2
    expect "$1: the sentence says '$4'" has "$err" "$4"
    expect "$1: ONE line, on stderr" same "$(lines "$err")$(wc -c < "$out" | tr -d ' ')" "10"
    expect "$1: nothing was made" gone "$p3"
}
refuse "an Intel Mac" "Darwin x86_64" 15.6 "Apple silicon"
refuse "macOS 14" "Darwin arm64" 14.7.1 "macOS 15 or newer"
refuse "macOS 9" "Darwin arm64" 9.9 "macOS 15 or newer"
refuse "Linux" "Linux x86_64" 15.6 "Mac app"
accept() { # accept WHAT OSVER
    inst CURSIO_INSTALL_BASE="$base" CURSIO_INSTALL_UNAME="Darwin arm64" CURSIO_INSTALL_OSVER="$2" sh "$install" --dry-run --prefix "$p3"
    expect "$1: accepted" same "$rc" 0
}
accept "macOS 15.0" 15.0
accept "macOS 26.5.1" 26.5.1
inst CURSIO_INSTALL_BASE="$base" CURSIO_INSTALL_OSVER="not a version" sh "$install" --dry-run --prefix "$p3"
expect "a macOS version that cannot be read: exit 1" same "$rc" 1
if [ "$(uname -m)" = "arm64" ] && arch -x86_64 /usr/bin/true > /dev/null 2>&1; then
    inst CURSIO_INSTALL_BASE="$base" arch -x86_64 /bin/sh "$install" --dry-run --prefix "$p3"
    expect "an Apple silicon Mac whose shell runs under Rosetta (uname says x86_64) is accepted" same "$rc" 0
else
    echo "     note: no Rosetta on this Mac, so the case of a shell under Rosetta was not run"
fi
expect "nothing was made by the accepted ones" gone "$p3"
endgroup

# ---- 4 ---------------------------------------------------------------------------------------------------------------------------------
group "4 no public release: exit 3 and the words 'not public yet'"
p4="$tmp/apps4"
mkdir -p "$tmp/release-empty"
inst CURSIO_INSTALL_BASE="file://$tmp/release-empty" sh "$install" --prefix "$p4"
expect "no page of the latest release: exit 3" same "$rc" 3
expect "it says not public yet" has "$err" "not public yet"
expect "nothing was made" gone "$p4"
inst CURSIO_INSTALL_BASE="file://$tmp/release-empty" sh "$install" --dry-run --prefix "$p4"
expect "a dry run reads the page too: exit 3" same "$rc" 3
inst CURSIO_INSTALL_BASE="$base" sh "$install" --version 0.1.0-alpha.1 --prefix "$p4"
expect "a version that is not there: exit 3" same "$rc" 3
expect "it names the version" has "$err" "0.1.0-alpha.1"
expect "nothing was made by either" gone "$p4"
expect "the temporary folder is gone" empty_dir "$tdir"
endgroup

# ---- 5 ---------------------------------------------------------------------------------------------------------------------------------
group "5 --version picks one, and then asks for no page of the latest release"
p5="$tmp/apps5"
mkdir -p "$tmp/release-by-name"
ln -s "$rel/v$v8" "$tmp/release-by-name/v$v8"
inst CURSIO_INSTALL_BASE="file://$tmp/release-by-name" sh "$install" --version "$v8" --prefix "$p5"
expect "the version by its number, with no 'latest' page at all: exit 0" same "$rc" 0
expect "it is that version that was put there" app_is "$p5" "$v8"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --version "v$v8" --prefix "$p5"
expect "the version by its tag (v in front): exit 0" same "$rc" 0
expect "...and not the newest, which the page names" app_is "$p5" "$v8"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --version="$v9" --prefix "$p5"
expect "--version=VERSION: exit 0" same "$rc" 0
expect "it is that version" app_is "$p5" "$v9"
endgroup

# ---- 6 ---------------------------------------------------------------------------------------------------------------------------------
group "6 a second run replaces cleanly, and touches nothing else in the folder"
p6="$tmp/apps6"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --version "$v8" --prefix "$p6"
mkdir -p "$p6/Cursio.app/Contents" "$p6/Other.app"
printf 'old' > "$p6/Cursio.app/Contents/old-only.txt"
printf 'mine' > "$p6/notes.txt"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix "$p6"
expect "exit 0" same "$rc" 0
expect "ONE line, which says what was replaced by what" has "$out" "Replaced Cursio $v8 with $v9 in $p6/Cursio.app."
expect "the line says to quit Cursio if it is open" has "$out" "quit it"
expect "it is the new program" app_is "$p6" "$v9"
expect "a file of the old app is gone (a replace, not a merge)" gone "$p6/Cursio.app/Contents/old-only.txt"
expect "no hidden copy of either was left in the folder" same "$(ls -A "$p6")" "$(printf 'Cursio.app\nOther.app\nnotes.txt')"
expect "the other app and the note are as they were" same "$(cat "$p6/notes.txt")$(ls -A "$p6/Other.app" | wc -l | tr -d ' ')" "mine0"
expect "no mark on the new app" no_mark "$p6/Cursio.app"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix "$p6"
expect "the same version again: exit 0 and 'Reinstalled'" has "$out" "Reinstalled Cursio $v9 in $p6/Cursio.app."
expect "the temporary folder is gone" empty_dir "$tdir"
endgroup

# ---- 7 ---------------------------------------------------------------------------------------------------------------------------------
group "7 --dry-run says the steps and does none of them"
p7="$tmp/apps7"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --dry-run --prefix "$p7"
expect "exit 0" same "$rc" 0
expect "it says it is a dry run" has "$out" "dry run"
expect "it names the file it would take" has "$out" "Cursio-$v9-arm64.dmg"
expect "it names the checksum file" has "$out" "Cursio-$v9-arm64.dmg.sha256"
expect "it names the place it would copy to" has "$out" "$p7/Cursio.app"
expect "it names each tool" has "$out" "hdiutil attach"
expect "no prefix was made" gone "$p7"
expect "the temporary folder is empty" empty_dir "$tdir"
expect "the home folder is empty" empty_dir "$home"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --dry-run
if [ -w /Applications ]; then want=/Applications; else want="$home/Applications"; fi
expect "with no --prefix the folder is $want" has "$out" "$want/Cursio.app"
expect "and ~/Applications was not made" empty_dir "$home"
endgroup

# ---- 8 ---------------------------------------------------------------------------------------------------------------------------------
group "8 --uninstall removes the app and nothing else"
p8="$tmp/apps8"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix "$p8"
mkdir -p "$p8/Other.app"
printf 'mine' > "$p8/notes.txt"
inst sh "$install" --uninstall --dry-run --prefix "$p8"
expect "a dry run says it would remove it: exit 0" has "$out" "would remove $p8/Cursio.app"
expect "...and removes nothing" app_is "$p8" "$v9"
inst sh "$install" --uninstall --prefix "$p8"
expect "exit 0" same "$rc" 0
expect "ONE line, which says what was removed" has "$out" "Removed $p8/Cursio.app."
expect "it says that settings and sessions were not touched" has "$out" "were not touched"
expect "the app is gone" gone "$p8/Cursio.app"
expect "the other app and the note are still there" same "$(ls -A "$p8")" "$(printf 'Other.app\nnotes.txt')"
inst sh "$install" --uninstall --prefix "$p8"
expect "a second time: exit 1, nothing to remove" same "$rc" 1
expect "it says there is no Cursio app" has "$err" "no Cursio.app"
mkdir -p "$p8/foreign/Cursio.app/Contents"
printf '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.other</string></dict></plist>\n' > "$p8/foreign/Cursio.app/Contents/Info.plist"
inst sh "$install" --uninstall --prefix "$p8/foreign"
expect "a Cursio.app that is not Cursio's is left alone: exit 1" same "$rc" 1
expect "...and is still there" test -d "$p8/foreign/Cursio.app"
expect "...and the sentence says it is not Cursio's" has "$err" "not Cursio's"
mkdir -p "$p8/linked"
ln -s "$p8/Other.app" "$p8/linked/Cursio.app"
inst sh "$install" --uninstall --prefix "$p8/linked"
expect "a link named Cursio.app is left alone: exit 1" same "$rc" 1
expect "...and is still a link" test -L "$p8/linked/Cursio.app"
endgroup

# ---- 9 ---------------------------------------------------------------------------------------------------------------------------------
group "9 the command line: bad words are exit 2 and make nothing, odd places work"
p9="$tmp/apps9"
inst sh "$install" --frobnicate
expect "an unknown word: exit 2, and the word is named" same "$rc$(has "$err" frobnicate && echo named)" "2named"
inst sh "$install" --prefix
expect "--prefix with no folder: exit 2" same "$rc" 2
inst sh "$install" --version
expect "--version with no version: exit 2" same "$rc" 2
for hostile in '../etc' 'a b' '' '1/2' '.5' '0.1..2' '1;touch' '-1' "$(printf '1%.0s' $(seq 1 70))"; do
    inst CURSIO_INSTALL_BASE="$base" sh "$install" --version "$hostile" --prefix "$p9"
    expect "version '$hostile': exit 2" same "$rc" 2
done
inst CURSIO_INSTALL_BASE="$base" sh "$install" --version "\$(touch $tmp/pwned)" --prefix "$p9"
expect "a command in a version is never run" gone "$tmp/pwned"
expect "none of them made anything" gone "$p9"
inst sh "$install" --uninstall --version "$v9" --prefix "$p9"
expect "--uninstall with --version: exit 2" same "$rc" 2
inst sh "$install" --help
expect "--help: exit 0 and the words of the options" same "$rc$(has "$out" -- --dry-run && has "$out" -- --uninstall && has "$out" -- --prefix && echo all)" "0all"
expect "--help names the three test hooks as such" same "$(has "$out" CURSIO_INSTALL_BASE && has "$out" CURSIO_INSTALL_UNAME && has "$out" CURSIO_INSTALL_OSVER && has "$out" "Test hooks" && echo all)" all
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix "$tmp/with space/Apps"
expect "a prefix with a space in it: exit 0" same "$rc" 0
expect "...and the app is in it" app_is "$tmp/with space/Apps" "$v9"
mkdir -p "$tmp/cwd9"
cwd="$tmp/cwd9"
inst CURSIO_INSTALL_BASE="$base" sh "$install" --prefix some/where//
cwd="$tmp"
expect "a relative prefix is read from where the run starts: exit 0" same "$rc" 0
expect "...and the app is in it" app_is "$tmp/cwd9/some/where" "$v9"
inst CURSIO_INSTALL_BASE="http://example.com/x" sh "$install" --dry-run
expect "a hook that is not a file:// folder: exit 2" same "$rc" 2
endgroup

# ---- 10 --------------------------------------------------------------------------------------------------------------------------------
group "10 GitHub's own words, through the stand-in curl: 404, redirects and hosts"
p10="$tmp/apps10"
p10x="$tmp/apps10x"
tag_page="https://github.com/cursio-dev/cursio/releases/tag/v$v9"
web 404 "" 404 ""
inst_web sh "$install" --prefix "$p10"
expect "a 404 on the page of the latest release: exit 3" same "$rc" 3
expect "...and it says not public yet" has "$err" "not public yet"
expect "...after ONE request" same "$(lines "$fake/log")" 1
expect "nothing was made" gone "$p10"
web 503 "" 404 ""
inst_web sh "$install" --prefix "$p10"
expect "a 503 is a failure and not 'not public yet': exit 1" same "$rc$(has "$err" 503 && echo said)" "1said"
web 302 "https://github.com/cursio-dev/cursio/releases" 404 ""
inst_web sh "$install" --prefix "$p10"
expect "a release page that has no tag in it (no full release yet): exit 3" same "$rc$(has "$err" "no release yet" && echo said)" "3said"
web 302 "https://github.com/someone-else/cursio/releases/tag/v$v9" 404 ""
inst_web sh "$install" --prefix "$p10"
expect "a tag of ANOTHER repository (a rename) is not taken: exit 1" same "$rc" 1
web 302 "https://evil.example/cursio-dev/cursio/releases/tag/v$v9" 404 ""
inst_web sh "$install" --prefix "$p10"
expect "a page of another host is not taken: exit 1" same "$rc" 1
web 302 "$tag_page" 404 ""
inst_web sh "$install" --dry-run --prefix "$p10"
expect "the newest is read from the redirect: the dry run names it" has "$out" "Cursio-$v9-arm64.dmg"
expect "...and the address of the image on GitHub's page of the release" has "$out" "https://github.com/cursio-dev/cursio/releases/download/v$v9/Cursio-$v9-arm64.dmg"
expect "...and of its checksum, beside it" has "$out" "https://github.com/cursio-dev/cursio/releases/download/v$v9/Cursio-$v9-arm64.dmg.sha256"
expect "...after ONE request, and none for the files" same "$(lines "$fake/log")" 1
web 302 "$tag_page" 302 "https://release-assets.githubusercontent.com/github-production-release-asset/NAME?sig=a&x=1"
inst_web sh "$install" --prefix "$p10"
expect "a redirect to GitHub's file host: exit 0" same "$rc" 0
expect "...and the app is there" app_is "$p10" "$v9"
expect "five requests: the page, then a head and a fetch for each of the two files" same "$(lines "$fake/log")" 5
expect "every request has -q as its FIRST word (no .curlrc is read)" same "$(grep -c '^-q ' "$fake/log")" 5
expect "no request follows a redirect by itself (no -L)" same "$(grep -cE -- ' (-L|--location)( |$)' "$fake/log")" 0
expect "every request is https only" same "$(grep -c -- '--proto =https' "$fake/log")" 5
expect "every fetch takes no redirect by itself" same "$(grep -v -- '--head' "$fake/log" | grep -c -- '--max-redirs 0')" 2
expect "every fetch has a size cap" same "$(grep -v -- '--head' "$fake/log" | grep -c -- '--max-filesize')" 2
expect "the fetch is of the address that the redirect named, whole" same "$(last_word_of_line "$fake/log" 5)" "https://release-assets.githubusercontent.com/github-production-release-asset/Cursio-$v9-arm64.dmg?sig=a&x=1"
for foreign in "https://evil.example/NAME" "https://github.com@evil.example/NAME" "https://objects.githubusercontent.com:8443/NAME" "http://objects.githubusercontent.com/NAME" "https://objects.githubusercontent.com.evil.example/NAME" "ftp://github.com/NAME"; do
    web 302 "$tag_page" 302 "$foreign"
    inst_web sh "$install" --prefix "$p10x"
    expect "a file sent to $foreign is refused: exit 1" same "$rc" 1
    expect "...it was not asked: no request but heads" same "$(grep -vc -- '--head' "$fake/log")" 0
done
expect "...and nothing was made" gone "$p10x"
web 302 "$tag_page" 404 ""
inst_web sh "$install" --version "$v9" --prefix "$p10x"
expect "the image is not on the release page: exit 3" same "$rc" 3
expect "...and the sentence names the version" has "$err" "$v9"
endgroup

# ---- 11 --------------------------------------------------------------------------------------------------------------------------------
group "11 the addresses and the names are the ones of the updater and of the release"
web 302 "https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.4" 404 ""
inst_web sh "$install" --dry-run --prefix "$tmp/apps11"
dmg_url=$(grep -o 'https://[^ ]*arm64\.dmg' "$out" | head -1)
sha_url=$(grep -o 'https://[^ ]*arm64\.dmg\.sha256' "$out" | head -1)
expect "the dry run gave an address for the image" test -n "$dmg_url"
expect "the test of the updater pins this very address for the image" has "$root/src/update_check/download_tests.rs" "\"$dmg_url\""
expect "the updater asks for the checksum at the address of the image and .sha256" same "$sha_url" "$dmg_url.sha256"
expect "...as its own test says" has "$root/src/update_check/download_tests.rs" 'releases/download/{TAG}/{NAME}.sha256'
expect "the page of the latest release is the updater's" has "$root/src/update_check/tests.rs" '"https://github.com/cursio-dev/cursio/releases/latest"'
expect "the release workflow makes the image under this name" has "$root/.github/workflows/release.yml" 'dmg="Cursio-$VERSION-arm64.dmg"'
expect "...and its checksum as NAME.sha256 (a line of 'HEX  NAME')" has "$root/.github/workflows/release.yml" 'shasum -a 256 "$dmg" > "$dmg.sha256"'
expect "the installer names the same file, in its own words" has "$install" 'Cursio-$version-arm64.dmg'
expect "...and holds the identifier that bundle.sh writes" has "$root/bundle.sh" '<key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>'
expect "...and the one that bundle.sh writes is the one the installer looks for" has "$install" 'BUNDLE_ID="dev.cursio.terminal"'
# The words and the numbers of the update check's download, one by one: a curl option that one of them has and the other lacks is a difference to look at.
both_say() { grep -qF -- "\"$1\"" "$root/src/update_check/download.rs" && grep -qF -- " $1 " "$install"; }
for option in --silent --head --fail --proto --proto-redir --max-redirs --connect-timeout --max-time --max-filesize --user-agent; do
    expect "$option is a word of the update check's curl and of the installer's" both_say "$option"
done
pin() { grep -qF -- "$2" "$root/$1" && grep -qF -- "$3" "$install"; }
expect "the user agent is the update check's" pin src/update_check.rs 'const USER_AGENT: &str = "Cursio";' 'USER_AGENT="Cursio"'
expect "the largest image is the update check's" pin src/update_check/download.rs 'MOST_BYTES: u64 = 400_000_000;' 'MAX_DMG_BYTES=400000000'
expect "the largest checksum file is the update check's" pin src/update_check/download.rs 'MOST_SUM_BYTES: u64 = 4096;' 'MAX_SUM_BYTES=4096'
expect "the time of the image is the update check's" pin src/update_check/download.rs 'FILE_SECONDS: &str = "1800";' 'DMG_SECONDS=1800'
expect "the time of the checksum file is the update check's" pin src/update_check/download.rs 'QUICK_SECONDS: &str = "20";' 'SUM_SECONDS=20'
expect "the time of a head is the update check's" pin src/update_check/download.rs '"--head", "--max-time", "10"' 'PAGE_SECONDS=10'
expect "the hosts a file may come from are the update check's three" pin src/update_check/download.rs '["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"]' 'https://github.com/* | https://objects.githubusercontent.com/* | https://release-assets.githubusercontent.com/*'
endgroup

# ---- 12 --------------------------------------------------------------------------------------------------------------------------------
group "12 the script itself: POSIX, no sudo, no rc file, a cut download installs nothing, dash runs it"
expect "sh parses it" sh -n "$install"
expect "dash parses it" /bin/dash -n "$install"
expect "it starts with set -eu" has "$install" "set -eu"
expect "no sudo outside a comment" sh -c "! grep -nE '^[^#]*sudo' '$install'"
expect "no shell rc file is named outside a comment" sh -c "! grep -nE '^[^#]*[.](zshrc|bashrc|profile|zprofile|zshenv|bash_profile)' '$install'"
expect "no curl without -q first" sh -c "! grep -E '^[^#]*curl -' '$install' | grep -v 'curl -q '"
expect "no curl follows a redirect (-L)" sh -c "! grep -nE '^[^#]*(curl[^#]* -L|--location)' '$install'"
expect "the last line calls main, so a cut download calls nothing" same "$(grep -v '^[[:space:]]*$' "$install" | tail -1)" 'main "$@"'
count=$(lines "$install")
pc="$tmp/apps12"
for percent in 20 45 70 95; do
    head -n $((count * percent / 100)) "$install" > "$tmp/cut.sh"
    inst CURSIO_INSTALL_BASE="$base" sh "$tmp/cut.sh" --prefix "$pc"
    expect "cut at $percent% of its lines: nothing is installed" gone "$pc"
done
sed '$d' "$install" > "$tmp/cut.sh"
inst CURSIO_INSTALL_BASE="$base" sh "$tmp/cut.sh" --prefix "$pc"
expect "without its last line: exit 0 and no output" same "$rc,$(wc -c < "$out" | tr -d ' '),$(wc -c < "$err" | tr -d ' ')" "0,0,0"
expect "without its last line: nothing is installed" gone "$pc"
inst CURSIO_INSTALL_BASE="$base" /bin/dash "$install" --prefix "$pc"
expect "dash runs the whole install: exit 0" same "$rc" 0
expect "...and the app is there" app_is "$pc" "$v9"
expect "...with the same one line" has "$out" "Installed Cursio $v9 in $pc/Cursio.app."
endgroup

# ---- 13 --------------------------------------------------------------------------------------------------------------------------------
group "13 an image that opens and then turns out wrong: refused, and the image is let go"
p13="$tmp/apps13"
inst CURSIO_INSTALL_BASE="file://$tmp/release-foreign" sh "$install" --prefix "$p13"
expect "an app with another identifier: exit 1" same "$rc" 1
expect "...and the sentence says it is not Cursio's" has "$err" "not Cursio's"
expect "...nothing on stdout" empty "$out"
expect "...no prefix and no app were made" gone "$p13"
expect "...the temporary folder is gone" empty_dir "$tdir"
expect "...the image is no longer attached" not_attached
inst CURSIO_INSTALL_BASE="file://$tmp/release-noapp" sh "$install" --prefix "$p13"
expect "an image with no Cursio.app: exit 1" same "$rc" 1
expect "...and the sentence says there is none" has "$err" "no Cursio.app"
expect "...no prefix and no app were made" gone "$p13"
expect "...the temporary folder is gone" empty_dir "$tdir"
expect "...the image is no longer attached" not_attached
endgroup

echo "$((total - bad)) of $total groups went as drawn"
[ "$bad" -eq 0 ]
