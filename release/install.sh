#!/bin/sh
# Installs Cursio on a Mac with no Gatekeeper wall in the way.
#
#   curl -fsSL https://cursio.dev/install.sh | sh
#   curl -fsSL https://cursio.dev/install.sh | sh -s -- --version 0.1.0-alpha.4
#
# That address is where this file is meant to be served from; nothing serves it yet, and until something does it is run as `sh release/install.sh`.
#
# Why: Cursio has no Apple Developer ID yet, so a disk image that a browser saves carries the quarantine mark, and macOS will not open the app inside
# it at the first try. A file that curl writes carries no mark. This script is that curl: it asks which release is the newest the way the update check
# does (the address of the latest release is asked for and not followed; GitHub answers with the tag), fetches the release's own Cursio-VERSION-arm64.dmg
# and the .sha256 beside it, checks the one against the other, opens the image read-only, copies Cursio.app out of it with ditto into /Applications (or
# ~/Applications when /Applications is not writable) and removes the quarantine mark from the copy if it is there.
#
# It reads the same two files of a release as the update check does, the image and the .sha256 beside it (src/update_check.rs, src/update_check/download.rs):
# rename an asset and change release/install.sh and src/update_check.rs together. release/install_test.sh pins the two to each other.
#
# What it never does: ask for a password, write a file of your shell, send anything anywhere, or install an agent. It touches one Cursio.app in the
# folder it was given and nothing else, and with --uninstall it removes that one. The last line calls main, so a download that is cut short runs nothing.
#
# Exit status: 0 done, 1 something failed, 2 the command line or this Mac is not one it can serve, 3 the release or one of its files is not there.
set -eu

REPO="cursio-dev/cursio"
APP="Cursio.app"
BUNDLE_ID="dev.cursio.terminal"
USER_AGENT="Cursio"
PLIST_BUDDY="/usr/libexec/PlistBuddy"
# The caps and times of the update check's own download (src/update_check/download.rs): a head is given 10 seconds, the checksum file 20, the image 1800.
MAX_DMG_BYTES=400000000
MAX_SUM_BYTES=4096
DMG_SECONDS=1800
SUM_SECONDS=20
PAGE_SECONDS=10
CONNECT_SECONDS=20

work="" mnt="" attached="" stage=""

say() { printf '%s\n' "$*"; }

# die STATUS WORDS...: one sentence on stderr, then the end.
die() {
    status=$1
    shift
    printf 'cursio install: %s\n' "$*" >&2
    exit "$status"
}

usage() {
    cat <<'EOF'
Installs Cursio on a Mac with Apple silicon and macOS 15 or newer.

Usage: sh install.sh [options]

  --version VERSION   install this release (0.1.0-alpha.4 or v0.1.0-alpha.4) and not the newest
  --prefix DIR        put Cursio.app in DIR (default: /Applications, or ~/Applications when that is not writable)
  --dry-run           say what would be done, and do none of it
  --uninstall         remove the Cursio.app that is in the folder (settings and sessions are not touched)
  --help              this text

It fetches the release's own disk image with curl, checks it against the release's own checksum file, copies the app
out of it and removes the quarantine mark from the copy. It never asks for a password, never changes a file of your
shell, never sends anything anywhere and never installs an agent.

Test hooks (used by release/install_test.sh; not for everyday use):
  CURSIO_INSTALL_BASE   a file:// folder in place of the release page: a file `latest` with the tag, and a folder vVERSION for each tag
  CURSIO_INSTALL_UNAME  the words of `uname -sm`, to try a Mac that this one is not
  CURSIO_INSTALL_OSVER  the words of `sw_vers -productVersion`
EOF
}

# What an end leaves behind is taken away: the image is detached, the staging folder and the temporary folder are removed.
cleanup() {
    set +e
    if [ -n "$attached" ]; then detach_image; fi
    if [ -n "$stage" ]; then rm -rf "$stage"; fi
    if [ -n "$work" ]; then rm -rf "$work"; fi
}

