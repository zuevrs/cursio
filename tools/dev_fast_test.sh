#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
tmp=$(mktemp -d "${TMPDIR:-/tmp}/dev-fast.XXXXXXXX")
trap 'rm -rf "$tmp"' 0
trap 'exit 1' INT TERM HUP
export CURSIO_DEV_TARGET_ROOT="$tmp/target"
export CURSIO_PAR_TOOLS="$tmp/scans"
root=$CURSIO_DEV_TARGET_ROOT
lock=$root/.dev_fast.lock
fast=./tools/dev_fast.sh

fail() { printf 'FAIL %s\n' "$*" >&2; exit 1; }
has() {
    for expected do
        case "$result" in *"$expected"*) ;; *) fail "missing $expected in $result" ;; esac
    done
}
busy() {
    status=0
    result=$("$fast" check --dry-run "$@" 2>&1) || status=$?
    [ "$status" = 3 ] || fail "expected lock exit 3, got $status"
    has 'lock busy'
}

result=$("$fast" --dry-run check)
has "CURSIO_BUILD=dev cargo check --locked --release --target-dir $root/dev_headless --no-default-features" \
    "CURSIO_BUILD=dev cargo check --locked --release --target-dir $root/dev_offscreen --features offscreen"
result=$("$fast" check --native-browser --dry-run)
has "--target-dir $root/dev_native_browser --features native-browser"
result=$("$fast" test --dry-run foo_filter)
has 'CURSIO_BUILD=dev RUST_MIN_STACK=67108864 cargo test --locked --release' \
    '--config profile.release.package.cursio.opt-level=0' \
    '--config profile.release.package.cursio.overflow-checks=true' \
    "--target-dir $root/dev_headless_tests --no-default-features -- foo_filter"
result=$("$fast" --dry-run test --gui bar_filter --all-args --exact 'two words')
has "--target-dir $root/dev_offscreen_tests --features offscreen -- bar_filter --exact 'two words'"

mkdir "$lock"
busy
rmdir "$lock"
"$fast" check --dry-run >/dev/null
mkdir "$lock"
printf '%s 0\n' "$$" > "$lock/info"
busy --break-stale-lock
rm "$lock/info"
"$fast" --break-stale-lock --dry-run check >/dev/null
[ ! -d "$lock" ] || fail 'stale lock survived'

mkdir "$CURSIO_PAR_TOOLS"
for scan in wordscan lintscan hygscan; do
    cat > "$CURSIO_PAR_TOOLS/$scan" <<'SCAN'
[ "$1" = "$PWD" ] || exit 4
printf '%s\n' "${0##*/}"
SCAN
done
result=$("$fast" scans --dry-run)
has 'git diff --check' wordscan lintscan hygscan
result=$("$fast" scans)
[ "$result" = 'wordscan
lintscan
hygscan' ] || fail 'missing scan'
printf 'exit 7\n' >> "$CURSIO_PAR_TOOLS/lintscan"
status=0
"$fast" scans >/dev/null || status=$?
[ "$status" = 7 ] || fail 'scan failure lost'
[ ! -d "$lock" ] || fail 'lock survived failure'

before=$(git worktree list --porcelain)
result=$("$fast" trial --commit HEAD --dry-run --speech "$tmp/my program" --out "$tmp/out")
has 'git worktree add --detach' "$(git rev-parse HEAD)" "CARGO_TARGET_DIR=$root/trial_warm" \
    "CURSIO_SPEECH_PROGRAM=$tmp/my program" './bundle.sh' "$tmp/out/TRIAL-" 'git worktree remove'
[ "$before" = "$(git worktree list --porcelain)" ] || fail 'worktrees changed'
[ ! -e "$tmp/out" ] && [ ! -e "$root/trial_warm" ] || fail 'dry run created trial files'
printf 'dev_fast tests passed\n'
