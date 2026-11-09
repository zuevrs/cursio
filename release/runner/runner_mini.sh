#!/bin/bash
# runner_mini.sh: puts the GitHub Actions runner on the Mac mini, and watches, stops and removes it (release/RUNNER.md says what the
# runner is and what it can reach). It runs ON the Mac mini, also over ssh, and needs nothing but curl, shasum, tar and launchctl. The
# registration token is read from STANDARD INPUT only: never an argument, never a file, never printed. `bash runner_mini.sh help`.
#
# The version of the runner and the sum of its download are pinned here. A download whose sum differs is never unpacked.
RUNNER_VERSION="2.338.2"
RUNNER_SHA256="25a065af409ffa317ab4d5a3b614dd15fc9c40f2172bc1b35a1b1258e919a388"
RUNNER_ARCHIVE="actions-runner-osx-arm64-${RUNNER_VERSION}.tar.gz"
RUNNER_DOWNLOAD="https://github.com/actions/runner/releases/download/v${RUNNER_VERSION}/${RUNNER_ARCHIVE}"

set -u

RUNNER_LABEL="cursio-mini"                # the label a workflow asks for: CI_RUNS_ON = ["self-hosted","cursio-mini"]
AGENT_LABEL="dev.cursio.actions-runner"   # the LaunchAgent's own name

[ -n "${HOME:-}" ] && [ -d "$HOME" ] || { echo "runner_mini: HOME is not set" >&2; exit 2; }
RUNNER_HOME="$HOME/actions-runner"
PLIST="$HOME/Library/LaunchAgents/$AGENT_LABEL.plist"
LOG_FILE="$HOME/Library/Logs/cursio-actions-runner.log"
# What the jobs see: the toolchain (rustup's cargo, mbx) first, then Homebrew's tools (gh), then the system's.
RUN_PATH="$HOME/.cargo/bin:$HOME/.local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"
DOMAIN="gui/$(id -u)"
SELF_DIR=$(cd "$(dirname "$0")" && pwd)

say() { echo "runner_mini: $*"; }
die() { echo "runner_mini: $*" >&2; exit 1; }
usage_error() {
  echo "runner_mini: $*" >&2
  echo "runner_mini: the words are in: bash runner_mini.sh help" >&2
  exit 2
}

usage() {
  cat <<EOF
runner_mini.sh: the GitHub Actions runner of the Mac mini (version $RUNNER_VERSION of the runner, label $RUNNER_LABEL).

  bash runner_mini.sh install --url https://github.com/OWNER/REPO [--name NAME] [--replace] [--proxy URL] [--dry-run]
      Downloads the runner (the sum is checked), unpacks it into ~/actions-runner, registers it with the token that comes on
      standard input, and installs ONE LaunchAgent that starts it at login and again if it stops (low priority: nice 10, background).
      Run twice it does what it did the first time and no more. --replace registers it again under the same name. A runner that is
      already registered under this name for this address (one that was set up by hand) keeps its registration and needs no token.
  bash runner_mini.sh status [--dry-run]
      Is the listener alive, its version, the last job's time. Counts only, never a process's command line. Exit 0 when it runs.
  bash runner_mini.sh stop [--now] [--dry-run]       Unloads the agent and keeps it off. A running job stops the command unless --now.
  bash runner_mini.sh start [--dry-run]              Loads it again.
  bash runner_mini.sh remove [--local-only] [--now] [--dry-run]
      De-registers the runner with a REMOVE token that comes on standard input, unloads the agent, and deletes ~/actions-runner
      (the work folder with it), the agent's file and its log. The toolchain (~/.cargo, ~/.rustup, mbx) is left alone.
      --local-only deletes without a token; the runner then stays on GitHub's list as offline until someone deletes it there.

--dry-run says what the word would do and changes nothing. --proxy URL is for a mini that reaches GitHub through a proxy (no password
in the address: it is written into the agent's file). The token comes in like this, and is shown nowhere:
  gh api -X POST repos/OWNER/REPO/actions/runners/registration-token --jq .token | ssh macmini bash runner_mini.sh install --url ...
(a remove token is made at .../actions/runners/remove-token). Put this in the repository variable CI_RUNS_ON to send CI here:
  ["self-hosted","$RUNNER_LABEL"]
EOF
}

# ---- the words and their options ---------------------------------------------------------------------------------------------------

CMD=""
URL=""
NAME="$RUNNER_LABEL"
PROXY=""
DRY=0
REPLACE_FLAG=""
NOW_FLAG=0
LOCAL_ONLY=0

parse() {
  CMD=${1:-}
  [ $# -eq 0 ] || shift
  while [ $# -gt 0 ]; do
    case "$1" in
      --dry-run) DRY=1 ;;
      --replace) REPLACE_FLAG="--replace" ;;
      --now) NOW_FLAG=1 ;;
      --local-only) LOCAL_ONLY=1 ;;
      --url | --name | --proxy)
        [ $# -ge 2 ] || usage_error "$1 needs a value"
        case "$1" in --url) URL=$2 ;; --name) NAME=$2 ;; --proxy) PROXY=$2 ;; esac
        shift
        ;;
      --url=*) URL=${1#--url=} ;;
      --name=*) NAME=${1#--name=} ;;
      --proxy=*) PROXY=${1#--proxy=} ;;
      -h | --help) usage; exit 0 ;;
      # Only the option's own name is ever said back: a word that is not an option may be a token somebody typed here by mistake.
      -*) usage_error "I do not know the option ${1%%=*}" ;;
      *) usage_error "I take no argument after the word: the token comes on standard input, not here" ;;
    esac
    shift
  done
}

