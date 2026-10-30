#!/bin/bash
# test_runner_mini.sh: proves release/runner/runner_mini.sh over a scratch HOME. The runner's own config.sh, launchctl, curl, pgrep, ps and
# uname are stand-ins that write down every argument they get; the runner's "download" is a small archive made here. So it shows, for
# the tool as it is written:
#   - the token (a canary string) is never in the arguments of any command that was started, never in a file, never on screen, and in a
#     trace made with `bash -x` it stands only in the one place where it is handed to config.sh's environment;
#   - a download whose sum is not the pinned one is refused, and nothing is unpacked, registered or loaded;
#   - `install` twice is `install` once;  `remove` leaves nothing but the toolchain;  every word has a --dry-run that changes nothing.
# Nothing here touches the real launchd, the real ~/actions-runner or the network.
#
#   bash release/runner/test_runner_mini.sh
#
# bash 3.2 is enough. It ends with one line, `test_runner_mini: N checks, F failed`, and exits 1 when F is not 0.

here=$(cd "$(dirname "$0")" && pwd)
tool="$here/runner_mini.sh"
guard="$here/wait_quiet.sh"
T=$(mktemp -d "${TMPDIR:-/tmp}/runner_mini_test.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT

checks=0
failed=0
ok() { checks=$((checks + 1)); echo "ok   $1"; }
bad() { checks=$((checks + 1)); failed=$((failed + 1)); echo "FAIL $1"; }
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: got '$2', wanted '$3'"; fi; }
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1: '$3' is not in: $2" ;; esac; }
hasnt() { case "$2" in *"$3"*) bad "$1: '$3' is in: $2" ;; *) ok "$1" ;; esac; }
count_in() { printf '%s\n' "$1" | grep -c -- "$2"; }

H="$T/home"
URL="https://github.com/acme/widgets"
URL2="https://github.com/acme/gadgets"
CANARY="TOKENCANARY-7f3a9c1e5b2d4086a1b2c3d4"      # a registration token that is not one
CANARY2="REMOVECANARY-91c0d2e84a6b4f7388aa55cc"    # a remove token that is not one
mkdir -p "$H" "$T/bin" "$T/state" "$T/tmp" "$T/sut" "$T/fixture/bin" "$T/fixture/externals"
LOG="$T/log"          # what the stand-ins were given since the last reset_log
ALL="$T/log.all"      # the same, for the whole run
: >"$LOG"
: >"$ALL"

# ---- the stand-ins ------------------------------------------------------------------------------------------------------------------

cat >"$T/fixture/config.sh" <<'STUB'
#!/bin/bash
# the runner's config.sh, as a stand-in: it writes down what it was given and what it can see of the token
{
  echo "config.sh $*"
  if [ -n "${ACTIONS_RUNNER_INPUT_TOKEN:-}" ]; then echo "config.sh: the token is in its environment: yes"; else echo "config.sh: the token is in its environment: no"; fi
  echo "config.sh: its PATH starts with: ${PATH%%:*}"
  echo "config.sh: https_proxy: ${https_proxy:-none}"
} | tee -a "$STUB_ALL" >>"$STUB_LOG"
[ -f "$STUB_STATE/config_fail" ] && { echo "stub config.sh: refuses" >&2; exit 1; }
case "${1:-}" in
  remove)
    rm -f .runner .credentials .credentials_rsaparams
    echo "stub config.sh: removed"
    ;;
  *)
    if [ -f .runner ]; then echo "Cannot configure the runner because it is already configured." >&2; exit 1; fi
    url="" name=""
    while [ $# -gt 0 ]; do
      case "$1" in --url) url=$2; shift ;; --name) name=$2; shift ;; esac
      shift
    done
    printf '{\n  "agentId": 7,\n  "agentName": "%s",\n  "gitHubUrl": "%s"\n}\n' "$name" "$url" >.runner
    echo "stub credentials" >.credentials
    echo "stub config.sh: registered"
    ;;
esac
STUB
printf '#!/bin/bash\necho "stub run.sh"\n' >"$T/fixture/run.sh"
printf '#!/bin/bash\n' >"$T/fixture/env.sh"
cat >"$T/fixture/bin/Runner.Listener" <<'STUB'
#!/bin/bash
[ "${1:-}" = "--version" ] && echo "2.338.2"
exit 0
STUB
echo "stub" >"$T/fixture/externals/README"
chmod +x "$T/fixture/config.sh" "$T/fixture/run.sh" "$T/fixture/env.sh" "$T/fixture/bin/Runner.Listener"
tar -czf "$T/fixture.tar.gz" -C "$T/fixture" .
# an archive that is a valid download but holds no runner
mkdir -p "$T/hollow"
echo "no runner in here" >"$T/hollow/README"
tar -czf "$T/hollow.tar.gz" -C "$T/hollow" .