# A mounted image that is still busy for a moment is asked again, as release/make_dmg.sh asks.
detach_image() {
    n=0
    while ! hdiutil detach "$mnt" -quiet > /dev/null 2>&1; do
        n=$((n + 1))
        if [ "$n" -ge 4 ]; then
            hdiutil detach "$mnt" -force -quiet > /dev/null 2>&1 || true
            break
        fi
        sleep 1
    done
    attached=""
}

# A version is digits first, then letters, digits, dots and dashes only (0.1.0-alpha.4), never longer than 64 and never with two dots in a row:
# it becomes a part of an address and of a file name, so nothing else gets in.
valid_version() {
    case $1 in
        "" | *[!0-9A-Za-z.-]* | [!0-9]* | *..*) return 1 ;;
    esac
    [ "${#1}" -le 64 ]
}

# absolute DIR: the folder as it was given, from / when it was relative and with no slash at the end.
absolute() {
    case $1 in
        /*) p=$1 ;;
        *) p=$(pwd)/$1 ;;
    esac
    while :; do
        case $p in
            */)
                [ "$p" = "/" ] && break
                p=${p%/}
                ;;
            *) break ;;
        esac
    done
    printf '%s' "$p"
}

# This Mac must be a Mac with Apple silicon that runs macOS 15 or newer: the same line that LSMinimumSystemVersion draws, and the one CPU that the image is
# built for. A shell that runs under Rosetta says x86_64 on a Mac that has Apple silicon, so that Mac is let through.
check_this_mac() {
    if [ -n "${CURSIO_INSTALL_UNAME:-}" ]; then
        words=$CURSIO_INSTALL_UNAME
    else
        words=$(uname -sm) || die 1 "uname gave no answer, so I cannot tell which computer this is"
    fi
    system=${words%% *}
    machine=${words#* }
    [ "$system" = "Darwin" ] || die 2 "this installer is for the Mac app, and this computer runs $system"
    if [ -z "${CURSIO_INSTALL_UNAME:-}" ] && [ "$machine" = "x86_64" ]; then
        if [ "$(sysctl -in hw.optional.arm64 2> /dev/null || true)" = "1" ]; then machine=arm64; fi
    fi
    [ "$machine" = "arm64" ] || die 2 "Cursio is built for Macs with Apple silicon (M1 or newer), and this Mac has an $machine processor"
    if [ -n "${CURSIO_INSTALL_OSVER:-}" ]; then
        osver=$CURSIO_INSTALL_OSVER
    else
        osver=$(sw_vers -productVersion) || die 1 "sw_vers gave no answer, so I cannot tell which macOS this is"
    fi
    major=${osver%%.*}
    case $major in
        "" | *[!0-9]*) die 1 "I cannot read the version of macOS from '$osver'" ;;
    esac
    [ "$major" -ge 15 ] || die 2 "Cursio needs macOS 15 or newer, and this Mac runs macOS $osver"
}

# peek URL: asks GitHub about one address and follows nothing. $code is the status ("000" when nothing answered) and $where the address it sent
# us to ("" when it sent us nowhere). Only the head is asked, so a page or a file is never read here. -q comes first so that no .curlrc of
# the person's changes what is asked. The words are those of the update check's own head (head_words in src/update_check/download.rs).
peek() {
    code=000 where=""
    answer=$(curl -q --silent --head --max-time "$PAGE_SECONDS" --proto '=https' --proto-redir '=https' --max-redirs 0 --user-agent "$USER_AGENT" --output /dev/null --write-out '%{http_code} %{redirect_url}' -- "$1" 2> /dev/null) || answer=""
    case $answer in
        [0-9][0-9][0-9]\ *)
            code=${answer%% *}
            where=${answer#* }
            ;;
        [0-9][0-9][0-9]) code=$answer ;;
    esac
}

