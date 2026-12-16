//! What Claude Code tells of its allowance is kept in the folder of the account the Thread runs on, as well as where the chip reads it (b2756, the Accounts page).
//!
//! The engine already keeps what the adapter says after a turn (`_meta["_claude/rateLimit"]`) in the file that the chip over the field reads (`claude_rate_limit.rs`). That file is the
//! person's own, one for all the accounts: it says how the account in use stands and nothing of the others. `accounts::list_in` reads the windows of an account from the account's own
//! folder (`claude-limits.json` in it), so a Thread that runs on an account keeps what it is told there too, and the page of the accounts has a bar for each account that a Thread has
//! run on. A Thread on no account, and a session that is loaded (what it tells again is the past), keep nothing in any account. Never a real agent, and never the person's own accounts.
//!
//! The file that the chip reads holds the reading of ONE login and says whose it is (`limits::save_claude_on`). The login is the one that the Thread's process was begun with (`Engine::keep_allowance`),
//! which is not always the one that the store says is in use: the person moves that, and the process goes on with its own until a turn begins it again.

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
    usage_of_model("claude-sonnet-4-5", rate)
}

/// The same, for a model that the test names: two accounts can run the one model, and tell it in the same words.
fn usage_of_model(model: &str, rate: Value) -> Value {
    json!({"sessionUpdate": "usage_update", "used": 31_000, "size": 200_000, "_meta": {"model": model, "_claude/rateLimit": rate}})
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

// ---- whose reading it is

/// The folder of the file that the chip reads, in the data folder that the test made (`use_test_dir`).
fn usage_folder() -> PathBuf {
    limits::usage_dir_in(&crate::thread_usage::state_dir().expect("the test folder"))
}

/// What the chip reads of the 5 hours, as a whole percent, and whose the file says it is.
fn chip_says(now: i64) -> Option<(u8, Option<String>)> {
    let (told, whose) = limits::read_claude_of(&usage_folder(), now)?;
    Some((told.five_hour?.used.round() as u8, whose))
}

fn login(name: &str) -> Option<String> {
    Some(name.to_string())
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The agent that was begun again answers what is asked of each connection: `initialize`, and a session of its own (`account_restart.rs` does the same).
fn comes_up(talk: &mut Talk, session: &str) {
    assert_eq!(talk.sent.last().unwrap()["method"], "initialize", "the new connection is greeted first");
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }}));
    assert_eq!(talk.sent.last().unwrap()["method"], "session/new");
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": session}}));
}

#[test]
fn a_thread_keeps_what_it_is_told_as_the_reading_of_the_account_its_process_began_with_and_not_of_the_one_in_use_now() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-names");
    let profiles = Accounts::new("account-limits-names");
    // `work` is in use. The process of this Thread was begun on `team` (the person moved the account after it began), and it goes on with `team` until a turn begins it again.
    let mut talk = thread_on(&profiles, Some("team"));
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.4, now + 3600)));
    assert_eq!(chip_says(now), Some((40, login("team"))), "the file says whose it is: the one that told, and not the one in use");
    assert_eq!((profiles.five_hours_of("team"), profiles.five_hours_of("work")), (Some(40), None), "and the folder that has it is the same one");
}

#[test]
fn a_thread_that_began_on_no_account_keeps_its_reading_as_the_own_logins_whatever_account_is_in_use_now() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-login");
    let profiles = Accounts::new("account-limits-login");
    let mut talk = thread_on(&profiles, None);
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.3, now + 3600)));
    assert_eq!(chip_says(now), Some((30, login(limits::OWN_LOGIN))), "no account was in use when it began: it is the own login's, not `work`'s");
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (None, None), "no account has a figure that it did not tell");
}

#[test]
fn a_thread_that_is_not_looked_at_cannot_name_a_login_and_leaves_a_file_that_names_one_alone() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-unnamed");
    let profiles = Accounts::new("account-limits-unnamed");
    // The person set the account of this one in the environment of their own: nothing watches it, and nothing says whose its reading is.
    let mut unnamed = Talk::new(claude());
    unnamed.up();
    unnamed.heard();
    let now = limits::now();
    unnamed.update(usage_with(five_hour_rate(0.2, now + 3600)));
    assert_eq!(chip_says(now), Some((20, None)), "kept, as it was before accounts were told apart: with no name");
    // The Thread of `work` tells the same window: the file is `work`'s from then on, and takes up the 5 hours that it had.
    let mut on_work = thread_on(&profiles, Some("work"));
    on_work.update(usage_with(five_hour_rate(0.5, now + 3600)));
    assert_eq!(chip_says(now), Some((50, login("work"))));
    // What the one that cannot say tells now may be any login's: it is not put in the windows of `work`.
    unnamed.update(usage_with(five_hour_rate(0.9, now + 3600)));
    assert_eq!(chip_says(now), Some((50, login("work"))), "the 90 is not `work`'s");
    assert_eq!(profiles.five_hours_of("work"), Some(50), "and no account's folder has it");
}