cat >"$T/bin/launchctl" <<'STUB'
#!/bin/bash
echo "launchctl $*" | tee -a "$STUB_ALL" >>"$STUB_LOG"
s="$STUB_STATE/launchd"
case "${1:-}" in
  print)
    [ -f "$s.loaded" ] || { echo "Could not find service" >&2; exit 113; }
    echo "gui/501/dev.cursio.actions-runner = {"
    printf '\tstate = running\n\tpid = 4242\n\tenvironment = {\n\t\thttps_proxy => http://user:PROXYPASSWORD-CANARY@127.0.0.1:10809\n\t}\n}\n'
    ;;
  bootstrap)
    [ -f "$s.loaded" ] && { echo "Bootstrap failed: 5: Input/output error" >&2; exit 5; }
    [ -f "$s.disabled" ] && { echo "Bootstrap failed: 5: Input/output error (disabled)" >&2; exit 5; }
    [ -f "${3:-}" ] || { echo "Bootstrap failed: no such file" >&2; exit 5; }
    : >"$s.loaded"
    ;;
  bootout)
    [ -f "$s.loaded" ] || { echo "Boot-out failed: 3: No such process" >&2; exit 3; }
    rm -f "$s.loaded"
    ;;
  enable) rm -f "$s.disabled" ;;
  disable) : >"$s.disabled" ;;
esac
exit 0
STUB
cat >"$T/bin/curl" <<'STUB'
#!/bin/bash
echo "curl $*" | tee -a "$STUB_ALL" >>"$STUB_LOG"
[ -f "$STUB_STATE/curl_fail" ] && exit 22
out=""
while [ $# -gt 0 ]; do
  case "$1" in -o | --output) out=$2; shift ;; esac
  shift
done
[ -n "$out" ] || exit 2
cp "${STUB_FIXTURE_FILE:-$STUB_FIXTURE}" "$out"
STUB
cat >"$T/bin/pgrep" <<'STUB'
#!/bin/bash
echo "pgrep $*" | tee -a "$STUB_ALL" >>"$STUB_LOG"
for last in "$@"; do :; done
n=$(cat "$STUB_STATE/pgrep.$last" 2>/dev/null || echo 0)
i=0
while [ "$i" -lt "$n" ]; do echo $((4000 + i)); i=$((i + 1)); done
[ "$n" -gt 0 ]
STUB
cat >"$T/bin/ps" <<'STUB'
#!/bin/bash
echo "ps $*" | tee -a "$STUB_ALL" >>"$STUB_LOG"
exit 1
STUB
cat >"$T/bin/uname" <<'STUB'
#!/bin/sh
case "${1:-}" in
  -s) echo Darwin ;;
  -m) cat "$STUB_STATE/arch" 2>/dev/null || echo arm64 ;;
  *) exec /usr/bin/uname "$@" ;;
esac
STUB
chmod +x "$T/bin/launchctl" "$T/bin/curl" "$T/bin/pgrep" "$T/bin/ps" "$T/bin/uname"

# the toolchain, which remove must leave alone
for f in .cargo/bin/cargo .cargo/bin/rustup .rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc .local/bin/mbx; do
  mkdir -p "$H/$(dirname "$f")"
  echo "toolchain" >"$H/$f"
  chmod +x "$H/$f"
done

# the tool under test, with the sum of OUR archive pinned in a copy (the original keeps GitHub's real sum, for the wrong-sum case)
FIXTURE_SUM=$(shasum -a 256 "$T/fixture.tar.gz" | cut -d' ' -f1)
HOLLOW_SUM=$(shasum -a 256 "$T/hollow.tar.gz" | cut -d' ' -f1)
SUT="$T/sut/runner_mini.sh"
HOLLOW_SUT="$T/sut/runner_hollow.sh"
sed "s/^RUNNER_SHA256=.*/RUNNER_SHA256=\"$FIXTURE_SUM\"/" "$tool" >"$SUT"
sed "s/^RUNNER_SHA256=.*/RUNNER_SHA256=\"$HOLLOW_SUM\"/" "$tool" >"$HOLLOW_SUT"
cp "$guard" "$T/sut/wait_quiet.sh"

