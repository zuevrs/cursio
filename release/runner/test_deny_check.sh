#!/bin/bash
# test_deny_check.sh [SCRIPT]: proves release/runner/deny_check.sh (b2016) with a stand-in `cargo` and a stand-in `sleep`: scripts that answer the
# way cargo and cargo-deny answer and write down how they were called. Nothing here runs a real cargo, touches the network, the repository or a
# runner, or waits for the clock. With a SCRIPT it runs that one instead (a copy of the step as it was before the mend fails the checks that
# are about the mend: that is how the test is shown to be red on the old text).
#
#   bash release/runner/test_deny_check.sh
#
# bash 3.2 is enough. It ends with one line, `test_deny_check: N checks, F failed`, and exits 1 when F is not 0.

here=$(cd "$(dirname "$0")" && pwd)
script="${1:-$here/deny_check.sh}"
T=$(mktemp -d "${TMPDIR:-/tmp}/deny_check_test.XXXXXX") || exit 2
trap 'rm -rf "$T"' EXIT

checks=0
failed=0
ok() { checks=$((checks + 1)); echo "ok   $1"; }
bad() { checks=$((checks + 1)); failed=$((failed + 1)); echo "FAIL $1"; }
is() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1: got '$2', wanted '$3'"; fi; }
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1: '$3' is not in: $2" ;; esac; }
hasnt() { case "$2" in *"$3"*) bad "$1: '$3' is in: $2" ;; *) ok "$1" ;; esac; }
# lines TEXT LINE: how many whole lines of TEXT are LINE.
lines() { printf '%s\n' "$1" | grep -c -x -F -- "$2"; }

mkdir -p "$T/bin"
# The stand-in cargo. Every call adds its arguments, one line a call, to $STAND_IN_CALLS. What it does is told by variables:
#   STAND_IN_CRATE_FAILS  N   the first N calls of `cargo fetch --locked` fail (the route dropped)
#   STAND_IN_DB_FAILS     N   the first N calls of `cargo deny fetch` fail
#   STAND_IN_NO_OFFLINE   yes a cargo-deny that does not know --offline
#   STAND_IN_ROUTE_DOWN   yes a check that is not offline fetches the database by itself and fails
#   STAND_IN_MISSING_CRATE yes an offline check that finds a crate not on the disk fails (the real one: `failed to download`)
#   STAND_IN_CHECK_RC     N   the status of a check that got as far as judging (0 when not said)
cat >"$T/bin/cargo" <<'EOF'
#!/bin/sh
echo "$*" >>"${STAND_IN_CALLS:-/dev/null}"
count() { n=$(cat "$1" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" >"$1"; echo "$n"; }
case "$1 $2" in
  "install --locked") exit 0 ;;
  "fetch --locked")
    n=$(count "$STAND_IN_DIR/crate_tries")
    if [ "$n" -le "${STAND_IN_CRATE_FAILS:-0}" ]; then echo "error: failed to download from the registry: error sending request" >&2; exit 101; fi
    exit 0
    ;;
  "deny fetch")
    n=$(count "$STAND_IN_DIR/db_tries")
    if [ "$n" -le "${STAND_IN_DB_FAILS:-0}" ]; then echo "error: failed to fetch advisory database: error sending request" >&2; exit 1; fi
    exit 0
    ;;
esac
[ "$1" = deny ] || { echo "stand-in cargo: a call that was not expected: $*" >&2; exit 99; }
shift
offline=no
version=no
check=no
for a in "$@"; do
  case "$a" in
    --offline) offline=yes ;;
    --version) version=yes ;;
    check) check=yes ;;
  esac
done
if [ "$offline" = yes ] && [ "${STAND_IN_NO_OFFLINE:-no}" = yes ]; then echo "error: unexpected argument '--offline' found" >&2; exit 2; fi
if [ "$version" = yes ]; then echo "cargo-deny 0.18.9"; exit 0; fi
[ "$check" = yes ] || { echo "stand-in cargo: a deny call that was not expected: $*" >&2; exit 99; }
if [ "$offline" = no ]; then
  echo "fetching the advisory database"
  if [ "${STAND_IN_ROUTE_DOWN:-no}" = yes ]; then echo "error: failed to fetch advisory database: error sending request" >&2; exit 1; fi
fi
if [ "$offline" = yes ] && [ "${STAND_IN_MISSING_CRATE:-no}" = yes ]; then
  echo "error: failed to download \`windows-foo v0.5.0\`: attempting to make an HTTP request, but --offline was specified" >&2
  exit 1
fi
echo "advisories, bans, licenses, sources: judged"
exit "${STAND_IN_CHECK_RC:-0}"
EOF
cat >"$T/bin/sleep" <<'EOF'
#!/bin/sh
echo "sleep $*" >>"${STAND_IN_CALLS:-/dev/null}"
EOF
chmod +x "$T/bin/cargo" "$T/bin/sleep"

