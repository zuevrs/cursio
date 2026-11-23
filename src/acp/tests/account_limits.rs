//! What Claude Code tells of its allowance is kept in the folder of the account the Thread runs on, as well as where the chip reads it (b2756, the Accounts page).
//!
//! The engine already keeps what the adapter says after a turn (`_meta["_claude/rateLimit"]`) in the file that the chip over the field reads (`claude_rate_limit.rs`). That file is the
//! person's own, one for all the accounts: it says how the account in use stands and nothing of the others. `accounts::list_in` reads the windows of an account from the account's own
//! folder (`claude-limits.json` in it), so a Thread that runs on an account keeps what it is told there too, and the page of the accounts has a bar for each account that a Thread has
//! run on. A Thread on no account, and a session that is loaded (what it tells again is the past), keep nothing in any account. Never a real agent, and never the person's own accounts.

use super::*;
use crate::accounts;
use crate::limits;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;

/// A time to give the store: it keeps names, and no test here reads it back.
const NOW: i64 = 1_760_000_000;

/// The program of Claude Code's adapter as a Thread starts it.
fn claude() -> Options {
    Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

/// The `usage_update` of the adapter after a turn, with the SDK's rate-limit info in it.
fn usage_with(rate: Value) -> Value {
    json!({"sessionUpdate": "usage_update", "used": 31_000, "size": 200_000, "_meta": {"model": "claude-sonnet-4-5", "_claude/rateLimit": rate}})
}

fn five_hour_rate(utilization: f64, resets_at: i64) -> Value {
    json!({"status": "allowed_warning", "resetsAt": resets_at, "rateLimitType": "five_hour", "utilization": utilization})
}

/// Two accounts of Claude Code in a folder of the test's own, `work` in use and `team` made.
struct Accounts {
    // The folder goes when this does.
    _scratch: Scratch,
    base: PathBuf,
}

impl Accounts {
    fn new(label: &str) -> Accounts {
        let scratch = Scratch::new(label);
        let base = scratch.create().join("accounts");
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "team", NOW).unwrap();
        Accounts { _scratch: scratch, base }
    }

    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }

    /// How much of the five hours the list of accounts says an account has used.
    fn five_hours_of(&self, name: &str) -> Option<u8> {
        let listed = accounts::list_in(&self.base, Some(Product::Claude), limits::now());
        listed.iter().find(|info| info.profile == name).and_then(|info| info.five_hour_pct)
    }
}

/// A Thread of Claude Code that is up, watching the accounts of `profiles`, and begun on `on` (none: it began on no account).
fn thread_on(profiles: &Accounts, on: Option<&str>) -> Talk {
    let mut talk = Talk::new(claude());
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, on.map(|name| profiles.dir(name)));
    talk.up();
    talk.heard();
    talk
}

#[test]
fn the_hours_that_the_adapter_tells_are_kept_in_the_folder_of_the_account_the_thread_runs_on_and_in_no_other() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-own");
    let profiles = Accounts::new("account-limits-own");
    let mut talk = thread_on(&profiles, Some("work"));
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.83, now + 3 * 3600)));
    let kept = limits::read_claude(&profiles.dir("work"), now).expect("what the adapter told is kept in the account's own folder");
    let hours = kept.five_hour.expect("the hours");
    assert!((hours.used - 83.0).abs() < 0.01 && hours.resets_at == now + 3 * 3600, "{hours:?}");
    assert_eq!(limits::read_claude(&profiles.dir("team"), now), None, "the other account was told nothing");
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (Some(83), None), "the list of accounts has it: a bar for the one that was told, none for the other");
}

#[test]
fn a_thread_that_runs_on_no_account_keeps_nothing_in_any_of_them_and_the_chip_still_has_what_it_was_told() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-none");
    let usage = limits::usage_dir_in(&crate::thread_usage::state_dir().expect("the test folder"));
    let profiles = Accounts::new("account-limits-none");
    let mut talk = thread_on(&profiles, None);
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.83, now + 3600)));
    for name in ["work", "team"] {
        assert_eq!(limits::read_claude(&profiles.dir(name), now), None, "{name}");
        assert!(!profiles.dir(name).join("claude-limits.json").exists(), "{name}: no file was made");
    }
    assert!(limits::read_claude(&usage, now).is_some(), "what the chip reads was kept as it always was");
}

#[test]
fn what_a_session_that_is_loaded_tells_again_is_the_past_and_is_kept_in_no_account() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-replay");
    let profiles = Accounts::new("account-limits-replay");
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..claude() });
    talk.engine.watch_account(profiles.base.clone(), Product::Claude, Some(profiles.dir("work")));
    up_with(&mut talk, json!({"loadSession": true}));
    let now = limits::now();
    in_session(&mut talk, "sess-9", usage_with(five_hour_rate(0.9, now + 3600)));
    assert_eq!(limits::read_claude(&profiles.dir("work"), now), None, "the figure of an old turn is not what the account has used now");
}