BASH_FLAGS=""
# run SCRIPT STDIN WORD...: the tool on the scratch HOME, the stand-ins first on its PATH. RC, OUT and ERR say what came out.
run() {
  local script=$1 input=$2
  shift 2
  printf '%s\n' "$input" | env -i HOME="$H" PATH="$T/bin:/usr/bin:/bin:/usr/sbin:/sbin" TMPDIR="$T/tmp" \
    STUB_LOG="$LOG" STUB_ALL="$ALL" STUB_STATE="$T/state" STUB_FIXTURE="$T/fixture.tar.gz" ${STUB_FIXTURE_FILE:+STUB_FIXTURE_FILE="$STUB_FIXTURE_FILE"} \
    PAR_QUIET_FILE="$T/no-marker.json" WAIT_QUIET_LOCK="$T/no-lock" bash $BASH_FLAGS "$script" "$@" >"$T/out" 2>"$T/err"
  RC=$?
  OUT=$(cat "$T/out")
  ERR=$(cat "$T/err")
}
tool_run() { local input=$1; shift; run "$SUT" "$input" "$@"; }

snap() { (cd "$H" && find . -type f -exec shasum -a 256 {} + | sort; find . | sort); }
files() { (cd "$H" && find . -type f | sort); }
reset_log() { : >"$LOG"; }
logged() { grep -c -- "$1" "$LOG"; }
uid=$(id -u)
PLIST="$H/Library/LaunchAgents/dev.cursio.actions-runner.plist"
LABEL_PATH="gui/$uid/dev.cursio.actions-runner"
set_count() { printf '%s' "$2" >"$T/state/pgrep.$1"; }
# where the token (a canary) is not allowed to be: every file the tool could have written, the stand-ins' log, and what it said
canary_nowhere() {
  local what=$1 text=$2 traced=${3:-} found more="$T/err"
  [ -z "$traced" ] || more="$T/out"
  found=$(grep -rlF "$text" "$H" "$T/tmp" "$T/state" "$LOG" "$T/out" "$more" 2>/dev/null | head -n 3)
  [ -z "$found" ] && ok "$what: the token is in no file, no log of arguments and nothing on screen" || bad "$what: the token is in: $found"
}

TOOLCHAIN=$(files)
TOOLCHAIN_SUMS=$(cd "$H" && find . -type f -exec shasum -a 256 {} + | sort)
SNAP0=$(snap)

echo "== the pin, the words, the refusals"
pinned_head=$(head -n 12 "$tool")
has "the runner's version is pinned near the top" "$pinned_head" 'RUNNER_VERSION="2.338.2"'
has "its sum is pinned near the top" "$pinned_head" 'RUNNER_SHA256="25a065af409ffa317ab4d5a3b614dd15fc9c40f2172bc1b35a1b1258e919a388"'
has "and it is the Apple-silicon build" "$pinned_head" 'osx-arm64'
is "the copy under test has exactly one pinned-sum line, changed" "$(grep -c "^RUNNER_SHA256=\"$FIXTURE_SUM\"" "$SUT")" 1
run "$tool" "" help
is "help ends well" "$RC" 0
has "help names every word" "$OUT" "install --url"
has "help says how to send CI here" "$OUT" '["self-hosted","cursio-mini"]'
run "$tool" "" frobnicate
is "an unknown word is a usage error" "$RC" 2
run "$tool" "" install
is "install without --url is a usage error" "$RC" 2
has "and says why" "$ERR" "install needs --url"
for bad_url in "http://github.com/acme/widgets" "https://evil.example/acme/widgets" "https://github.com/a/b/c" "https://github.com/acme/widgets/" "https://github.com/" "https://github.com/ac me/x"; do
  run "$tool" "" install --url "$bad_url" --dry-run
  is "the address '$bad_url' is refused" "$RC" 2