# fetch URL FILE MAX_BYTES SECONDS: one file from exactly that address, which is not followed anywhere else, and not more than MAX_BYTES of it.
# The words are those of the update check's own download (get_words in src/update_check/download.rs).
fetch() {
    curl -q --silent --fail --proto '=https' --proto-redir '=https' --max-redirs 0 --connect-timeout "$CONNECT_SECONDS" --max-time "$4" --max-filesize "$3" --user-agent "$USER_AGENT" --output "$2" -- "$1" 2> /dev/null || return 1
    [ -f "$2" ] && [ "$(wc -c < "$2" | tr -d ' ')" -le "$3" ]
}

# A file of a release may be sent on to GitHub's own file hosts and to no other: https, the host whole (no user, no port), one of three.
allowed_host() {
    case $1 in
        https://github.com/* | https://objects.githubusercontent.com/* | https://release-assets.githubusercontent.com/*) return 0 ;;
    esac
    return 1
}

# latest_version: sets $version from the newest release, asked the way the update check asks.
latest_version() {
    if [ -n "$hook_dir" ]; then
        [ -f "$hook_dir/latest" ] || die 3 "Cursio's repository is not public yet, so there is no release to fetch"
        tag=""
        read -r tag < "$hook_dir/latest" || true
    else
        command -v curl > /dev/null 2>&1 || die 1 "curl is not here, and this installer needs it"
        page="https://github.com/$REPO/releases"
        peek "$page/latest"
        case $code in
            301 | 302 | 303 | 307 | 308) ;;
            404) die 3 "Cursio's repository is not public yet, so there is no release to fetch" ;;
            000) die 1 "I could not reach github.com; is the network up?" ;;
            *) die 1 "GitHub answered $code for the page of the latest release, and I did not expect that" ;;
        esac
        case $where in
            "$page" | "$page/") die 3 "Cursio has no release yet: its page of releases has none that is published" ;;
            "$page/tag/"?*) tag=${where#"$page/tag/"} ;;
            *) die 1 "GitHub sent the page of the latest release to an address that I do not know, so I did not follow it" ;;
        esac
    fi
    case $tag in
        v*) version=${tag#v} ;;
        *) die 1 "the newest release is called '$tag', which is not a tag that I know" ;;
    esac
    valid_version "$version" || die 1 "the newest release is called '$tag', which is not a tag that I know"
}

# obtain NAME MAX_BYTES SECONDS: the release's file called NAME, put in the temporary folder.
obtain() {
    if [ -n "$hook_dir" ]; then
        [ -f "$hook_dir/v$version/$1" ] || die 3 "release $version has no $1"
        cp "$hook_dir/v$version/$1" "$work/$1" || die 1 "I could not copy $1"
        return 0
    fi
    peek "$release_url/$1"
    case $code in
        200) from="$release_url/$1" ;;
        301 | 302 | 303 | 307 | 308)
            allowed_host "$where" || die 1 "GitHub sent $1 to an address that is not one of its own file hosts, so I did not follow it"
            from=$where
            ;;
        404) die 3 "release $version has no $1" ;;
        000) die 1 "I could not reach github.com; is the network up?" ;;
        *) die 1 "GitHub answered $code for $1, and I did not expect that" ;;
    esac
    fetch "$from" "$work/$1" "$2" "$3" || die 1 "the download of $1 failed"
}

# verify NAME: the checksum file says what the image is, in its first line (HEX and NAME, as shasum writes it), and the image is that. The line is
# read and written again whole, so that the file from the net cannot make shasum look at another file or use another way.
verify() {
    sum="" named=""
    [ "$(wc -c < "$work/$1.sha256" | tr -d ' ')" -le "$MAX_SUM_BYTES" ] || return 1
    read -r sum named < "$work/$1.sha256" || true
    named=${named#\*}
    case $sum in
        *[!0-9A-Fa-f]*) return 1 ;;
    esac
    [ "${#sum}" -eq 64 ] || return 1
    [ "$named" = "$1" ] || return 1
    printf '%s  %s\n' "$sum" "$1" > "$work/check.sha256"
    (cd "$work" && shasum -a 256 -c check.sha256 > /dev/null 2>&1)
}