valid_url() {
  local rest
  case "$1" in https://github.com/*) ;; *) return 1 ;; esac
  rest=${1#https://github.com/}
  case "$rest" in '' | */ | *//* | */*/* | *[!A-Za-z0-9._/-]*) return 1 ;; esac
  return 0
}

check_options() {
  case "$CMD" in
    install)
      [ -n "$URL" ] || usage_error "install needs --url, the address of the repository (or organisation) the runner serves: https://github.com/OWNER/REPO"
      valid_url "$URL" || usage_error "the --url is https://github.com/OWNER or https://github.com/OWNER/REPO, nothing after that"
      case "$NAME" in '' | *[!A-Za-z0-9._-]*) usage_error "the --name is letters, digits, dot, dash and underscore" ;; esac
      ;;
  esac
  case "$PROXY" in
    '') ;;
    *@*) usage_error "a proxy address with a user name or password in it would be written into the agent's file: use one without" ;;
    http://* | https://* | socks5://* | socks5h://*) ;;
    *) usage_error "the --proxy is an address such as http://127.0.0.1:10809" ;;
  esac
}

# ---- what is there now -------------------------------------------------------------------------------------------------------------

count_of() { pgrep -x "$1" 2>/dev/null | wc -l | tr -d ' '; }
agent_loaded() { launchctl print "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1; }
unpacked() { [ -x "$RUNNER_HOME/bin/Runner.Listener" ] && [ -f "$RUNNER_HOME/config.sh" ] && [ -f "$RUNNER_HOME/run.sh" ]; }
registered() { [ -f "$RUNNER_HOME/.runner" ]; }
runner_json() { sed -n "s/.*\"$1\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" "$RUNNER_HOME/.runner" 2>/dev/null | head -n 1; }

epoch_text() {
  date -r "$1" '+%Y-%m-%d %H:%M:%S' 2>/dev/null || date -d "@$1" '+%Y-%m-%d %H:%M:%S' 2>/dev/null || echo "$1"
}

check_platform() {
  local os arch
  os=$(uname -s)
  arch=$(uname -m)
  [ "$os" = Darwin ] && [ "$arch" = arm64 ] || die "this is the runner for a Mac with Apple silicon, and this machine is $os $arch"
}

need_tools() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is needed and is not on this machine's PATH"
  done
}

# A job that is running when the agent is stopped is cancelled. Say so, unless the person said --now.
refuse_if_a_job_runs() {
  local jobs
  jobs=$(count_of Runner.Worker)
  if [ "$jobs" -gt 0 ] && [ "$NOW_FLAG" != 1 ]; then
    die "a job is running here ($jobs job process(es)): $1 would cancel it. Wait for it to end, or say --now."
  fi
}

# ---- the token ----------------------------------------------------------------------------------------------------------------------

TOKEN=""
EXTRA=""