done
run "$tool" "" install --url "$URL" --name 'bad name!' --dry-run
is "a name with a space and a bang is refused" "$RC" 2
run "$tool" "" install --url "$URL" --proxy http://user:hunter2@127.0.0.1:10809 --dry-run
is "a proxy address with a password is refused" "$RC" 2
hasnt "and the password is not said back" "$ERR$OUT" "hunter2"
run "$tool" "" install --url "$URL" --proxy 127.0.0.1:10809 --dry-run
is "a proxy address with no scheme is refused" "$RC" 2
run "$tool" "$CANARY" install --url "$URL" "$CANARY"
is "a token typed as an argument is refused" "$RC" 2
hasnt "and not said back" "$ERR$OUT" "$CANARY"
run "$tool" "" install --url "$URL" --token="$CANARY"
is "a --token option is refused" "$RC" 2
hasnt "and its value is not said back" "$ERR$OUT" "$CANARY"
has "only the option's name is" "$ERR" "--token"
is "none of those started a command" "$(wc -c <"$LOG" | tr -d ' ')" 0
is "none of those touched the home" "$(snap)" "$SNAP0"

echo "== --dry-run changes nothing"
for word in "install --url $URL" "install --url $URL --replace --proxy http://127.0.0.1:10809" "stop" "start" "remove" "remove --local-only" "stop --now"; do
  run "$tool" "$CANARY" $word --dry-run
  is "'$word --dry-run' ends well" "$RC" 0
  has "'$word --dry-run' says it is a dry run" "$OUT" "dry run: nothing is changed"
done
run "$tool" "" install --url "$URL" --dry-run
has "install's dry run says each step" "$OUT" "1. download actions-runner-osx-arm64-2.338.2.tar.gz"
has "and the registration" "$OUT" "2. register the runner 'cursio-mini' with the label cursio-mini for $URL"
has "and the agent's file" "$OUT" "3. write the LaunchAgent"
has "and the load" "$OUT" "4. load it with launchctl"
is "the dry runs started no command at all" "$(wc -c <"$LOG" | tr -d ' ')" 0
is "the dry runs left the home as it was" "$(snap)" "$SNAP0"

echo "== a download with the wrong sum is refused"
run "$tool" "$CANARY" install --url "$URL"
is "the pinned sum is GitHub's; our archive differs: refused" "$RC" 1
has "it says which sums" "$ERR" "the pinned sum is 25a065af409ffa317ab4d5a3b614dd15fc9c40f2172bc1b35a1b1258e919a388"
has "and that nothing was changed" "$ERR" "nothing was unpacked or changed"
is "it did download once" "$(logged '^curl ')" 1
is "it never ran config.sh" "$(logged '^config.sh')" 0
is "it never asked launchd for anything" "$(logged '^launchctl')" 0
is "the home is as it was" "$(snap)" "$SNAP0"
is "the temporary folder is gone" "$(ls -A "$T/tmp" | wc -l | tr -d ' ')" 0
canary_nowhere "the refused download" "$CANARY"
reset_log

echo "== other ways the install is stopped before it changes anything"
touch "$T/state/curl_fail"
tool_run "$CANARY" install --url "$URL"
is "a download that fails" "$RC" 1
has "says so" "$ERR" "the download failed"
is "and leaves the home as it was" "$(snap)" "$SNAP0"
rm -f "$T/state/curl_fail"
STUB_FIXTURE_FILE="$T/hollow.tar.gz" run "$HOLLOW_SUT" "$CANARY" install --url "$URL"
is "an archive with the right sum but no runner in it" "$RC" 1
has "says so" "$ERR" "did not hold a runner"
is "and leaves nothing unpacked" "$(snap)" "$SNAP0"
printf 'x86_64' >"$T/state/arch"
tool_run "$CANARY" install --url "$URL"
is "an Intel Mac is refused" "$RC" 1
has "in plain words" "$ERR" "Apple silicon"
rm -f "$T/state/arch"
tool_run "" install --url "$URL"
is "no token on standard input" "$RC" 1
has "says so" "$ERR" "no token came in"
tool_run "short" install --url "$URL"
is "a token that is too short" "$RC" 1
tool_run "two words" install --url "$URL"
is "a line of two words" "$RC" 1
hasnt "without saying them back" "$ERR" "two words"
set_count Runner.Listener 1
tool_run "$CANARY" install --url "$URL"
is "a runner started by hand (a listener that launchd does not own)" "$RC" 1
has "says so" "$ERR" "launchd does not own"
set_count Runner.Listener 0
is "none of those downloaded a runner that passed, or changed the home" "$(snap)" "$SNAP0"
is "none of those ran config.sh" "$(logged '^config.sh')" 0
reset_log