# app_field APP KEY: one entry of the app's Info.plist, or nothing.
app_field() {
    "$PLIST_BUDDY" -c "Print :$2" "$1/Contents/Info.plist" 2> /dev/null || true
}

has_mark() { xattr -r "$1" 2> /dev/null | grep -qF "com.apple.quarantine"; }

do_install() {
    dest="$prefix/$APP"
    dmg_name="Cursio-$version-arm64.dmg"
    if [ -n "$hook_dir" ]; then
        release_url="file://$hook_dir/v$version"
    else
        release_url="https://github.com/$REPO/releases/download/v$version"
    fi
    if [ "$dry" = 1 ]; then
        say "Cursio $version: this is a dry run, so none of this is done."
        say "  fetch   $release_url/$dmg_name.sha256"
        say "  fetch   $release_url/$dmg_name"
        say "  check   shasum -a 256 -c, the image against the line of the checksum file"
        say "  attach  hdiutil attach -nobrowse -readonly, at a folder of its own"
        say "  copy    ditto $APP to $dest (an app that is there is moved aside first, then removed)"
        say "  clear   xattr -dr com.apple.quarantine on the copy, if the mark is on it"
        say "  detach  hdiutil detach"
        return 0
    fi
    work=$(mktemp -d "${TMPDIR:-/tmp}/cursio-install.XXXXXX") || die 1 "I could not make a temporary folder"
    obtain "$dmg_name.sha256" "$MAX_SUM_BYTES" "$SUM_SECONDS"
    obtain "$dmg_name" "$MAX_DMG_BYTES" "$DMG_SECONDS"
    verify "$dmg_name" || die 1 "the checksum of the download is not the one in the release's own checksum file, so nothing was installed"
    mnt="$work/image"
    mkdir "$mnt"
    hdiutil attach "$work/$dmg_name" -nobrowse -readonly -noverify -noautoopen -mountpoint "$mnt" < /dev/null > /dev/null 2>&1 || die 1 "the disk image would not open"
    attached=1
    src="$mnt/$APP"
    if [ -L "$src" ] || [ ! -d "$src" ]; then die 1 "the disk image has no $APP in it"; fi
    [ "$(app_field "$src" CFBundleIdentifier)" = "$BUNDLE_ID" ] || die 1 "the app in the disk image is not Cursio's, so nothing was installed"
    old=""
    if [ -d "$dest" ] && [ ! -L "$dest" ]; then old=$(app_field "$dest" CFBundleShortVersionString); fi
    had=0
    if [ -e "$dest" ] || [ -L "$dest" ]; then had=1; fi
    if ! { mkdir -p "$prefix" 2> /dev/null && [ -w "$prefix" ]; }; then
        die 1 "I cannot write in $prefix; give --prefix DIR for a folder that you can write in"
    fi
    # The copy is made beside its place and moved in, so a copy that fails leaves the app that was there as it was.
    stage="$prefix/.cursio-install.$$"
    rm -rf "$stage"
    mkdir "$stage" "$stage/new" || die 1 "I could not make a folder in $prefix"
    ditto "$src" "$stage/new/$APP" || die 1 "I could not copy the app out of the disk image"
    xattr -dr com.apple.quarantine "$stage/new/$APP" 2> /dev/null || true
    if [ "$had" = 1 ]; then
        mv "$dest" "$stage/old" || die 1 "I could not move the Cursio.app that is there out of the way; is it owned by someone else?"
    fi
    if ! mv "$stage/new/$APP" "$dest"; then
        if [ -e "$stage/old" ]; then mv "$stage/old" "$dest" || true; fi
        die 1 "I could not put the new $APP in $prefix"
    fi
    rm -rf "$stage"
    stage=""
    detach_image
    if has_mark "$dest"; then
        die 1 "Cursio is in $dest, but macOS has marked it as downloaded; clear the mark with: xattr -dr com.apple.quarantine \"$dest\""
    fi
    if [ "$had" = 0 ]; then
        say "Installed Cursio $version in $dest. Open it from Spotlight or Launchpad, or with: open \"$dest\""
    elif [ -z "$old" ]; then
        say "Replaced the Cursio.app that was there with $version in $dest. If Cursio is open, quit it, then open it again with: open \"$dest\""
    elif [ "$old" = "$version" ]; then
        say "Reinstalled Cursio $version in $dest. If Cursio is open, quit it, then open it again with: open \"$dest\""
    else
        say "Replaced Cursio $old with $version in $dest. If Cursio is open, quit it, then open it again with: open \"$dest\""
    fi
}

