#!/bin/bash
# The cases of release/proof_numbers.sh: its arithmetic, its refusals, the way it starts an app and reads the numbers, and the helper program
# that it carries in its own text.
#
#   bash release/proof_numbers_test.sh [SCRIPT]     prints one line for each case, and exits 1 when one went the wrong way
#
# What is real and what is a stand-in:
#   - the arithmetic and the refusals run the real script;
#   - the pipeline (the start command, the window, the memory, the panes, the report) runs the real script with a stand-in for the system's
#     side (`--probe`: a script that answers from files, so that each number the report must show is known beforehand), a stand-in `open`
#     (it passes the environment on, drops it, or starts nothing, as a case asks), and stand-ins for `sysctl` (the load) and `pgrep` (the
#     compilers). The bundles are shell scripts that do nothing: nothing real is measured and no real app is started;
#   - the helper program is compiled from the script's own text and run on small bundles that clang makes (a program that sleeps and has
#     a shell and two `sleep` under it). It looks at the system's real process list and window list, and ends only what it started.
# PROOF_TEST_WINDOW=1 adds one run with a real window (a small AppKit program built with swiftc); it needs a window session.
# Without cc the cases of the helper are skipped, and the test says so.
set -u

here=$(cd "$(dirname "$0")" && pwd)
script=${1:-$here/proof_numbers.sh}
script=$(cd "$(dirname "$script")" && pwd -P)/$(basename "$script")
tmp=$(mktemp -d /tmp/pn-test.XXXXXX)
tmp=$(cd "$tmp" && pwd -P)
bad=0
total=0
skipped=0
ENVX=()
trap 'cleanup' EXIT