echo "== install, under a trace"
BASH_FLAGS="-x"
tool_run "$CANARY" install --url "$URL"
BASH_FLAGS=""
is "install ends well" "$RC" 0
has "it says the runner is registered for the address" "$OUT" "registering the runner 'cursio-mini' with the label cursio-mini for $URL"
has "it says the sum was the pinned one" "$OUT" "the sum of the download is the pinned one"
has "it prints the label for CI_RUNS_ON" "$OUT" '["self-hosted","cursio-mini"]'
has "and how to go back" "$OUT" "gh variable delete CI_RUNS_ON"
is "the runner is unpacked" "$([ -x "$H/actions-runner/bin/Runner.Listener" ] && [ -f "$H/actions-runner/config.sh" ] && echo yes)" yes
is "the registration is the address and the name" "$(tr -d '\n ' <"$H/actions-runner/.runner")" "{\"agentId\":7,\"agentName\":\"cursio-mini\",\"gitHubUrl\":\"$URL\"}"
is "config.sh got the registration words and no token among them" "$(grep '^config.sh --unattended' "$LOG")" "config.sh --unattended --url $URL --name cursio-mini --labels cursio-mini --work _work"
is "config.sh ran once" "$(logged '^config.sh --unattended')" 1
has "and found the token in its environment" "$(cat "$LOG")" "config.sh: the token is in its environment: yes"
has "its PATH starts with the toolchain's folder" "$(cat "$LOG")" "config.sh: its PATH starts with: $H/.cargo/bin"
is "the .path file is the jobs' PATH" "$(cat "$H/actions-runner/.path")" "$H/.cargo/bin:$H/.local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
is "ONE LaunchAgent file" "$(ls "$H/Library/LaunchAgents" | wc -l | tr -d ' ')" 1
plist=$(tr -d '\n\t' <"$PLIST")
has "it has the label" "$plist" "<key>Label</key><string>dev.cursio.actions-runner</string>"
has "it runs run.sh from the runner's folder" "$plist" "<string>$H/actions-runner/run.sh</string>"
has "RunAtLoad" "$plist" "<key>RunAtLoad</key><true/>"
has "KeepAlive" "$plist" "<key>KeepAlive</key><true/>"
has "ProcessType Background" "$plist" "<key>ProcessType</key><string>Background</string>"
has "Nice 10" "$plist" "<key>Nice</key><integer>10</integer>"
has "PATH has ~/.cargo/bin" "$plist" "$H/.cargo/bin"
has "PATH has ~/.local/bin" "$plist" "$H/.local/bin"
has "a log file of its own" "$plist" "<string>$H/Library/Logs/cursio-actions-runner.log</string>"
if command -v plutil >/dev/null 2>&1; then
  is "plutil reads the file as a property list" "$(plutil -lint "$PLIST" 2>&1 | sed 's/^[^:]*: //')" "OK"
else
  ok "plutil is not here: the property list is not linted (it is on a Mac)"