# --uninstall: the one Cursio.app in the folder, if it is Cursio's (a real folder, with Cursio's identifier), and nothing else.
do_uninstall() {
    dest="$prefix/$APP"
    if [ ! -e "$dest" ] && [ ! -L "$dest" ]; then
        die 1 "there is no Cursio.app in $prefix; give --prefix DIR if it is in another folder"
    fi
    if [ -L "$dest" ] || [ ! -d "$dest" ]; then die 1 "$dest is not Cursio's app, so I left it alone"; fi
    [ "$(app_field "$dest" CFBundleIdentifier)" = "$BUNDLE_ID" ] || die 1 "$dest is not Cursio's app, so I left it alone"
    if [ "$dry" = 1 ]; then
        say "This is a dry run: I would remove $dest, and nothing else."
        return 0
    fi
    rm -rf "$dest" || die 1 "I could not remove $dest; is it owned by someone else?"
    say "Removed $dest. Your settings and sessions were not touched."
}

main() {
    trap cleanup EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    version="" version_given=0 prefix="" prefix_given=0 dry=0 uninstall=0 hook_dir=""
    while [ $# -gt 0 ]; do
        case $1 in
            --version)
                [ $# -ge 2 ] || die 2 "--version needs a version, like --version 0.1.0-alpha.4"
                version=$2
                version_given=1
                shift 2
                ;;
            --version=*)
                version=${1#--version=}
                version_given=1
                shift
                ;;
            --prefix)
                [ $# -ge 2 ] || die 2 "--prefix needs a folder"
                prefix=$2
                prefix_given=1
                shift 2
                ;;
            --prefix=*)
                prefix=${1#--prefix=}
                prefix_given=1
                shift
                ;;
            --dry-run)
                dry=1
                shift
                ;;
            --uninstall)
                uninstall=1
                shift
                ;;
            -h | --help)
                usage
                exit 0
                ;;
            *) die 2 "I do not know the word $1; --help lists the ones I do" ;;
        esac
    done
    if [ "$version_given" = 1 ]; then
        version=${version#v}
        valid_version "$version" || die 2 "I cannot read '$version' as a version; one looks like 0.1.0-alpha.4"
        if [ "$uninstall" = 1 ]; then die 2 "--uninstall takes no --version"; fi
    fi
    if [ "$prefix_given" = 1 ] && [ -z "$prefix" ]; then die 2 "--prefix needs a folder"; fi
    if [ -n "${CURSIO_INSTALL_BASE:-}" ]; then
        case $CURSIO_INSTALL_BASE in
            file://*) hook_dir=${CURSIO_INSTALL_BASE#file://} ;;
            *) die 2 "CURSIO_INSTALL_BASE must be a file:// folder; it is a hook for the tests of this script" ;;
        esac
        hook_dir=${hook_dir%/}
    fi
    check_this_mac
    if [ "$prefix_given" = 1 ]; then
        prefix=$(absolute "$prefix")
    elif [ -w /Applications ]; then
        prefix=/Applications
    else
        [ -n "${HOME:-}" ] || die 1 "HOME is not set, so I do not know where ~/Applications is; give --prefix DIR"
        prefix="$HOME/Applications"
    fi
    if [ "$uninstall" = 1 ]; then
        do_uninstall
        return 0
    fi
    if [ "$version_given" = 0 ]; then latest_version; fi
    do_install
}

main "$@"