# Reads one line from standard input into TOKEN. Nothing here puts TOKEN into a command's arguments or a test (those would show in a
# trace with `bash -x`): its length is looked at, and it is used in one place only, the environment of config.sh.
read_token() {
  if [ -t 0 ]; then
    die "the token is read from standard input, and standard input is a terminal here: pipe it in, for example   gh api -X POST repos/OWNER/REPO/actions/runners/registration-token --jq .token | bash runner_mini.sh $CMD ..."
  fi
  IFS=$' \t\r\n' read -r TOKEN EXTRA
  [ "${#TOKEN}" -ge 10 ] || die "no token came in on standard input (or it is too short to be one)"
  [ "${#EXTRA}" -eq 0 ] || die "standard input holds more than one word: a token is one word"
}

# ---- install --------------------------------------------------------------------------------------------------------------------------

TMP_DIR=""
cleanup() { [ -z "$TMP_DIR" ] || rm -rf "$TMP_DIR"; }
trap cleanup EXIT

fetch_and_unpack() {
  local got existed=0
  [ -d "$RUNNER_HOME" ] && existed=1
  TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/runner_mini.XXXXXX") || die "could not make a temporary folder"
  say "downloading $RUNNER_DOWNLOAD"
  if [ -n "$PROXY" ]; then
    curl -fsSL --retry 3 -x "$PROXY" --output "$TMP_DIR/$RUNNER_ARCHIVE" "$RUNNER_DOWNLOAD" || die "the download failed: is GitHub reachable from here (see --proxy)?"
  else
    curl -fsSL --retry 3 --output "$TMP_DIR/$RUNNER_ARCHIVE" "$RUNNER_DOWNLOAD" || die "the download failed: is GitHub reachable from here (see --proxy)?"
  fi
  got=$(shasum -a 256 "$TMP_DIR/$RUNNER_ARCHIVE" | cut -d' ' -f1)
  if [ "$got" != "$RUNNER_SHA256" ]; then
    rm -f "$TMP_DIR/$RUNNER_ARCHIVE"
    die "the download's sum is $got and the pinned sum is $RUNNER_SHA256: the file was deleted and nothing was unpacked or changed"
  fi
  say "the sum of the download is the pinned one"
  mkdir -p "$RUNNER_HOME" || die "could not make $RUNNER_HOME"
  if ! tar -xzf "$TMP_DIR/$RUNNER_ARCHIVE" -C "$RUNNER_HOME" || ! unpacked; then
    # A folder this run made is taken away again; one that was there before is not touched beyond what the archive wrote.
    [ "$existed" = 1 ] || rm -rf "$RUNNER_HOME"
    die "the archive did not hold a runner (no bin/Runner.Listener, config.sh and run.sh came out of it)"
  fi
  rm -rf "$TMP_DIR"
  TMP_DIR=""
  say "unpacked the runner into $RUNNER_HOME"
}

register() {
  say "registering the runner '$NAME' with the label $RUNNER_LABEL for $URL"
  # The token reaches config.sh in the environment of that one command, which is where the runner reads it from (ACTIONS_RUNNER_INPUT_TOKEN):
  # never as an argument, which any process on the machine can list. The PATH given to it is the one the jobs will have; the runner keeps it in .path.
  # REPLACE_FLAG is the flag or nothing, so it is not quoted.
  # shellcheck disable=SC2086
  (
    cd "$RUNNER_HOME" || exit 1
    if [ -n "$PROXY" ]; then export https_proxy="$PROXY" http_proxy="$PROXY" HTTPS_PROXY="$PROXY" HTTP_PROXY="$PROXY"; fi
    ACTIONS_RUNNER_INPUT_TOKEN="$TOKEN" PATH="$RUN_PATH" ./config.sh --unattended --url "$URL" --name "$NAME" --labels "$RUNNER_LABEL" --work _work $REPLACE_FLAG
  ) || die "config.sh did not register the runner (a token lives one hour and is used once: make a new one)"
  TOKEN=""
  printf '%s' "$RUN_PATH" >"$RUNNER_HOME/.path"
}