fi
is "exactly one bootstrap" "$(logged '^launchctl bootstrap ')" 1
is "into the user's domain with the file" "$(grep '^launchctl bootstrap ' "$LOG")" "launchctl bootstrap gui/$uid $PLIST"
is "enabled before it was loaded" "$(grep '^launchctl ' "$LOG" | tail -n 2 | head -n 1)" "launchctl enable $LABEL_PATH"
is "the stand-in launchd has it loaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
canary_nowhere "install" "$CANARY" traced
# what each started command was given: the whole log is the arguments of config.sh, curl, launchctl and pgrep
is "no started command was given the token as an argument (the log of every argument)" "$(grep -cF "$CANARY" "$LOG")" 0
is "the trace holds the token on exactly one line" "$(grep -cF "$CANARY" "$T/err")" 1
trace_line=$(grep -F "$CANARY" "$T/err")
has "that line is the one assignment in the environment of config.sh" "$trace_line" "ACTIONS_RUNNER_INPUT_TOKEN=$CANARY"
rest=${trace_line//"ACTIONS_RUNNER_INPUT_TOKEN=$CANARY"/}
hasnt "and the token is nowhere else on it" "$rest" "$CANARY"
# bash 3.2 traces an assignment in front of a command on a line of its own, bash 5 puts both on one line: both are read here
config_line=$(grep -F "./config.sh --unattended" "$T/err" | sed "s/ACTIONS_RUNNER_INPUT_TOKEN=$CANARY//")
has "the trace shows the command that took it, with its arguments" "$config_line" "./config.sh --unattended --url $URL --name cursio-mini --labels cursio-mini --work _work"
hasnt "and no token among those arguments" "$config_line" "$CANARY"
has "the trace is a trace (the tool ran under bash -x)" "$ERR" "+ read -r TOKEN EXTRA"
for c in curl launchctl pgrep shasum tar mktemp; do
  is "the trace shows no token in a call of $c" "$(grep -E "^\++ ($c|command -v $c) " "$T/err" | grep -cF "$CANARY")" 0
done
reset_log

echo "== install twice is install once"
SNAP1=$(snap)
tool_run "$CANARY2" install --url "$URL"
is "the second install ends well" "$RC" 0
has "it says the runner is left as it is" "$OUT" "the runner is already unpacked in $H/actions-runner: left as it is"
has "and the registration" "$OUT" "the runner is already registered as 'cursio-mini' for $URL: left as it is"
has "and the agent" "$OUT" "the agent is already loaded and its file has not changed: left as it is"
is "no second download" "$(logged '^curl ')" 0
is "no second registration" "$(logged '^config.sh')" 0
is "no second load" "$(logged '^launchctl bootstrap')" 0
is "no unload either" "$(logged '^launchctl bootout')" 0
is "every file is as it was after the first (the same bytes) and no new one" "$(snap)" "$SNAP1"
canary_nowhere "the second install" "$CANARY2"
reset_log
tool_run "" install --url "$URL"
is "a third install with NOTHING on standard input: the runner is registered, so no token is wanted" "$RC" 0
has "it says the registration is left as it is" "$OUT" "the runner is already registered as 'cursio-mini' for $URL: left as it is"
is "and no config.sh ran" "$(logged '^config.sh')" 0
is "and every file is still as it was" "$(snap)" "$SNAP1"
reset_log
tool_run "$CANARY" install --url "$URL2"
is "another address without --replace is refused" "$RC" 1
has "and says so" "$ERR" "is already registered as 'cursio-mini' for $URL, not as 'cursio-mini' for $URL2: say --replace"
is "and nothing changed" "$(snap)" "$SNAP1"
tool_run "" install --url "$URL2" --replace
is "--replace wants a token, as a first install does" "$RC" 1
has "and says so" "$ERR" "no token came in"
is "and nothing changed" "$(snap)" "$SNAP1"
set_count Runner.Worker 1
tool_run "$CANARY" install --url "$URL2" --replace
is "--replace while a job runs is refused" "$RC" 1
has "and says why" "$ERR" "a job is running here"
is "and nothing changed" "$(snap)" "$SNAP1"
set_count Runner.Worker 0
reset_log
tool_run "$CANARY" install --url "$URL2" --replace
is "--replace with no job running ends well" "$RC" 0
is "config.sh got --replace" "$(grep '^config.sh --unattended' "$LOG")" "config.sh --unattended --url $URL2 --name cursio-mini --labels cursio-mini --work _work --replace"
is "the registration now names the new address" "$(grep -c "\"gitHubUrl\": \"$URL2\"" "$H/actions-runner/.runner")" 1
is "the agent was unloaded for it and loaded again" "$(logged '^launchctl bootstrap ')" 1
is "still one LaunchAgent file" "$(ls "$H/Library/LaunchAgents" | wc -l | tr -d ' ')" 1
is "and it is loaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
canary_nowhere "--replace" "$CANARY"
reset_log

echo "== status counts and never shows a command line"
mkdir -p "$H/actions-runner/_diag"
touch -t 202610301200 "$H/actions-runner/_diag/Worker_20261030-120000-utc.log"
set_count Runner.Listener 1
tool_run "" status
is "a live listener: exit 0" "$RC" 0
has "the version of the runner" "$OUT" "version 2.338.2"
has "who it is registered for" "$OUT" "registered: yes, as 'cursio-mini' for $URL2"
has "the agent's state and pid, two words out of launchd's text" "$OUT" "LaunchAgent: loaded, running (pid 4242)"
has "counts of processes" "$OUT" "listener processes: 1, job processes: 0"
has "the last job's time" "$OUT" "last job: 2026-10-30 12:00:00"
has "which tools the jobs will find" "$OUT" "tools on the jobs' PATH:"
has "and the guard's own words" "$OUT" "wait_quiet: no quiet window"
hasnt "launchd's own text (it holds the agent's environment) is not shown" "$OUT$ERR" "PROXYPASSWORD-CANARY"
hasnt "nor its environment" "$OUT$ERR" "https_proxy"
set_count Runner.Listener 0
tool_run "" status
is "no listener: exit 1" "$RC" 1
has "and says so" "$OUT" "listener processes: 0, job processes: 0"
is "status started nothing but the counts and launchd's own text" "$(grep -vcE '^(pgrep -x Runner\.(Listener|Worker)|launchctl print )' "$LOG")" 0
reset_log

