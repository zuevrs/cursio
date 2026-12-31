//! What the agents that are asked told in the last run, kept for the first look of the next one (`limits-last.json`, in the `usage` folder, beside the file of Claude Code's status line).
//!
//! The window asks Codex, Antigravity, Cursor Agent, Grok and omp how much of their plans is used, and what one of them said lived in the memory of the run (`codex_ask`, `usage_ask`, ...): when the program
//! ended, so did the line of the list with its numbers, and it stayed away until the agent was asked again, which takes seconds for some and a press for Cursor Agent. What is kept here is only what each told
//! and when, in the shape of Claude Code's own file with the month beside the two windows. The feed starts from it (`limits::seed`), so a line stands at the first look with the age of its numbers, quietly
//! (`Said::old`); the first read and the first answer of each agent put what is new in its place (`limits::poll`), and a window that has reset since is never shown (`Limits::live`). Claude Code needs none
//! of this, its file is the file (`read_claude_for`). It is one small write (`atomic_file`), made when the numbers differ from what the file says and not otherwise.
//!
//! SEVERAL WINDOWS. A second window of the same data folder (a trial build beside the one in use) keeps this file as well, and a window that was in the back has what it told some time ago. So the file is read
//! again at the moment of the write, and an agent that is in it stays as it is when it was told later on the same login (`keep`); what only the other window has of the agents, and any word that a newer
//! build wrote and this one does not know, stays too. Numbers of a login that moved while the read went on are not kept at all (`unmoved`). Two windows that write in the very same instant can still lose
//! one reading: the next look of the window that has it keeps it again.
//!
//! WHOSE. Each entry says the login it was told on (`login`: the name of the profile, or the person's own), and a run that is on another login does not take it: a plan that two logins share says the
//! same words for both, and the numbers of the one that was left must not stand under the other's name. What was kept before logins were named has no such word, and is the person's own login's. Nothing
//! but that name is kept of an account.

use super::fresh::told_when;
use super::login::{self, Logins};
use super::antigravity_ask::Pool;
use super::{Limits, PoolLimits, Shown, Window, at_hand, percent, seconds};
use serde_json::{Map, Value, json};
use std::path::Path;

/// The file, in the `usage` folder.
const FILE: &str = "limits-last.json";

/// How long the name of a plan may be: what is kept is a word of the agent's (`pro`, `plus`), and a file that holds more is not read for it.
const PLAN: usize = 24;

/// The agents whose numbers are kept here: every one that is asked. Claude Code is not one of them.
fn asked() -> impl Iterator<Item = &'static at_hand::Teller> {
    at_hand::TELLERS.iter().filter(|teller| teller.tells != at_hand::Tells::OnItsOwn)
}

/// The numbers of one agent as they are kept: when they were told and each window, under the names of Claude Code's file and `month` beside them (Codex on Free and Go), and the login they were told on.
fn entry(told: &Limits, login: Option<&str>) -> Value {
    let mut rates = Map::new();
    for (key, window) in [("five_hour", told.five_hour), ("seven_day", told.week), ("month", told.month)] {
        if let Some(window) = window {
            rates.insert(key.to_string(), json!({ "used_percentage": window.used, "resets_at": window.resets_at }));
        }
    }
    let mut entry = json!({ "seen_at": told.seen_at, "rate_limits": rates });
    if !told.pools.is_empty() {
        entry["pools"] = json!(told.pools);
    }
    if let Some(plan) = &told.plan {
        entry["plan"] = json!(plan);
    }
    if let Some(login) = login {
        entry["login"] = json!(login);
    }
    entry
}

/// What was kept of one agent, with what has reset by `now` left out. Nothing where it was not kept when it was told (what has no age cannot be shown as old), where it was told on another login than
/// `in_use` (`login::belongs`), or where no window of it is left.
fn told_of(one: &Value, now: i64, in_use: Option<&str>) -> Option<Limits> {
    if !login::belongs(one.get("login").and_then(Value::as_str), in_use) {
        return None;
    }
    let rates = one.get("rate_limits")?.as_object()?;
    let window = |key: &str| -> Option<Window> {
        let window = rates.get(key)?;
        Some(Window { used: percent(window.get("used_percentage"))?, resets_at: seconds(window.get("resets_at"))? })
    };
    let seen_at = one.get("seen_at").and_then(Value::as_i64).filter(|at| *at > 0)?;
    let plan = one.get("plan").and_then(Value::as_str).filter(|plan| plan.chars().count() <= PLAN).map(str::to_string);
    let pools = one.get("pools").and_then(Value::as_array).map(|groups| {
        // Keep only known labels and apply the same clock and percentage bounds as the summary.
        [Pool::Gemini, Pool::Other].into_iter().filter_map(|pool| {
            let group = groups.iter().find(|group| group.get("name").and_then(Value::as_str) == Some(pool.name()))?;
            let part = |key: &str| {
                let part = group.get(key)?;
                Some(Window { used: percent(part.get("used"))?, resets_at: seconds(part.get("resets_at"))? })
            };
            Some(PoolLimits { name: pool.name().into(), five_hour: part("five_hour"), week: part("week"), month: part("month") })
        }).collect()
    }).unwrap_or_default();
    Limits { five_hour: window("five_hour"), week: window("seven_day"), month: window("month"), seen_at, plan, pools }.live(now)
}