xml() { printf '%s' "$1" | sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g'; }

write_plist() {
  local file=$1
  {
    cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>$AGENT_LABEL</string>
	<key>ProgramArguments</key>
	<array>
		<string>$(xml "$RUNNER_HOME/run.sh")</string>
	</array>
	<key>WorkingDirectory</key>
	<string>$(xml "$RUNNER_HOME")</string>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ProcessType</key>
	<string>Background</string>
	<key>Nice</key>
	<integer>10</integer>
	<key>ThrottleInterval</key>
	<integer>30</integer>
	<key>SoftResourceLimits</key>
	<dict>
		<key>NumberOfFiles</key>
		<integer>10240</integer>
	</dict>
	<key>EnvironmentVariables</key>
	<dict>
		<key>PATH</key>
		<string>$(xml "$RUN_PATH")</string>
EOF
    if [ -n "$PROXY" ]; then
      local var
      for var in https_proxy http_proxy HTTPS_PROXY HTTP_PROXY; do
        printf '\t\t<key>%s</key>\n\t\t<string>%s</string>\n' "$var" "$(xml "$PROXY")"
      done
      printf '\t\t<key>no_proxy</key>\n\t\t<string>localhost,127.0.0.1</string>\n'
    fi
    cat <<EOF
	</dict>
	<key>StandardOutPath</key>
	<string>$(xml "$LOG_FILE")</string>
	<key>StandardErrorPath</key>
	<string>$(xml "$LOG_FILE")</string>
</dict>
</plist>
EOF
  } >"$file"
}

# Writes the agent's file when it is new or changed, and loads the agent. Prints nothing about the file's contents.
install_agent() {
  local new changed=1
  mkdir -p "$(dirname "$PLIST")" "$(dirname "$LOG_FILE")" || die "could not make the folders for the agent's file"
  new="$PLIST.new.$$"
  write_plist "$new"
  if [ -f "$PLIST" ] && cmp -s "$new" "$PLIST"; then
    changed=0
    rm -f "$new"
  else
    chmod 644 "$new"
    mv "$new" "$PLIST"
    say "wrote the LaunchAgent $PLIST"
  fi
  if agent_loaded; then
    if [ "$changed" = 0 ]; then
      say "the agent is already loaded and its file has not changed: left as it is"
      return 0
    fi
    if [ "$(count_of Runner.Worker)" -gt 0 ] && [ "$NOW_FLAG" != 1 ]; then
      say "the agent's file changed, but a job is running: the new file is used the next time the agent starts (stop and start it, or say --now)"
      return 0
    fi
    launchctl bootout "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || true
  fi
  launchctl enable "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || true
  launchctl bootstrap "$DOMAIN" "$PLIST" || die "launchd would not load the agent (it is a per-user agent: is somebody logged in at this Mac? launchctl said the line above)"
  say "loaded the agent into launchd ($DOMAIN): it starts at login and again if it stops"
}

cmd_install() {
  local old_name old_url
  if [ "$DRY" = 1 ]; then
    say "dry run: nothing is changed. install would:"
    if unpacked; then
      say "  1. leave the runner that is already unpacked in $RUNNER_HOME"
    else
      say "  1. download $RUNNER_ARCHIVE from github.com/actions/runner, check its sha-256 against the pinned one (refuse it if it differs) and unpack it into $RUNNER_HOME"
    fi
    if registered && [ -z "$REPLACE_FLAG" ]; then
      say "  2. leave the registration that is there ('$(runner_json agentName)' for $(runner_json gitHubUrl)), and write the PATH of the jobs ($RUN_PATH) into its .path file"
    else
      say "  2. register the runner '$NAME' with the label $RUNNER_LABEL for $URL, with the token that comes on standard input${REPLACE_FLAG:+ (replacing the old registration of that name)}"
    fi
    say "  3. write the LaunchAgent $PLIST (RunAtLoad, KeepAlive, ProcessType Background, Nice 10, PATH $RUN_PATH${PROXY:+, proxy $PROXY})"
    say "  4. load it with launchctl into $DOMAIN, unless it is loaded and unchanged"
    say "  (before that it refuses when a runner that launchd does not own is running here, and it needs curl, shasum, tar, launchctl and an Apple-silicon Mac)"
    exit 0
  fi
  check_platform
  need_tools curl shasum tar launchctl pgrep
  # A token is asked for only when the runner is going to be registered: one that is already registered (by hand, say) needs none to be
  # put under launchd, and a token that is made and not used is a token for nothing.
  if ! registered || [ -n "$REPLACE_FLAG" ]; then read_token; fi
  if [ "$(count_of Runner.Listener)" -gt 0 ] && ! agent_loaded; then
    die "a runner is already running here that launchd does not own (started by hand with run.sh?). Stop it first (Ctrl-C in its window; or, when no job runs ('pgrep -x Runner.Worker' says nothing), 'pkill -x Runner.Listener'), then run install again."
  fi
  if registered && [ -n "$REPLACE_FLAG" ]; then
    agent_loaded && refuse_if_a_job_runs "registering again"
  fi
  if unpacked; then
    say "the runner is already unpacked in $RUNNER_HOME: left as it is (it updates itself)"
  else
    fetch_and_unpack
  fi
  if registered && [ -z "$REPLACE_FLAG" ]; then
    old_name=$(runner_json agentName)
    old_url=$(runner_json gitHubUrl)
    if [ "$old_name" != "$NAME" ] || [ "$old_url" != "$URL" ]; then
      die "this runner is already registered as '$old_name' for $old_url, not as '$NAME' for $URL: say --replace to register it again"
    fi
    say "the runner is already registered as '$old_name' for $old_url: left as it is"
    # The jobs' PATH is this tool's, whoever registered the runner: one that was set up by hand keeps the PATH of the shell it was set up in.
    printf '%s' "$RUN_PATH" >"$RUNNER_HOME/.path"
  else
    if registered; then
      agent_loaded && launchctl bootout "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1
      rm -f "$RUNNER_HOME/.runner" "$RUNNER_HOME/.credentials" "$RUNNER_HOME/.credentials_rsaparams"
      say "dropped the old registration files; GitHub replaces its list entry of the same name"
    fi
    register
  fi
  install_agent
  say "done. The runner '$NAME' serves $URL, runs under launchd, and has the label $RUNNER_LABEL."
  say "To send CI to it, set the repository variable CI_RUNS_ON to:  [\"self-hosted\",\"$RUNNER_LABEL\"]"
  say "    gh variable set CI_RUNS_ON --repo OWNER/REPO --body '[\"self-hosted\",\"$RUNNER_LABEL\"]'"
  say "To go back to GitHub's own runners: gh variable delete CI_RUNS_ON --repo OWNER/REPO"
}

# ---- status, stop, start -------------------------------------------------------------------------------------------------------------

cmd_status() {
  local listeners workers version name url shown state pid last tool have missing
  [ "$DRY" != 1 ] || say "status only reads, so --dry-run changes nothing here either"
  say "runner folder: $RUNNER_HOME"
  if unpacked; then
    version=$("$RUNNER_HOME/bin/Runner.Listener" --version 2>/dev/null | head -n 1)
    say "program: version ${version:-unknown} (this script pins $RUNNER_VERSION; the runner updates itself, so another number is usual later)"
  else
    say "program: not unpacked there"
  fi
  if registered; then
    name=$(runner_json agentName)
    url=$(runner_json gitHubUrl)
    say "registered: yes, as '${name:-?}' for ${url:-?}"
  else
    say "registered: no"
  fi
  if [ -f "$PLIST" ]; then
    if agent_loaded; then
      # Only two words are taken out of what launchd says: its own text holds the agent's environment.
      shown=$(launchctl print "$DOMAIN/$AGENT_LABEL" 2>/dev/null)
      state=$(printf '%s\n' "$shown" | sed -n 's/^[[:space:]]*state = \(.*\)$/\1/p' | head -n 1)
      pid=$(printf '%s\n' "$shown" | sed -n 's/^[[:space:]]*pid = \([0-9][0-9]*\)$/\1/p' | head -n 1)
      say "LaunchAgent: loaded, ${state:-state unknown}${pid:+ (pid $pid)}"
    else
      say "LaunchAgent: installed but not loaded (start loads it)"
    fi
  else
    say "LaunchAgent: not installed"
  fi
  listeners=$(count_of Runner.Listener)
  workers=$(count_of Runner.Worker)
  say "listener processes: $listeners, job processes: $workers"
  last=$(ls -t "$RUNNER_HOME"/_diag/Worker_*.log 2>/dev/null | head -n 1)
  if [ -n "$last" ]; then
    say "last job: $(epoch_text "$(stat -c %Y "$last" 2>/dev/null || stat -f %m "$last" 2>/dev/null)")"
  else
    say "last job: none yet"
  fi
  have="" missing=""
  for tool in git gh curl shasum tar rustup cargo mbx cargo-deny python3; do
    if PATH="$RUN_PATH" command -v "$tool" >/dev/null 2>&1; then have="$have $tool"; else missing="$missing $tool"; fi
  done
  say "tools on the jobs' PATH:${have:- none}; missing:${missing:- none}"
  if [ -f "$SELF_DIR/wait_quiet.sh" ]; then bash "$SELF_DIR/wait_quiet.sh" status || true; fi
  [ "$listeners" -gt 0 ]
}

cmd_stop() {
  if [ "$DRY" = 1 ]; then
    say "dry run: nothing is changed. stop would unload the agent $AGENT_LABEL from $DOMAIN (refusing while a job runs, unless --now) and disable it, so that it stays off after the next login"
    exit 0
  fi
  [ -f "$PLIST" ] || die "the agent is not installed ($PLIST is not there)"
  if agent_loaded; then
    refuse_if_a_job_runs "stopping"
    launchctl bootout "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || die "launchd would not unload the agent"
    say "unloaded the agent: the runner is stopped"
  else
    say "the agent was not loaded: nothing to stop"
  fi
  launchctl disable "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || true
  say "it stays off, also after the next login. 'bash runner_mini.sh start' brings it back."
}

cmd_start() {
  if [ "$DRY" = 1 ]; then
    say "dry run: nothing is changed. start would enable the agent $AGENT_LABEL and load it into $DOMAIN, if it is not loaded"
    exit 0
  fi
  [ -f "$PLIST" ] || die "the agent is not installed ($PLIST is not there): run install first"
  launchctl enable "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || true
  if agent_loaded; then
    say "the agent is already loaded"
    return 0
  fi
  launchctl bootstrap "$DOMAIN" "$PLIST" || die "launchd would not load the agent (is somebody logged in at this Mac?)"
  say "loaded the agent: the runner starts"
}

# ---- remove ---------------------------------------------------------------------------------------------------------------------------

cmd_remove() {
  if [ "$DRY" = 1 ]; then
    say "dry run: nothing is changed. remove would:"
    if [ "$LOCAL_ONLY" = 1 ]; then
      say "  1. unload the agent, and not de-register the runner (--local-only): it stays on GitHub's list as offline"
    elif registered; then
      say "  1. unload the agent, then de-register the runner with the remove token that comes on standard input"
    else
      say "  1. unload the agent (this runner is not registered, so there is nothing to de-register)"
    fi
    say "  2. delete $RUNNER_HOME (with its work folder), $PLIST and $LOG_FILE"
    say "  3. leave the toolchain (~/.cargo, ~/.rustup, mbx) alone"
    exit 0
  fi
  [ "${RUNNER_HOME##*/}" = actions-runner ] || die "refusing to delete $RUNNER_HOME"
  refuse_if_a_job_runs "removing the runner"
  if registered && [ "$LOCAL_ONLY" != 1 ]; then
    read_token
  fi
  if agent_loaded; then
    launchctl bootout "$DOMAIN/$AGENT_LABEL" >/dev/null 2>&1 || die "launchd would not unload the agent; nothing was deleted"
    say "unloaded the agent"
  fi
  if registered && [ "$LOCAL_ONLY" != 1 ]; then
    unpacked || die "the runner program is not there to de-register with: say --local-only to delete the rest (it stays on GitHub's list as offline)"
    (
      cd "$RUNNER_HOME" || exit 1
      if [ -n "$PROXY" ]; then export https_proxy="$PROXY" http_proxy="$PROXY" HTTPS_PROXY="$PROXY" HTTP_PROXY="$PROXY"; fi
      ACTIONS_RUNNER_INPUT_TOKEN="$TOKEN" PATH="$RUN_PATH" ./config.sh remove --unattended
    ) || die "config.sh did not de-register the runner (a token lives one hour and is used once: make a new one). The agent is unloaded and nothing was deleted; 'start' loads it again."
    TOKEN=""
    say "de-registered the runner from GitHub"
  elif registered; then
    say "the runner was not de-registered (--local-only): delete it from the repository's Settings, Actions, Runners"
  fi
  rm -f "$PLIST" "$LOG_FILE"
  rm -rf "$RUNNER_HOME"
  say "deleted $RUNNER_HOME, the agent's file and its log. The toolchain was not touched."
}

# ---- the words --------------------------------------------------------------------------------------------------------------------------

parse "$@"
check_options
case "$CMD" in
  install) cmd_install ;;
  status) cmd_status ;;
  stop) cmd_stop ;;
  start) cmd_start ;;
  remove) cmd_remove ;;
  help | -h | --help | "") usage ;;
  *) usage_error "I do not know the word '$CMD'" ;;
esac
