#!/bin/bash
# deny_check.sh: what the `cargo-deny (our own Mac)` step of ci.yml runs once cargo-deny is installed (b2016), for example
#
#   bash release/runner/deny_check.sh
#
# Why. The advisory database comes from GitHub over our own Mac's route, which drops now and then (a drop failed the Dependencies job of
# run 43748063933 with `failed to fetch advisory database ... error sending request`). The step tried the fetch up to three times, but the
# check that came after it fetches the database AGAIN by itself, so one more drop failed the job all the same, and a route that had just
# answered was asked a fourth time. Now everything that needs the network is fetched in the loop, and the check runs OFFLINE on what is on
# the disk:
#
#   * The loop is `cargo fetch --locked` (the crates of Cargo.lock for every platform: the offline check reads the manifest of each, so a
#     crate that only a Windows build uses, new in a lockfile change, must be on the disk first; `cargo metadata --offline` ends with
#     `failed to download` when one is not) and then `cargo deny fetch` (the advisory database and the crates.io index). Up to three
#     tries, twenty seconds apart.
#   * All tries failed: one `::warning::` line says so. The check still judges, on the copy of the database that the last good run left
#     (it may be a few days old): an advisory that is in the copy fails the job, as with a fresh one. Only one newer than the copy can slip
#     through, and the next run that has a route finds it. With no copy at all, or a crate that is missing, the check fails, as it must.
#   * A try worked: the check reads what that try fetched and goes to the network no more.
#
# The check is what the action cargo-deny-action runs on GitHub's own machines: `cargo deny --all-features check` (advisories, bans,
# licenses, sources). A cargo-deny that does not know the flag --offline (it was tried on 0.20.2; the step installs the 0.18 line) is run
# the way it always was, and the log says so.
#
#   DENY_FETCH_TRIES   3    how many times the fetch is tried
#   DENY_FETCH_WAIT    20   seconds between two tries
#
# bash 3.2 (the one macOS ships) is enough. It ends with the status of the check.

set -u

say() { echo "deny_check: $*"; }

tries=${DENY_FETCH_TRIES:-3}
pause=${DENY_FETCH_WAIT:-20}
for value in "$tries" "$pause"; do
  case "$value" in '' | *[!0-9]* | ????*) echo "deny_check: DENY_FETCH_TRIES and DENY_FETCH_WAIT must be whole numbers, not '$value'" >&2; exit 2 ;; esac
done
tries=$((10#$tries))
pause=$((10#$pause))
[ "$tries" -ge 1 ] || tries=1

fetched=no
try=1
while [ "$try" -le "$tries" ]; do
  if cargo fetch --locked && cargo deny fetch; then
    fetched=yes
    break
  fi
  echo "::warning::the fetch of the crates or of the advisory database failed (try $try of $tries)"
  [ "$try" = "$tries" ] || sleep "$pause"
  try=$((try + 1))
done

if [ "$fetched" = no ]; then
  echo "::warning::the crates or the advisory database could not be fetched (tries: $tries): the check below reads what is on this Mac, which may be a few days old (and fails when something is missing)"
fi

if cargo deny --offline --version > /dev/null 2>&1; then
  cargo deny --offline --all-features check
else
  say "this cargo-deny does not know --offline: its check may fetch the database once more by itself"
  cargo deny --all-features check
fi
