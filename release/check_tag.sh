#!/bin/sh
# The first thing a release run does, before it fetches a compiler: it reads the version of Cargo.toml and, when the run is to make a
# DRAFT release, stops unless the tag it runs from is exactly v<that version>. A tag typed wrong would otherwise make a release that
# says one version on its page and another in the app.
#
#   MODE=draft GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.1.0-alpha.1 sh release/check_tag.sh [Cargo.toml]
#
# Reads MODE (trial or draft; the workflow works it out from the event), GITHUB_REF_TYPE and GITHUB_REF_NAME, which the runner sets.
# Writes mode=, version=, tag= and pre= to the file GITHUB_OUTPUT (to the screen when it is not set). pre is true when the version
# has a hyphen (0.1.0-alpha.1): the release is then marked as a pre-release. Says what is wrong in a line that begins ::error::
# (GitHub shows it on the run) and exits 1. release/check_tag_test.sh runs the cases of it.
set -eu

fail() { echo "::error::$*"; exit 1; }

toml="${1:-Cargo.toml}"
[ -f "$toml" ] || fail "there is no $toml"
mode="${MODE:-}"
case "$mode" in trial | draft) ;; *) fail "MODE is '$mode': it must be trial or draft" ;; esac

# The same line, read the same way, as bundle.sh reads it for the app (CFBundleShortVersionString) and the file name takes it from.
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$toml" | head -1)
[ -n "$version" ] || fail "no version line in $toml"
# x.y.z, and after a hyphen the words of a pre-release (alpha.1). No plus: a build label has no place in a file name or a tag here.
printf '%s\n' "$version" | grep -E -q '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$' \
    || fail "the version in $toml is '$version': it must be like 0.1.0 or 0.1.0-alpha.1"

tag=""
if [ "$mode" = draft ]; then
    [ "${GITHUB_REF_TYPE:-}" = tag ] || fail "mode draft runs from a tag: choose the tag in 'Use workflow from' (this run is on ${GITHUB_REF_TYPE:-nothing} ${GITHUB_REF_NAME:-})"
    tag="${GITHUB_REF_NAME:-}"
    [ "$tag" = "v$version" ] || fail "the tag is '$tag' but $toml says $version: the tag must be v$version"
fi
pre=false
case "$version" in *-*) pre=true ;; esac

{
    echo "mode=$mode"
    echo "version=$version"
    echo "tag=$tag"
    echo "pre=$pre"
} >> "${GITHUB_OUTPUT:-/dev/stdout}"
echo "mode $mode, version $version, tag '${tag:-none}'"