#[test]
fn two_threads_on_two_accounts_that_run_the_same_model_keep_each_its_own_reading() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-two");
    let profiles = Accounts::new("account-limits-two");
    let (mut on_work, mut on_team) = (thread_on(&profiles, Some("work")), thread_on(&profiles, Some("team")));
    let now = limits::now();
    let resets = now + 3600;
    // The same model, in the same words, and the same window of the same hour: two people's plans, and two figures.
    on_work.update(usage_of_model("claude-opus-4-1", five_hour_rate(0.83, resets)));
    on_team.update(usage_of_model("claude-opus-4-1", five_hour_rate(0.12, resets)));
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (Some(83), Some(12)), "each account's folder has what its own Thread was told");
    // The chip has the account that told last, with its own figure: the merge of one account's window (the greater of two) is not made between two accounts.
    assert_eq!(chip_says(now), Some((12, login("team"))));
    on_work.update(usage_of_model("claude-opus-4-1", five_hour_rate(0.84, resets)));
    assert_eq!(chip_says(now), Some((84, login("work"))), "and back again");
    assert_eq!(profiles.five_hours_of("team"), Some(12), "the account that did not tell keeps what it had");
}

#[test]
fn what_the_process_that_is_left_still_says_is_kept_as_nobodys_while_the_agent_is_begun_again_and_what_was_kept_stays() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-stale");
    let profiles = Accounts::new("account-limits-stale");
    let mut talk = thread_on(&profiles, Some("work"));
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.4, now + 3600)));
    assert_eq!(chip_says(now), Some((40, login("work"))));
    // The person moves the account, and the next words begin the agent again: for a while there is no process that is this Thread's, and no session.
    accounts::use_profile_in(&profiles.base, Product::Claude, "team", NOW).unwrap();
    say(&mut talk, "go on");
    assert_eq!(talk.restarts, 1, "the agent is asked to begin again");
    // What the old process says before the new one is up is its own: it is dropped, and the file is as it was.
    talk.update(usage_with(five_hour_rate(0.9, now + 3600)));
    assert_eq!(chip_says(now), Some((40, login("work"))));
    // The new one is begun, and the engine reads the account that it began with as `team`: a late line of the old one would now be named for `team`, and it is `work`'s.
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("team")))));
    talk.update(usage_with(five_hour_rate(0.95, now + 3600)));
    assert_eq!(chip_says(now), Some((40, login("work"))), "neither the 90 nor the 95 is kept, under a name or under none");
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (Some(40), None));
    // The new session is up: a line that the old session says after it is another session's, and is dropped as any is.
    comes_up(&mut talk, "s2");
    talk.update(usage_with(five_hour_rate(0.97, now + 3600)));
    assert_eq!(chip_says(now), Some((40, login("work"))));
    // What the new process tells is `team`'s, and is kept so.
    in_session(&mut talk, "s2", usage_with(five_hour_rate(0.05, now + 3600)));
    assert_eq!(chip_says(now), Some((5, login("team"))));
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (Some(40), Some(5)), "each account has its own");
}

#[test]
fn the_own_logins_reading_is_not_lost_to_a_late_reply_when_the_thread_goes_over_to_an_account() {
    let _guard = crate::thread_usage::use_test_dir("account-limits-default");
    let profiles = Accounts::new("account-limits-default");
    // The Thread was begun on no account; `work` is in use now, so the next words begin it again on `work`.
    let mut talk = thread_on(&profiles, None);
    let now = limits::now();
    talk.update(usage_with(five_hour_rate(0.3, now + 3600)));
    assert_eq!(chip_says(now), Some((30, login(limits::OWN_LOGIN))));
    say(&mut talk, "go on");
    assert_eq!(talk.restarts, 1);
    // A late reply of the own login's process, before and after the new process is begun on `work`: neither is `work`'s, and neither takes the place of what the own login told.
    talk.update(usage_with(five_hour_rate(0.8, now + 3600)));
    talk.ev(Ev::Restarted(Ok(Some(profiles.dir("work")))));
    talk.update(usage_with(five_hour_rate(0.85, now + 3600)));
    assert_eq!(chip_says(now), Some((30, login(limits::OWN_LOGIN))), "the reading that was valid is the one that stays");
    assert_eq!((profiles.five_hours_of("work"), profiles.five_hours_of("team")), (None, None), "and no account has a figure that the own login told");
    // The session of `work` is up, and what it tells is `work`'s.
    comes_up(&mut talk, "s2");
    in_session(&mut talk, "s2", usage_with(five_hour_rate(0.06, now + 3600)));
    assert_eq!(chip_says(now), Some((6, login("work"))));
}