echo "== stop and start"
set_count Runner.Worker 1
tool_run "" stop
is "stop while a job runs is refused" "$RC" 1
has "and says why" "$ERR" "stopping would cancel it"
is "the agent is still loaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
tool_run "" stop --now
is "stop --now goes on" "$RC" 0
set_count Runner.Worker 0
is "the agent is unloaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes || echo no)" no
is "and kept off" "$([ -f "$T/state/launchd.disabled" ] && echo yes)" yes
tool_run "" stop
is "stop again ends well" "$RC" 0
has "and says there was nothing to stop" "$OUT" "the agent was not loaded: nothing to stop"
tool_run "" start
is "start ends well" "$RC" 0
is "the agent is loaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
is "and no longer kept off" "$([ -f "$T/state/launchd.disabled" ] && echo yes || echo no)" no
reset_log
tool_run "" start
is "start again ends well" "$RC" 0
has "and says it is loaded" "$OUT" "the agent is already loaded"
is "without loading it a second time" "$(logged '^launchctl bootstrap')" 0
reset_log

echo "== a runner that was set up by hand is put under launchd with no token"
# The state of the real mini before the first install: the runner is unpacked and registered (by hand, for the same address under the same
# name) and there is no agent. The agent is taken away here and `install` brings it back.
SNAP_AGENT=$(snap)
tool_run "" stop
is "(set up) the agent is unloaded" "$RC" 0
rm -f "$PLIST"
printf '%s' "/usr/bin:/bin" >"$H/actions-runner/.path"
is "(set up) its file is gone, the runner stays unpacked and registered, and its .path is a shell's" "$([ -e "$PLIST" ] && echo yes || echo no)$([ -f "$H/actions-runner/.runner" ] && echo yes || echo no)$(cat "$H/actions-runner/.path")" "noyes/usr/bin:/bin"
tool_run "" install --url "$URL2" --dry-run
has "its dry run says the .path is written" "$OUT" "and write the PATH of the jobs ($H/.cargo/bin:$H/.local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin) into its .path file"
is "and changed nothing" "$(cat "$H/actions-runner/.path")$([ -e "$PLIST" ] && echo yes || echo no)" "/usr/bin:/binno"
reset_log
tool_run "" install --url "$URL2"
is "install with NOTHING on standard input is enough for it" "$RC" 0
has "it leaves the registration as it is" "$OUT" "the runner is already registered as 'cursio-mini' for $URL2: left as it is"
is "and gives the jobs this tool's PATH" "$(cat "$H/actions-runner/.path")" "$H/.cargo/bin:$H/.local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
is "no config.sh ran" "$(logged '^config.sh')" 0
is "nothing was downloaded" "$(logged '^curl ')" 0
is "the agent is loaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
is "and no longer kept off" "$([ -f "$T/state/launchd.disabled" ] && echo yes || echo no)" no
is "the folder is as it was with the agent in it (the same files, the same bytes)" "$(snap)" "$SNAP_AGENT"
reset_log