cleanup() {
    local app
    for app in "$tmp"/real/*.app; do
        [ -d "$app" ] && [ -x "${tmp}/real/pn_probe" ] && "${tmp}/real/pn_probe" stop "$app" >/dev/null 2>&1
    done
    rm -rf "$tmp"
}

expect() {
    total=$((total + 1))
    if [ "$2" = "$3" ]; then
        printf 'ok   %s\n' "$1"
    else
        bad=$((bad + 1))
        printf 'FAIL %s\n     got:  %s\n     want: %s\n' "$1" "$2" "$3"
    fi
}
# has NAME TEXT WORD: the text says the word. lacks: it does not.
has() {
    case "$2" in
    *"$3"*) expect "$1" yes yes ;;
    *) expect "$1" "no: $(printf '%s' "$2" | head -c 600)" "a text with '$3' in it" ;;
    esac
}
lacks() {
    case "$2" in
    *"$3"*) expect "$1" "it says '$3'" "a text without it" ;;
    *) expect "$1" yes yes ;;
    esac
}

# ---------------------------------------------------------------- stand-ins

write_plist() { # FILE EXE ID
    cat >"$1" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$2</string>
<key>CFBundleIdentifier</key><string>$3</string>
<key>CFBundleName</key><string>$2</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
</dict></plist>
PLIST
}
# make_app DIR NAME ID EXE: a bundle whose program is a script of exactly 1,048,576 bytes; for `--build` it says `abc123def`.
make_app() {
    local app=$1/$2.app
    mkdir -p "$app/Contents/MacOS"
    write_plist "$app/Contents/Info.plist" "$4" "$3"
    {
        printf '#!/bin/sh\n[ "$1" = "--build" ] && echo abc123def\nexit 0\n'
        head -c 1048000 /dev/zero | tr '\0' '#'
    } >"$app/Contents/MacOS/$4"
    local pad=$((1048576 - $(wc -c <"$app/Contents/MacOS/$4")))
    head -c "$pad" /dev/zero | tr '\0' '#' >>"$app/Contents/MacOS/$4"
    chmod +x "$app/Contents/MacOS/$4"
}

mkdir -p "$tmp/bin" "$tmp/apps"
cat >"$tmp/fake_probe" <<'FAKE'
#!/bin/bash
# The system's side of proof_numbers.sh, answering from the files in $FAKE.
case "$(basename "$0")" in
pn_canary)
    printf '%s' "${PN_CANARY:-}" >"${PN_OUT:-$0.ran_without_env}"
    exit 0
    ;;
esac
mode=$1
shift
echo "$mode $*" >>"$FAKE/calls.log"
case "$mode" in
session) cat "$FAKE/session" 2>/dev/null || echo "console=yes locked=no" ;;
window)
    n=$(cat "$FAKE/window.n" 2>/dev/null || echo 0)
    n=$((n + 1))
    echo "$n" >"$FAKE/window.n"
    line=$(sed -n "${n}p" "$FAKE/window.out" 2>/dev/null)
    if [ -z "$line" ]; then echo timeout; exit 3; fi
    echo "$line"
    ;;
procs)
    n=$(cat "$FAKE/procs.n" 2>/dev/null || echo 0)
    n=$((n + 1))
    echo "$n" >"$FAKE/procs.n"
    f=$FAKE/procs.$n
    [ -f "$f" ] || f=$FAKE/procs.rest
    cat "$f" 2>/dev/null
    ;;
tree) cat "$FAKE/tree.out" 2>/dev/null ;;
stop)
    if [ -n "${FAKE_STOP_FAILS:-}" ]; then echo "stopped=1 killed=1 left=1"; exit 1; fi
    echo "stopped=1 killed=0 left=0"
    ;;
waitfile)
    cp "$FAKE/describe.txt" "$(dirname "$1")/describe.txt" 2>/dev/null
    echo "$(date +%s).000000" >"$1"
    ;;
esac
exit 0
FAKE
cat >"$tmp/bin/open" <<'OPEN'
#!/bin/bash
echo "open $*" >>"$FAKE/open.log"
vars=()
app=""
while [ $# -gt 0 ]; do
    case "$1" in
    -n) ;;
    --env) vars+=("$2"); shift ;;
    *) app=$1 ;;
    esac
    shift
done
[ -n "${FAKE_OPEN_NOTHING:-}" ] && exit 0
case "$app" in
*Canary.app)
    if [ -n "${FAKE_OPEN_DROPS_ENV:-}" ]; then "$app/Contents/MacOS/pn_canary"; else env "${vars[@]}" "$app/Contents/MacOS/pn_canary"; fi
    ;;
esac
exit 0
OPEN
cat >"$tmp/bin/sysctl" <<'SYSCTL'
#!/bin/bash
if [ "$*" = "-n vm.loadavg" ]; then echo "{ ${FAKE_LOAD:-0.10} ${FAKE_LOAD:-0.10} ${FAKE_LOAD:-0.10} }"; exit 0; fi
exec /usr/sbin/sysctl "$@"
SYSCTL
cat >"$tmp/bin/pgrep" <<'PGREP'
#!/bin/bash
if [ "$1" = "-x" ] && [ "$2" = "rustc" ] && [ -n "${FAKE_RUSTC:-}" ]; then seq 1 "$FAKE_RUSTC"; fi
exit 0
PGREP
chmod +x "$tmp/fake_probe" "$tmp/bin/open" "$tmp/bin/sysctl" "$tmp/bin/pgrep"

make_app "$tmp/apps" Stand dev.example.stand stand
make_app "$tmp/apps" FakeCursio dev.example.cursio cursio

k=0
newcase() {
    k=$((k + 1))
    FAKE=$tmp/f$k
    mkdir -p "$FAKE"
    export FAKE
    ENVX=()
}
# runit ARGS...: the script with the stand-ins in front on the PATH, and a "minute" of one second. Sets rc and said.
runit() {
    rc=0
    rm -f "$FAKE/procs.n" "$FAKE/window.n" "$FAKE/calls.log" "$FAKE/open.log"
    said=$(env PATH="$tmp/bin:$PATH" FAKE="$FAKE" PN_MINUTE=1 ${ENVX[@]+"${ENVX[@]}"} bash "$script" "$@" 2>&1) || rc=$?
}
# win N: N lines for the window of the stand-in probe, at 100, 200 ... ms.
win() {
    local i
    : >"$FAKE/window.out"
    for i in $(seq 1 "$1"); do echo "ms=$((i * 100)).0 proc_ms=2.0 pid=999 w=800 h=600" >>"$FAKE/window.out"; done
}
# mem FROM N: the lines of `procs` for N runs, the guard first (nothing runs), then 40, 50, ... MiB of footprint and twice that resident.
mem() {
    local i fp
    : >"$FAKE/procs.1"
    for i in $(seq 1 "$1"); do
        fp=$(((30 + 10 * i) * 1048576))
        echo "9$i 1 $((fp * 2)) $fp $2" >"$FAKE/procs.$((i + 1))"
    done
}
calls_of() { cat "$FAKE/calls.log" 2>/dev/null | awk -v p="^$1" '$0 ~ p { n++ } END { print n + 0 }'; }

# ---------------------------------------------------------------- 1. the arithmetic

# shellcheck disable=SC1090
. "$script"
expect "median of five numbers, in any order" "$(printf '300\n100\n500\n200\n400\n' | pn_median 0)" 300
expect "median of four numbers is the mean of the two in the middle" "$(printf '100\n200\n300\n400\n' | pn_median 0)" 250
expect "median of one number" "$(printf '42\n' | pn_median)" 42.0
expect "median of no numbers says so" "$(printf '' | pn_median)" "n/a"
expect "median keeps the decimals it is asked for" "$(printf '1.25\n2.5\n' | pn_median 3)" 1.875
expect "worst is the largest" "$(printf '3\n9\n4\n' | pn_max 0)" 9
expect "best is the smallest" "$(printf '3\n9\n4\n' | pn_min 0)" 3
expect "worst of equal numbers" "$(printf '7\n7\n7\n' | pn_max 1)" 7.0
expect "worst of no numbers says so" "$(printf '' | pn_max)" "n/a"
expect "100 MiB is 104,857,600 bytes" "$(pn_mib 104857600)" 100.0
expect "a MiB and a half" "$(pn_mib 1572864)" 1.5
expect "a list of bytes becomes a list of MiB" "$(printf '1048576\n2097152\n' | pn_to_mib | tr '\n' ' ')" "1.0000 2.0000 "
expect "the programs of an app are added up, and the main one is the biggest of its name" \
    "$(printf '100 1 104857600 52428800 cursio\n101 100 20971520 10485760 cursio-helper\n102 100 1048576 524288 Some Name\n' | pn_sum_procs cursio)" \
    "3 126877696 63438848 104857600 52428800"
expect "no programs add up to nothing" "$(printf '' | pn_sum_procs cursio)" "0 0 0 0 0"
expect "a key of a line is found" "$(pn_field 'ms=12.5 proc_ms=2.0 pid=77 w=800 h=600' pid)" 77
expect "a key that is not in the line gives nothing" "$(pn_field 'ms=12.5 pid=77' h)" ""
expect "a number gets its commas" "$(pn_commas 1234567)" "1,234,567"
expect "a number under a thousand has none" "$(pn_commas 999)" 999
expect "a list is joined" "$(printf '1\n2\n3\n' | pn_join)" "1, 2, 3"
pn_gt 2.5 2.0 && gt=yes || gt=no
pn_gt 2.0 2.0 && gte=yes || gte=no
expect "a load above the limit is above, a load at the limit is not" "$gt $gte" "yes no"

# The script of the panes: 4 x 3 is 4 columns made by splits to the right, then 2 splits down in each column.
ps_dir=$tmp/ps
mkdir -p "$ps_dir"
PANE_CMD="sleep 600"
pn_panes_script 4 3 "$ps_dir"
count() { grep -c "$1" "$ps_dir/panes.script"; }
expect "the 4 x 3 script splits to the right 3 times" "$(count '^key cmd-d$')" 3
expect "the 4 x 3 script splits down 2 times in each of 4 columns" "$(count '^key cmd-shift-d$')" 8
expect "the 4 x 3 script goes to the next column 3 times" "$(count '^key alt-cmd-left$')" 3
expect "the 4 x 3 script types the command into 12 panes" "$(count '^type sleep 600\\n$')" 12
expect "the script does not take the keyboard" "$(head -1 "$ps_dir/panes.script")" "active no"
has "the script writes what it sees and then a stamp" "$(tail -4 "$ps_dir/panes.script" | tr '\n' ' ')" "describe $ps_dir/describe.txt stamp $ps_dir/ready"
pn_panes_script 1 1 "$ps_dir"
expect "one pane is one command and no split" "$(count '^type sleep 600\\n$') $(count '^key cmd')" "1 0"
pn_panes_script 3 2 "$ps_dir"
expect "6 panes are 3 columns and 3 splits down" "$(count '^type sleep 600\\n$') $(count '^key cmd-d$') $(count '^key cmd-shift-d$')" "6 2 3"

# ---------------------------------------------------------------- 2. what it refuses

cd "$tmp/apps" || exit 1
: >file.app
mkdir -p plain NoPlist.app/Contents/MacOS EmptyPlist.app/Contents/MacOS NoExe.app/Contents NotExec.app/Contents/MacOS DirExe.app/Contents/MacOS/dirx
write_plist NoExe.app/Contents/Info.plist ghost dev.example.noexe
write_plist NotExec.app/Contents/Info.plist notexec dev.example.notexec
: >NotExec.app/Contents/MacOS/notexec
chmod 644 NotExec.app/Contents/MacOS/notexec
write_plist DirExe.app/Contents/Info.plist dirx dev.example.dirx
printf '<plist version="1.0"><dict></dict></plist>\n' >EmptyPlist.app/Contents/Info.plist
newcase
refuse() { # NAME WORD ARGS...
    local name=$1 word=$2
    shift 2
    runit "$@" --probe "$tmp/fake_probe"
    expect "$name: refused with 2" "$rc" 2
    has "$name: it says why" "$said" "$word"
}
refuse "no app at all" "no app given"
refuse "a path that is not there" "not an app: $tmp/nowhere/X.app" "$tmp/nowhere/X.app"
refuse "a plain file" "not an app: $tmp/apps/file.app" "$tmp/apps/file.app"
refuse "a folder that is not called .app" "the name does not end in .app" "$tmp/apps/plain"
refuse "a script file" "the name does not end in .app" "$script"
refuse "an app with no Info.plist" "there is no Contents/Info.plist" "$tmp/apps/NoPlist.app"
refuse "an Info.plist that names no program" "names no CFBundleExecutable" "$tmp/apps/EmptyPlist.app"
refuse "a program that is not there" "is not an executable file" "$tmp/apps/NoExe.app"
refuse "a program that cannot be run" "is not an executable file" "$tmp/apps/NotExec.app"
refuse "a program that is a folder" "is not an executable file" "$tmp/apps/DirExe.app"
refuse "two apps" "one app at a time" "$tmp/apps/Stand.app" "$tmp/apps/FakeCursio.app"
refuse "runs of none" "--runs wants a whole number of 1 or more" "$tmp/apps/Stand.app" --runs 0
refuse "runs of words" "--runs wants a whole number of 1 or more" "$tmp/apps/Stand.app" --runs many
refuse "a way to start that is not one" "--launch is open or direct" "$tmp/apps/Stand.app" --launch fast
runit "$tmp/apps/Stand.app" --runs
expect "an option that wants a value, without one: refused with 2" "$rc" 2
has "an option that wants a value, without one: it says why" "$said" "--runs needs a value"
refuse "an option that does not exist" "unknown option --frobnicate" "$tmp/apps/Stand.app" --frobnicate
refuse "a variable without a value" "--env wants NAME=VALUE" "$tmp/apps/Stand.app" --env NOEQUALS
refuse "panes for an app that is not Cursio" "this is not Cursio" "$tmp/apps/Stand.app" --panes yes
# A refusal starts nothing: the stand-in probe was not called.
expect "a refusal asked the system for nothing" "$([ -e "$FAKE/calls.log" ] && echo called || echo not)" not

# ---------------------------------------------------------------- 3. the pipeline, with the stand-in for the system

# 3a. five starts by `open`; the numbers it must print are known.
newcase
win 5
mem 5 stand
# The folders of other runs (a run that was killed leaves its own) are not this run's to answer for: only what appears during it counts.
folders_before=$(ls -d /tmp/pn.* 2>/dev/null | sort)
runit "$tmp/apps/Stand.app" --runs 5 --idle 0 --probe "$tmp/fake_probe" --out "$tmp/out.md" --raw "$tmp/raw.txt"
expect "five starts by open: it went through" "$rc" 0
has "the median of 100 .. 500 ms is 300, the worst 500, the best 100" "$said" "| 5 of 5 | 300 ms | 500 ms | 100 ms |"
has "every start is listed in order" "$said" "Every run, in order (ms): 100, 200, 300, 400, 500"
has "footprints of 40 .. 80 MiB: median 60, worst 80" "$said" "| Memory, physical footprint (what Activity Monitor shows) | 60.0 MiB | 80.0 MiB |"
has "resident sizes are twice that: median 120, worst 160" "$said" "counts shared pages in each process) | 120.0 MiB | 160.0 MiB |"
has "one process inside the app" "$said" "| Processes inside the app | 1 | 1 |"
has "the footprint of every run is listed" "$said" "Footprint of every run (MiB): 40.0, 50.0, 60.0, 70.0, 80.0"
has "the executable is 1 MiB, with its byte count" "$said" 'Main executable `stand` | 1.0 MiB (1,048,576 bytes)'
has "the title has the name and the version" "$said" "## Proof numbers: Stand.app 1.0"
has "the report says the machine was quiet" "$said" "| Quiet machine | yes at the start"
has "the report says how the helper was made" "$said" "The helper that finds the window and reads the memory: given:"
has "the report ends with the command" "$said" "release/proof_numbers.sh $tmp/apps/Stand.app --runs 5"
lacks "an app that is not Cursio gets no panes table" "$said" "shell panes"
lacks "an app that is not Cursio gets none of Cursio's variables" "$(cat "$FAKE/calls.log")" "CURSIO"
expect "the first window call is the first start" "$(grep -c '^window ' "$FAKE/calls.log")" 5
has "a start by open is open -n with the environment, then the app" "$(grep '^window ' "$FAKE/calls.log" | head -1)" " -- open -n --env HOME=/tmp/pn."
has "it asks for the window of this app" "$(grep '^window ' "$FAKE/calls.log" | head -1)" "window $tmp/apps/Stand.app 30000 100 -- open -n"
has "the empty HOME is the folder of the run" "$(grep '^window ' "$FAKE/calls.log" | sed -n 3p)" "--env HOME=/tmp/pn."
has "the system's own home is the folder of the run too (CFFIXED_USER_HOME)" "$(grep '^window ' "$FAKE/calls.log" | sed -n 3p)" "--env CFFIXED_USER_HOME=/tmp/pn."
has "the environment is tested first, by open with a variable" "$(head -1 "$FAKE/open.log")" "open -n --env PN_CANARY=delivered --env PN_OUT=/tmp/pn."
expect "every start is ended, and once more at the end" "$(( $(calls_of stop) >= 5 ))" 1
expect "the report was written to --out" "$(grep -c '^## Proof numbers: Stand.app' "$tmp/out.md")" 1
expect "the raw numbers are one line for each start, and the size" "$(grep -c '^start run=' "$tmp/raw.txt") $(grep -c '^size ' "$tmp/raw.txt")" "5 1"
has "a raw line has the bytes" "$(sed -n 2p "$tmp/raw.txt")" "footprint_bytes=$((40 * 1048576 + 10 * 1048576))"
expect "the temporary folders of this run are gone" "$(comm -13 <(printf '%s\n' "$folders_before") <(ls -d /tmp/pn.* 2>/dev/null | sort) | wc -l | tr -d ' ')" 0

# 3b. started directly: no open, a clean environment.
newcase
win 2
mem 2 stand
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --launch direct --probe "$tmp/fake_probe"
expect "two direct starts: it went through" "$rc" 0
has "a direct start is the program under env -i" "$(grep '^window ' "$FAKE/calls.log" | head -1)" " -- /usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin USER="
has "a direct start ends with the program of the app" "$(grep '^window ' "$FAKE/calls.log" | head -1)" "$tmp/apps/Stand.app/Contents/MacOS/stand"
has "a direct start has the empty HOME too" "$(grep '^window ' "$FAKE/calls.log" | head -1)" " HOME=/tmp/pn."
has "a direct start has CFFIXED_USER_HOME too" "$(grep '^window ' "$FAKE/calls.log" | head -1)" " CFFIXED_USER_HOME=/tmp/pn."
expect "HOME and CFFIXED_USER_HOME are one folder" \
    "$(grep '^window ' "$FAKE/calls.log" | head -1 | tr ' ' '\n' | grep -E '^(HOME|CFFIXED_USER_HOME)=' | sed 's/^[A-Z_]*=//' | sort -u | wc -l | tr -d ' ')" 1
expect "a direct start never calls open" "$([ -e "$FAKE/open.log" ] && echo called || echo not)" not
has "the report says it was a direct start" "$said" "--launch direct"
has "with two runs the median is the mean of the two" "$said" "| 2 of 2 | 150 ms | 200 ms | 100 ms |"

# 3c. a shell that drops the environment: refused before anything is started.
newcase
win 3
mem 3 stand
ENVX=(FAKE_OPEN_DROPS_ENV=1)
runit "$tmp/apps/Stand.app" --runs 3 --idle 0 --probe "$tmp/fake_probe"
expect "open drops the environment: refused with 3" "$rc" 3
has "open drops the environment: it says so and what to do" "$said" "did not pass the environment on (this shell is fenced)"
has "open drops the environment: it names the other way" "$said" "--launch direct"
expect "open drops the environment: no start was made" "$([ -e "$FAKE/window.n" ] && echo started || echo none)" none
newcase
ENVX=(FAKE_OPEN_NOTHING=1)
runit "$tmp/apps/Stand.app" --runs 3 --idle 0 --probe "$tmp/fake_probe"
expect "open starts nothing: refused with 3" "$rc" 3
has "open starts nothing: it says so" "$said" "open could not start the test app"

# 3d. the app is already running: refused, nothing is ended.
newcase
echo "4242 1 1048576 1048576 stand" >"$FAKE/procs.1"
win 3
runit "$tmp/apps/Stand.app" --runs 3 --idle 0 --probe "$tmp/fake_probe"
expect "the app is running: refused with 2" "$rc" 2
has "the app is running: it says how many" "$said" "is running (1 processes inside it)"
expect "the app is running: no start was made" "$([ -e "$FAKE/window.n" ] && echo started || echo none)" none
expect "the app is running: nothing was ended" "$(calls_of stop)" 0

# 3e. the machine is not quiet.
newcase
win 2
mem 2 stand
ENVX=(FAKE_LOAD=9.99)
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --wait-quiet 0 --probe "$tmp/fake_probe"
expect "a loaded machine: refused with 3" "$rc" 3
has "a loaded machine: it says the load and the limit" "$said" "load 9.99"
has "a loaded machine: it says how to go on" "$said" "--force"
expect "a loaded machine: no start was made" "$([ -e "$FAKE/window.n" ] && echo started || echo none)" none
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --wait-quiet 0 --force --probe "$tmp/fake_probe"
expect "a loaded machine, --force: it went through" "$rc" 0
has "a loaded machine, --force: the report says it was not quiet" "$said" "**The machine was not quiet**"
has "a loaded machine, --force: the table says no" "$said" "| Quiet machine | no at the start"
newcase
ENVX=(FAKE_RUSTC=2)
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --wait-quiet 0 --probe "$tmp/fake_probe"
expect "a compiler is running: refused with 3" "$rc" 3
has "a compiler is running: it says how many" "$said" "compilers 2"
newcase
win 2
mem 2 stand
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --wait-quiet 0 --max-load 0.05 --probe "$tmp/fake_probe"
expect "a limit of 0.05 on a load of 0.10: refused with 3" "$rc" 3

# 3f. no window session at all.
newcase
echo "console=no locked=no" >"$FAKE/session"
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --probe "$tmp/fake_probe"
expect "no window session: refused with 3" "$rc" 3
has "no window session: it says so" "$said" "no window session for this user"
newcase
echo "console=yes locked=yes" >"$FAKE/session"
win 2
mem 2 stand
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --launch direct --probe "$tmp/fake_probe"
expect "a locked screen is a caveat and not a refusal" "$rc" 0
has "a locked screen is said in the report" "$said" "The console session was locked"

# 3g. some starts have no window; all have none.
newcase
win 3
mem 3 stand
runit "$tmp/apps/Stand.app" --runs 5 --idle 0 --launch direct --probe "$tmp/fake_probe"
expect "two of five starts have no window: it went through" "$rc" 0
has "two of five: the table says 3 of 5" "$said" "| 3 of 5 | 200 ms | 300 ms | 100 ms |"
has "two of five: the report says so" "$said" "2 of 5 cold starts produced no window"
newcase
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --launch direct --probe "$tmp/fake_probe"
expect "no start has a window: exit 4" "$rc" 4
has "no start has a window: it says so" "$said" "no run produced a window"

# 3h. processes that do not end are told.
newcase
win 2
mem 2 stand
ENVX=(FAKE_STOP_FAILS=1)
runit "$tmp/apps/Stand.app" --runs 2 --idle 0 --launch direct --probe "$tmp/fake_probe"
expect "processes that do not end: it still reports" "$rc" 0
has "processes that do not end: the report says so" "$said" "**Some processes of the app did not end**"

# 3i. Cursio: every start is in a home of its own, then the panes (1, 6, 12) and the drift of 12 (a "minute" is a second here).
newcase
win 5
: >"$FAKE/procs.1"
echo "9a 1 $((80 * 1048576)) $((40 * 1048576)) cursio" >"$FAKE/procs.2"
echo "9b 1 $((90 * 1048576)) $((45 * 1048576)) cursio" >"$FAKE/procs.3"
echo "9c 1 $((60 * 1048576)) $((30 * 1048576)) cursio" >"$FAKE/procs.4"
echo "9d 1 $((80 * 1048576)) $((40 * 1048576)) cursio" >"$FAKE/procs.5"
echo "9e 1 $((100 * 1048576)) $((50 * 1048576)) cursio" >"$FAKE/procs.6"
echo "9f 1 $((110 * 1048576)) $((55 * 1048576)) cursio" >"$FAKE/procs.7"
for i in $(seq 1 12); do printf '  %spane %s: zsh\n' "$([ "$i" = 1 ] && echo '* ' || echo '  ')" "$i"; done >"$FAKE/describe.txt"
printf 'sleep 12\nzsh 12\ntotal 25 %s %s\n' $((60 * 1048576)) $((25 * 1048576)) >"$FAKE/tree.out"
runit "$tmp/apps/FakeCursio.app" --runs 2 --idle 0 --launch direct --pane-wait 0 --drift-min 5 --probe "$tmp/fake_probe"
expect "Cursio with panes: it went through" "$rc" 0
has "Cursio: the title has the build id that the program gave" "$said" "## Proof numbers: FakeCursio.app 1.0 (build abc123def)"
has "Cursio: two starts, 40 and 45 MiB, median 42.5" "$said" "| Memory, physical footprint (what Activity Monitor shows) | 42.5 MiB | 45.0 MiB |"
has "Cursio: the panes table has its heading" "$said" "### Cursio with shell panes, each running \`sleep 600\`, 0s after they are up"
has "Cursio: 12 panes, 12 seen, 12 shells, 12 programs, 50 MiB, 100 MiB, the shells' 25 MiB" "$said" "| 12 | 12 | 12 | 12 | 50.0 MiB | 100.0 MiB | 25.0 MiB |"
has "Cursio: the 1 pane row is there" "$said" "| 1 | 12 | 12 | 12 | 30.0 MiB | 60.0 MiB | 25.0 MiB |"
has "Cursio: the drift table is there" "$said" "### Drift with 12 panes"
has "Cursio: the drift is 5 MiB, 10 percent, the arithmetic of the two readings" "$said" "from 0s to 5min: +5.0 MiB (+10.0%)"
expect "Cursio: every start is in a home of its own (CURSIO_HOME and CURSIO_CONFIG)" \
    "$(grep -c '^window .*CURSIO_HOME=/tmp/pn\..*CURSIO_CONFIG=/tmp/pn\.' "$FAKE/calls.log") of $(grep -c '^window ' "$FAKE/calls.log")" "5 of 5"
expect "Cursio: the 3 panes starts carry the script and the window size" "$(grep '^window ' "$FAKE/calls.log" | grep -c 'CURSIO_SCRIPT=/tmp/pn\..*panes.script CURSIO_SIZE=1600,900')" 3
expect "Cursio: the cold starts carry no script" "$(grep '^window ' "$FAKE/calls.log" | head -2 | grep -c CURSIO_SCRIPT)" 0
expect "Cursio: the program is asked for its readings 3 + 1 times" "$(calls_of tree)" 4
has "Cursio: the report says the panes are a scripted run" "$said" "scripted run"
newcase
win 3
mem 3 cursio
runit "$tmp/apps/FakeCursio.app" --runs 1 --idle 0 --launch direct --panes no --probe "$tmp/fake_probe"
expect "--panes no for Cursio: no panes run" "$(grep -c '^window ' "$FAKE/calls.log")" 1
lacks "--panes no for Cursio: no panes table" "$said" "shell panes"

# ---------------------------------------------------------------- 4. the helper program, compiled from the script's own text

if ! command -v cc >/dev/null 2>&1; then
    echo "SKIPPED: cc is needed to compile the helper"
    skipped=1
else
    real=$tmp/real
    mkdir -p "$real"
    bash "$script" --print-probe-source >"$real/pn_probe.c"
    cc -O1 -Wall -Wextra -Werror -o "$real/pn_probe" "$real/pn_probe.c" -framework CoreFoundation -framework CoreGraphics 2>"$real/cc.log"
    expect "the helper compiles with no warning" "$(cat "$real/cc.log")" ""
    probe=$real/pn_probe
    # Two bundles of a program that clang makes: one sleeps with a shell and two sleeps under it, one is a copy of the helper (a canary).
    printf 'int system(const char *); int main(void) { return system("sleep 30 & sleep 30 & wait"); }\n' >"$real/sleeper.c"
    mkdir -p "$real/Sleeper.app/Contents/MacOS"
    write_plist "$real/Sleeper.app/Contents/Info.plist" sleeper dev.example.sleeper
    cc -o "$real/Sleeper.app/Contents/MacOS/sleeper" "$real/sleeper.c"
    app=$real/Sleeper.app

    expect "no program runs from a bundle that was not started" "$("$probe" procs "$app" | wc -l | tr -d ' ')" 0
    out=$("$probe" procs "$real/Nothing.app")
    rcp=$?
    expect "a bundle that is not there is bad-app, exit 2" "$out $rcp" "bad-app 2"
    "$app/Contents/MacOS/sleeper" >/dev/null 2>&1 &
    sp=$!
    sleep 1
    procs=$("$probe" procs "$app")
    expect "one program runs from the bundle" "$(printf '%s\n' "$procs" | wc -l | tr -d ' ')" 1
    set -- $procs
    expect "its pid is the one that was started" "$1" "$sp"
    expect "its resident size and footprint are numbers above zero" "$([ "$3" -gt 0 ] && [ "$4" -gt 0 ] && echo yes || echo no)" yes
    expect "its name is the program's" "$5" sleeper
    tracked=$sp
    for kid in $(pgrep -P "$sp"); do
        tracked="$tracked $kid"
        for grand in $(pgrep -P "$kid"); do tracked="$tracked $grand"; done
    done
    tree=$("$probe" tree "$sp")
    has "the tree under it has two sleeps" "$tree" "sleep 2"
    has "the tree ends with the total of three programs" "$tree" "total 3 "
    expect "a pid that is not there has an empty tree and a zero total" "$("$probe" tree 99999999)" "total 0 0 0"
    out=$("$probe" stop "$app")
    rcs=$?
    expect "stop ends it: stopped=1, nothing left, exit 0" "$out $rcs" "stopped=1 killed=0 left=0 0"
    wait "$sp" 2>/dev/null
    alive=0
    for p in $tracked; do kill -0 "$p" 2>/dev/null && alive=$((alive + 1)); done
    expect "stop ends what the program started too (the shell and both sleeps)" "$alive of $(echo $tracked | wc -w | tr -d ' ')" "0 of 4"
    expect "nothing is left inside the bundle" "$("$probe" procs "$app" | wc -l | tr -d ' ')" 0

    out=$("$probe" window "$app" 1500 100 -- "$app/Contents/MacOS/sleeper")
    rcw=$?
    expect "a program with no window: the time is out, exit 3" "$out $rcw" "timeout 3"
    "$probe" stop "$app" >/dev/null
    out=$("$probe" window "$app" 1500 100 -- /nonexistent/program)
    rcw=$?
    has "a program that cannot be started is said, exit 4" "$out $rcw" "launch-failed errno=2 4"
    out=$("$probe" window "$real/Nothing.app" 1500 100 -- /bin/true)
    rcw=$?
    expect "a window of a bundle that is not there is bad-app, exit 2" "$out $rcw" "bad-app 2"
    has "the session says console and locked" "$("$probe" session)" "console="

    : >"$real/empty"
    echo x >"$real/full"
    "$probe" waitfile "$real/full" 500
    rw1=$?
    "$probe" waitfile "$real/empty" 300
    rw2=$?
    "$probe" waitfile "$real/never" 300 "$$"
    rw3=$?
    "$probe" waitfile "$real/never" 3000 99999999
    rw4=$?
    expect "waitfile: a file with something in it is 0, an empty one is the time out 3, a pid that is gone is 4" "$rw1 $rw2 $rw3 $rw4" "0 3 3 4"

    # The canary: a copy of the helper named pn_canary writes what it is given; with no environment it only says that it ran.
    mkdir -p "$real/Canary.app/Contents/MacOS"
    cp "$probe" "$real/Canary.app/Contents/MacOS/pn_canary"
    PN_CANARY=delivered PN_OUT="$real/canary.out" "$real/Canary.app/Contents/MacOS/pn_canary"
    expect "the canary writes what the environment gave it" "$(cat "$real/canary.out")" delivered
    "$real/Canary.app/Contents/MacOS/pn_canary"
    expect "the canary with no environment leaves a note beside itself" "$([ -e "$real/Canary.app/Contents/MacOS/pn_canary.ran_without_env" ] && echo note || echo none)" note

    # The real helper behind the real script, on the bundle that sleeps: it starts, it has no window, the run is not counted, and nothing is left.
    if "$probe" session | grep -q 'console=yes'; then
        runit "$app" --runs 1 --idle 0 --launch direct --timeout 2 --wait-quiet 0 --force
        expect "the real helper and the real script on a program with no window: exit 4" "$rc" 4
        has "the run is told to have no window" "$said" "no window (timeout)"
        expect "nothing is left running from that bundle" "$("$probe" procs "$app" | wc -l | tr -d ' ')" 0
    else
        echo "SKIPPED: no window session here, so the real script cannot be run on the helper"
    fi

    if [ "${PROOF_TEST_WINDOW:-}" = 1 ] && command -v swiftc >/dev/null 2>&1; then
        mkdir -p "$real/Win.app/Contents/MacOS"
        write_plist "$real/Win.app/Contents/Info.plist" win dev.example.win
        cat >"$real/win.swift" <<'SWIFT'
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let w = NSWindow(contentRect: NSRect(x: 120, y: 120, width: 320, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { w.makeKeyAndOrderFront(nil) }
app.run()
SWIFT
        swiftc -module-cache-path "$real/mc" -o "$real/Win.app/Contents/MacOS/win" "$real/win.swift" 2>/dev/null
        runit "$real/Win.app" --runs 2 --idle 1 --launch direct --wait-quiet 0 --force
        expect "a real window: two starts went through" "$rc" 0
        has "a real window: the table has 2 of 2" "$said" "| 2 of 2 |"
        expect "a real window: nothing is left running" "$("$probe" procs "$real/Win.app" | wc -l | tr -d ' ')" 0
    fi
fi

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
