#!/bin/sh
set -eu

usage() {
    cat <<'HELP'
Usage: tools/dev_fast.sh [options] COMMAND
  check [--headless | --offscreen | --native-browser | --both]  (default both)
  test [--gui] [FILTER] [--all-args | --] [TEST ARG ...]
  scans
  trial [--commit REF] [--speech PROGRAM] [--out DIR]
Options before or after COMMAND: --dry-run, --wait-lock SECONDS (default 0),
  --break-stale-lock, --no-lock, -h, --help
CURSIO_DEV_TARGET_ROOT defaults to the repo's target directory.
CURSIO_PAR_TOOLS defaults to ../.par/tools. Trial copies Cursio.app into a
new directory under --out (default target/trials) and never opens it.
HELP
}

die() { printf 'dev_fast: %s\n' "$*" >&2; exit 2; }
absolute() { case "$1" in /*) printf '%s\n' "$1";; *) printf '%s/%s\n' "$PWD" "$1";; esac; }

repo=$(CDPATH= cd -P "$(dirname "$0")/.." && pwd)
root=$(absolute "${CURSIO_DEV_TARGET_ROOT:-$repo/target}")
scanners=$(absolute "${CURSIO_PAR_TOOLS:-$repo/../.par/tools}")
out=$root/trials
dry=false
locking=true
break_stale=false
wait_for=0
cmd= shape= filter= ref= speech=
while [ "$#" -gt 0 ]; do
    arg=$1
    shift
    case "$arg" in
        -h|--help) usage; exit 0 ;;
        --dry-run) dry=true ;;
        --no-lock) locking=false ;;
        --break-stale-lock) break_stale=true ;;
        --wait-lock)
            wait_for=${1:-}
            case "$wait_for" in ''|*[!0-9]*) die 'expected seconds after --wait-lock';; esac
            while [ "${wait_for#0}" != "$wait_for" ]; do wait_for=${wait_for#0}; done
            wait_for=${wait_for:-0}
            shift ;;
        *)
            case "$cmd:$arg" in
                :check|:test|:scans|:trial) cmd=$arg ;;
                check:--headless|check:--offscreen|check:--native-browser|check:--both|test:--gui)
                    [ -z "$shape" ] || die 'select one feature shape'
                    shape=$arg ;;
                test:--all-args|test:--) break ;;
                test:-*) die 'put test arguments after --' ;;
                test:*) [ -z "$filter" ] || die 'expected one filter'
                    filter=$arg ;;
                trial:--commit|trial:--speech|trial:--out)
                    [ -n "${1:-}" ] || die "missing value for $arg"
                    case "$arg" in
                        --commit) ref=$1 ;;
                        --speech) speech=$(absolute "$1") ;;
                        --out) out=$(absolute "$1") ;;
                    esac
                    shift ;;
                *) die "unexpected argument $arg (see --help)" ;;
            esac ;;
    esac
done
[ -n "$cmd" ] || { usage; exit 2; }
cd "$repo"

# Render the same argument vector we execute, including paths with spaces.
show() {
    sep=
    for item do
        printf '%s' "$sep"
        case "$item" in
            ''|*[!a-zA-Z0-9_./=,:+-]*) printf "'"; printf '%s' "$item" | sed "s/'/'\\\\''/g"; printf "'" ;;
            *) printf '%s' "$item" ;;
        esac
        sep=' '
    done
    printf '\n'
}
run() { if "$dry"; then show "$@"; else "$@"; fi; }

lock=$root/.dev_fast.lock
held=false
tree=
cleanup() {
    if [ -n "$tree" ]; then
        git worktree remove "$tree" || printf 'Check trial worktree %s\n' "$tree" >&2
    fi
    if "$held" && [ "$(cat "$lock/info" 2>/dev/null || :)" = "$owner" ]; then
        rm -f "$lock/info" && rmdir "$lock"
    fi
}
trap cleanup 0
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

if "$locking"; then
    mkdir -p "$root"
    owner="$$ $(date +%s)"
    while ! mkdir "$lock" 2>/dev/null; do
        [ -d "$lock" ] && [ ! -L "$lock" ] || die "cannot create $lock"
        if "$break_stale"; then
            break_stale=false
            pid=
            if [ -f "$lock/info" ] && [ ! -L "$lock/info" ]; then
                read -r pid stamp < "$lock/info" || :
            fi
            case "$pid" in
                ''|*[!0-9]*) live=false ;;
                *) if kill -0 "$pid" 2>/dev/null; then live=true; else live=false; fi ;;
            esac
            if ! "$live"; then
                # An empty lock may still be acquiring its owner record.
                if [ -n "$pid" ]; then
                    mkdir "$lock/reclaim" || die 'lock recovery already in progress'
                    current=
                    read -r current stamp < "$lock/info" || :
                    if [ "$current" = "$pid" ]; then rm -f "$lock/info"; fi
                    rmdir "$lock/reclaim"
                fi
                rmdir "$lock" || die 'cannot remove stale lock'
                continue
            fi
        fi
        if [ "$wait_for" -eq 0 ]; then
            printf 'Build lock busy at %s. Use --wait-lock SECONDS or --break-stale-lock for an abandoned lock.\n' "$lock" >&2
            exit 3
        fi
        sleep 1
        wait_for=$((wait_for - 1))
    done
    held=true
    (set -C; printf '%s\n' "$owner" > "$lock/info")
fi

check() {
    dir=$root/dev_$1
    shift
    run env CURSIO_BUILD=dev cargo check --locked --release --target-dir "$dir" "$@"
}
unit() {
    dir=$root/dev_$1_tests
    shift
    run env CURSIO_BUILD=dev RUST_MIN_STACK=67108864 cargo test --locked --release \
        --config profile.release.package.cursio.opt-level=0 \
        --config profile.release.package.cursio.overflow-checks=true --target-dir "$dir" "$@"
}
trial() {
    if [ -z "$ref" ]; then
        changes=$(git status --porcelain)
        [ -z "$changes" ] || die 'dirty working tree, specify --commit REF'
        ref=HEAD
    fi
    revision=$(git rev-parse --verify --end-of-options "$ref^{commit}")
    warm=$root/trial_warm
    [ ! -L "$warm" ] || die 'trial_warm must not be a symlink'
    work=$root/trial-worktree-$$
    dest=$out/TRIAL-$$
    run mkdir -p "$out"
    run mkdir "$dest"
    run git worktree add --detach "$work" "$revision"
    if "$dry"; then show cd "$work"; else tree=$work; fi
    set -- env "CARGO_TARGET_DIR=$warm"
    set -- "$@" "CURSIO_LINUX=${CURSIO_LINUX:-0}" "CURSIO_STRIP=${CURSIO_STRIP:-1}"
    if [ -n "$speech" ]; then set -- "$@" "CURSIO_SPEECH_PROGRAM=$speech"; fi
    (if ! "$dry"; then cd "$work"; fi; run "$@" ./bundle.sh)
    if "$dry"; then show cd "$repo"; fi
    run mv "$warm/Cursio.app" "$dest/Cursio.app"
    if "$dry"; then show git worktree remove "$work"; else printf 'TRIAL %s/Cursio.app\n' "$dest"; fi
}

case "$cmd" in
    check)
        case "${shape:---both}" in
            --headless) check headless --no-default-features ;;
            --offscreen) check offscreen --features offscreen ;;
            --native-browser) check native_browser --features native-browser ;;
            --both) check headless --no-default-features; check offscreen --features offscreen ;;
        esac ;;
    test)
        if [ -n "$filter" ]; then set -- "$filter" "$@"; fi
        if [ "$#" -gt 0 ]; then set -- -- "$@"; fi
        if [ "$shape" = --gui ]; then unit offscreen --features offscreen "$@"
        else unit headless --no-default-features "$@"; fi ;;
    scans)
        run git diff --check
        for scan in wordscan lintscan hygscan; do
            if [ -f "$scanners/$scan" ]; then run sh "$scanners/$scan" "$repo"; fi
        done ;;
    trial) trial ;;
esac
