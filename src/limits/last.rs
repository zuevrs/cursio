//! What the agents that are asked told in the last run, kept for the first look of the next one (`limits-last.json`, in the `usage` folder, beside the file of Claude Code's status line).
//!
//! The window asks Codex, Antigravity, Cursor Agent, Grok and omp how much of their plans is used, and what one of them said lived in the memory of the run (`codex_ask`, `usage_ask`, ...): when the program
//! ended, so did the line of the list with its numbers, and it stayed away until the agent was asked again, which takes seconds for some and a press for Cursor Agent. What is kept here is only what each told
//! and when, in the shape of Claude Code's own file with the month beside the two windows. The feed starts from it (`limits::seed`), so a line stands at the first look with the age of its numbers, quietly
//! (`Said::old`); the first read and the first answer of each agent put what is new in its place (`limits::poll`), and a window that has reset since is never shown (`Limits::live`). Claude Code needs none
//! of this, its file is the file (`read_claude_for`). It is one small write (`atomic_file`), made when the numbers differ from what the file says and not otherwise.
//!
//! WHOSE. Each entry says the login it was told on (`login`: the name of the profile, or the person's own), and a run that is on another login does not take it: a plan that two logins share says the
//! same words for both, and the numbers of the one that was left must not stand under the other's name. What was kept before logins were named has no such word, and is the person's own login's. Nothing
//! but that name is kept of an account.

use super::login::{self, Logins};
use super::{Limits, Shown, Window, at_hand, percent, seconds};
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
    Limits { five_hour: window("five_hour"), week: window("seven_day"), month: window("month"), seen_at, plan }.live(now)
}

/// The text that keeps what `shown` says of the agents that are asked, each with the login it is of (`logins`). Nothing where none of them has told.
pub(super) fn text_of(shown: &Shown, logins: &Logins) -> Option<String> {
    let kept: Map<String, Value> = asked()
        .filter_map(|teller| {
            let name = teller.product.name();
            Some((teller.product.key().to_string(), entry(shown.of(name)?, logins.of(name))))
        })
        .collect();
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

/// Keeps what `shown` says of the agents that are asked, in the folder `usage`: one small write, made only where the file says something else, and none where no agent has told.
pub(super) fn keep(usage: &Path, shown: &Shown, logins: &Logins) -> std::io::Result<()> {
    let Some(text) = text_of(shown, logins) else { return Ok(()) };
    let target = usage.join(FILE);
    if std::fs::read_to_string(&target).is_ok_and(|kept| kept == text) {
        return Ok(());
    }
    std::fs::create_dir_all(usage)?;
    super::write_private(&target, &text)
}