# run [VAR=VALUE ...]: runs the script in a folder of its own with the stand-ins first on the PATH and a wait of seven seconds (which the
# stand-in sleep only writes down). $out is its output, $rc its status, $calls what cargo and sleep were asked.
run() {
  rm -rf "$T/case"
  mkdir -p "$T/case"
  : >"$T/case/calls"
  out=$(cd "$T/case" && env PATH="$T/bin:$PATH" STAND_IN_DIR="$T/case" STAND_IN_CALLS="$T/case/calls" DENY_FETCH_WAIT=7 "$@" bash "$script" 2>&1)
  rc=$?
  calls=$(cat "$T/case/calls")
}

# ---- the route works -------------------------------------------------------------------------------------------------------------

run
is "a good run ends well" "$rc" 0
is "a good run fetches the crates, then the database, then judges offline, and asks nothing else" "$calls" "$(printf '%s\n' 'fetch --locked' 'deny fetch' 'deny --offline --version' 'deny --offline --all-features check')"
hasnt "a good run warns of nothing" "$out" "::warning::"

# ---- the route drops now and then ------------------------------------------------------------------------------------------------

run STAND_IN_DB_FAILS=2
is "two dropped fetches and a third that works: the job is well" "$rc" 0
is "it fetched the database three times" "$(lines "$calls" 'deny fetch')" 3
is "it waited the given seven seconds between the tries, twice" "$(lines "$calls" 'sleep 7')" 2
is "and judged once, offline" "$(lines "$calls" 'deny --offline --all-features check')" 1
has "each dropped try is a warning that says which" "$out" "::warning::the fetch of the crates or of the advisory database failed (try 1 of 3)"
has "the second too" "$out" "(try 2 of 3)"
hasnt "a try that worked after two is no reason for the warning of all three" "$out" "could not be fetched (tries: 3)"

run STAND_IN_CRATE_FAILS=2
is "two dropped fetches of the crates and a third that works: the job is well" "$rc" 0
is "the database is fetched in the round in which the crates came, and not before" "$(lines "$calls" 'deny fetch')" 1
is "the check is offline" "$(lines "$calls" 'deny --offline --all-features check')" 1

# ---- the route is down for all three tries ---------------------------------------------------------------------------------------

run STAND_IN_DB_FAILS=9 STAND_IN_ROUTE_DOWN=yes
is "three dropped fetches and a copy that is clean: the job is well (the check does not fetch a fourth time)" "$rc" 0
is "the database was fetched three times and no more" "$(lines "$calls" 'deny fetch')" 3
is "it waited between the tries and not after the third: two waits" "$(lines "$calls" 'sleep 7')" 2
has "one warning says that nothing was fetched" "$out" "::warning::the crates or the advisory database could not be fetched (tries: 3)"
is "the check ran offline on the copy" "$(lines "$calls" 'deny --offline --all-features check')" 1
hasnt "and no check was run that may fetch" "$calls" "deny --all-features check"

run STAND_IN_DB_FAILS=9 STAND_IN_ROUTE_DOWN=yes STAND_IN_CHECK_RC=1
is "three dropped fetches and an advisory in the copy: the job FAILS" "$rc" 1
has "and it still says that nothing was fetched" "$out" "::warning::the crates or the advisory database could not be fetched (tries: 3)"

run STAND_IN_CRATE_FAILS=9 STAND_IN_MISSING_CRATE=yes
is "the crates cannot be fetched and one is missing: the job fails, as it must" "$rc" 1
has "its words are the check's own" "$out" "failed to download"
is "the database is not asked for while the crates fail" "$(lines "$calls" 'deny fetch')" 0

# ---- a new advisory still fails the job ------------------------------------------------------------------------------------------

run STAND_IN_CHECK_RC=3
is "a check that judges against us ends the job with its own status" "$rc" 3
hasnt "no warning when everything was fetched" "$out" "could not be fetched"

# ---- an old cargo-deny -----------------------------------------------------------------------------------------------------------

run STAND_IN_NO_OFFLINE=yes
is "a cargo-deny that does not know --offline: the job is well" "$rc" 0
has "the log says that it does not" "$out" "does not know --offline"
is "its check is the one it always was" "$(lines "$calls" 'deny --all-features check')" 1

# ---- what it is told ---------------------------------------------------------------------------------------------------------------

run DENY_FETCH_TRIES=1 STAND_IN_DB_FAILS=9 STAND_IN_ROUTE_DOWN=yes
is "one try: one fetch of the database" "$(lines "$calls" 'deny fetch')" 1
is "one try: no wait" "$(lines "$calls" 'sleep 7')" 0
has "one try: the warning says (tries: 1)" "$out" "::warning::the crates or the advisory database could not be fetched (tries: 1)"
is "one try: the check still ran offline" "$(lines "$calls" 'deny --offline --all-features check')" 1

run DENY_FETCH_TRIES=x
is "a number that is not one is refused (usage)" "$rc" 2
is "and nothing was asked of cargo" "$calls" ""
run DENY_FETCH_WAIT=-1
is "a wait that is not a number is refused" "$rc" 2

echo "test_deny_check: $checks checks, $failed failed"
[ "$failed" = 0 ]