echo "== remove leaves nothing but the toolchain"
mkdir -p "$H/actions-runner/_work/widgets/widgets/target"
echo "a build" >"$H/actions-runner/_work/widgets/widgets/target/artefact"
mkdir -p "$H/Library/Logs"
echo "the agent's log" >"$H/Library/Logs/cursio-actions-runner.log"
SNAP2=$(snap)
tool_run "" remove
is "remove without a token is refused" "$RC" 1
has "and says so" "$ERR" "no token came in"
is "and nothing was deleted" "$(snap)" "$SNAP2"
set_count Runner.Worker 1
tool_run "$CANARY2" remove
is "remove while a job runs is refused" "$RC" 1
has "and says why" "$ERR" "removing the runner would cancel it"
is "and nothing was deleted" "$(snap)" "$SNAP2"
set_count Runner.Worker 0
touch "$T/state/config_fail"
tool_run "$CANARY2" remove
is "a remove token that GitHub refuses" "$RC" 1
has "says so" "$ERR" "did not de-register the runner"
is "the runner folder is still there" "$([ -d "$H/actions-runner" ] && echo yes)" yes
is "the work folder too" "$([ -f "$H/actions-runner/_work/widgets/widgets/target/artefact" ] && echo yes)" yes
is "the agent is unloaded (start loads it again)" "$([ -f "$T/state/launchd.loaded" ] && echo yes || echo no)" no
rm -f "$T/state/config_fail"
tool_run "" start
is "start brings it back" "$([ -f "$T/state/launchd.loaded" ] && echo yes)" yes
reset_log
BASH_FLAGS="-x"
tool_run "$CANARY2" remove
BASH_FLAGS=""
is "remove with a token ends well" "$RC" 0
is "config.sh was run once, to remove" "$(grep -c '^config.sh remove --unattended$' "$LOG")" 1
has "and found the token in its environment" "$(cat "$LOG")" "config.sh: the token is in its environment: yes"
is "the agent is unloaded" "$([ -f "$T/state/launchd.loaded" ] && echo yes || echo no)" no
is "the runner's folder is gone, the work folder with it" "$([ -e "$H/actions-runner" ] && echo yes || echo no)" no
is "the agent's file is gone" "$([ -e "$PLIST" ] && echo yes || echo no)" no
is "its log is gone" "$([ -e "$H/Library/Logs/cursio-actions-runner.log" ] && echo yes || echo no)" no
is "what is left is the toolchain, file for file" "$(files)" "$TOOLCHAIN"
is "the toolchain's bytes are as they were" "$(cd "$H" && find . -type f -exec shasum -a 256 {} + | sort)" "$TOOLCHAIN_SUMS"
canary_nowhere "remove" "$CANARY2" traced
is "the remove token was never an argument (the log of every argument)" "$(grep -cF "$CANARY2" "$LOG")" 0
is "in the trace it stands on one line only" "$(grep -cF "$CANARY2" "$T/err")" 1
trace_line=$(grep -F "$CANARY2" "$T/err")
has "the one assignment in the environment of config.sh" "$trace_line" "ACTIONS_RUNNER_INPUT_TOKEN=$CANARY2"
config_line=$(grep -F "./config.sh remove" "$T/err" | sed "s/ACTIONS_RUNNER_INPUT_TOKEN=$CANARY2//")
has "and the command that took it" "$config_line" "./config.sh remove --unattended"
hasnt "has no token among its arguments" "$config_line" "$CANARY2"
reset_log
tool_run "" remove
is "remove again ends well" "$RC" 0
is "and the home is the same" "$(files)" "$TOOLCHAIN"

echo "== install after remove, with a proxy; then remove --local-only"
tool_run "$CANARY" install --url "$URL" --proxy http://127.0.0.1:10809
is "install after remove ends well" "$RC" 0
has "the download went through the proxy" "$(grep '^curl ' "$LOG")" "-x http://127.0.0.1:10809"
has "config.sh was given the proxy in its environment" "$(cat "$LOG")" "config.sh: https_proxy: http://127.0.0.1:10809"
has "the agent's file has the proxy for the runner's own traffic" "$(tr -d '\n\t' <"$PLIST")" "<key>https_proxy</key><string>http://127.0.0.1:10809</string>"
hasnt "no proxy in the arguments of config.sh" "$(grep '^config.sh --unattended' "$LOG")" "127.0.0.1"
canary_nowhere "install after remove" "$CANARY"
reset_log
tool_run "" remove --local-only
is "remove --local-only needs no token" "$RC" 0
has "it says the runner is still on GitHub's list" "$OUT" "was not de-registered (--local-only)"
is "config.sh was not run" "$(logged '^config.sh')" 0
is "what is left is the toolchain" "$(files)" "$TOOLCHAIN"

echo "== what no word may ever do, over the whole run"
is "no started command was ps (a process's command line is never read)" "$(grep -c '^ps ' "$ALL")" 0
is "pgrep was only ever asked to count one name, with -x" "$(grep '^pgrep ' "$ALL" | grep -vcE '^pgrep -x Runner\.(Listener|Worker)$')" 0
is "and it was asked" "$([ "$(grep -c '^pgrep ' "$ALL")" -gt 0 ] && echo yes)" yes
is "neither token was in an argument of any started command, in the whole run" "$(grep -cF -e "$CANARY" -e "$CANARY2" "$ALL")" 0

echo
echo "test_runner_mini: $checks checks, $failed failed"
[ "$failed" -eq 0 ]