/// What `shown` says of each agent that is asked and has told: the word of its entry, the numbers, and the login they are of (`logins`).
fn told_by<'a>(shown: &'a Shown, logins: &'a Logins) -> impl Iterator<Item = (&'static str, &'a Limits, Option<&'a str>)> {
    asked().filter_map(move |teller| {
        let name = teller.product.name();
        Some((teller.product.key(), shown.of(name)?, logins.of(name)))
    })
}

/// The text that keeps what `shown` says of the agents that are asked, each with the login it is of (`logins`), as a file that nothing else has put anything in. Nothing where none of them has told.
#[cfg(any(test, test_support))]
pub(super) fn text_of(shown: &Shown, logins: &Logins) -> Option<String> {
    let kept: Map<String, Value> = told_by(shown, logins).map(|(key, told, login)| (key.to_string(), entry(told, login))).collect();
    if kept.is_empty() {
        return None;
    }
    let mut text = Value::Object(kept).to_string();
    text.push('\n');
    Some(text)
}

/// What a text kept, at `now`: the numbers of each agent in it that is asked and was told on the login that agent is on (`logins`), in the slots of a `Shown`. A text that cannot be read, or is not of
/// this shape, is no memory.
pub(super) fn read_text(text: &str, now: i64, logins: &Logins) -> Shown {
    let mut shown = Shown::default();
    let Ok(Value::Object(kept)) = serde_json::from_str::<Value>(text) else { return shown };
    for teller in asked() {
        if let Some(told) = kept.get(teller.product.key()).and_then(|one| told_of(one, now, logins.of(teller.product.name()))) {
            shown.put(teller.product.name(), told);
        }
    }
    shown
}

/// What the last run kept, in the folder `usage`, at `now`, of the logins that are in use.
pub(super) fn kept(usage: &Path, now: i64, logins: &Logins) -> Shown {
    read_text(&std::fs::read_to_string(usage.join(FILE)).unwrap_or_default(), now, logins)
}

/// Whether the entry that the file has of an agent stays in the place of `told`, which this window has of it (on `login`): it is of the same login, it can still be read (`told_of`: it has an age and a window
/// that has not reset), and it was told later (`told_when`), or `told` has no window left to tell with. What is of another login is no one's to read under this one (`login::belongs`), and what was told in
/// the same second is taken from the one that writes last.
fn stays(on_disk: &Value, told: &Limits, login: Option<&str>, now: i64) -> bool {
    if !login::belongs(on_disk.get("login").and_then(Value::as_str), login) {
        return false;
    }
    // An empty rate_limits object records an idle answer. It has no bars to
    // restore at startup, but still takes precedence over an older writer.
    if on_disk.get("rate_limits").and_then(Value::as_object).is_some_and(Map::is_empty) {
        let seen = on_disk.get("seen_at").and_then(Value::as_i64).unwrap_or_default();
        return told_when(seen, now) > told_when(told.seen_at, now);
    }
    let Some(there) = told_of(on_disk, now, None) else { return false };
    (told.has_a_window() && told.live(now).is_none()) || told_when(there.seen_at, now) > told_when(told.seen_at, now)
}

/// What `shown` says of the agents whose login is the same in `then` (the logins that the read of it began with) and in `now` (the logins as the store of accounts says at the moment of the write). A login
/// that moved meanwhile (an account was switched in another window while this one was reading) left numbers that no one reads under the new login, and they are not to take the place of what it told.
pub(super) fn unmoved(shown: &Shown, then: &Logins, now: &Logins) -> Shown {
    let mut kept = Shown::default();
    for teller in asked() {
        let name = teller.product.name();
        if let Some(told) = shown.of(name).filter(|_| then.of(name) == now.of(name)) {
            kept.put(name, told.clone());
        }
    }
    kept
}

/// Keeps what `shown` says of the agents that are asked, in the folder `usage`, as of the time `now`: the file is read at the moment of the write and put right (`stays`), so that what another window kept of an
/// agent that was told later stays, and so do the agents that this window has not told and the words that this build does not know. One small write, made only where that is not what the file says, and none
/// where no agent has told.
pub(super) fn keep_at(usage: &Path, shown: &Shown, logins: &Logins, now: i64) -> std::io::Result<()> {
    let _turn = super::writing();
    keep_unlocked(usage, shown, logins, now)
}

/// `keep_at` with no turn taken (`limits::writing`): for a test that stands for another program of the computer writing in the middle of it.
pub(super) fn keep_unlocked(usage: &Path, shown: &Shown, logins: &Logins, now: i64) -> std::io::Result<()> {
    let told: Vec<_> = told_by(shown, logins).collect();
    if told.is_empty() {
        return Ok(());
    }
    let target = usage.join(FILE);
    let before = std::fs::read_to_string(&target).ok();
    let mut kept = match before.as_deref().map(serde_json::from_str::<Value>) {
        Some(Ok(Value::Object(kept))) => kept,
        _ => Map::new(),
    };
    for (key, limits, login) in told {
        if !kept.get(key).is_some_and(|there| stays(there, limits, login, now)) {
            kept.insert(key.to_string(), entry(limits, login));
        }
    }
    let mut text = Value::Object(kept).to_string();
    text.push('\n');
    if before.as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    #[cfg(any(test, test_support))]
    super::in_the_gap();
    std::fs::create_dir_all(usage)?;
    super::write_private(&target, &text)
}

/// `keep_at` for now, by the clock of the window.
pub(super) fn keep(usage: &Path, shown: &Shown, logins: &Logins) -> std::io::Result<()> {
    keep_at(usage, shown, logins, super::now())
}
