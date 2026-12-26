//! Named account profiles per coding agent (`Claude Code`, `Codex`, `Cursor Agent`, `OpenCode`, `omp`, `pi`).
//!
//! Each profile has its own config and credential directory under `~/.config/cursio/accounts/<product>/<profile>/`,
//! mapped to the agent's environment variable override (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `CURSOR_CONFIG_DIR`,
//! `OPENCODE_CONFIG_DIR`, and `PI_CODING_AGENT_DIR` for omp and for pi, the agent that omp is a fork of). Per-profile rate-limit and quota state (`ok`, `warning`,
//! `exhausted { reset_at }`) is tracked from `limits` windows and agent error messages so Cursio and scripts can
//! switch to the next available profile when one hits a quota wall.

use crate::control::Args;
use crate::limits::{self, Limits, Window};
use crate::os_fs::names_a_device;
use crate::sessions::Product;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// Limits that Claude words as a clock and a zone (`resets 6:20pm (Asia/Calcutta)`), read as the instant they mean.
pub(crate) mod reset_clock;

// Where each account of an agent stands in the order the rotation tries them, for the Accounts page (b2756): only the window has a page to say it on.
pub(crate) mod standing;

// Whether a folder is in a project that has an account of its own, as the window reads it: from memory.
mod kept_belongs;

// The order a person puts the accounts of an agent in, which the rotation takes them in.
pub(crate) mod order;

// Which account the rotation moves to from the one in use, and which it passes by and why: one answer for the rotation, `Switch account` and the Accounts page.
pub(crate) mod tried;

const STATE_FILE: &str = "accounts.json";

/// The agents that the store lists: the Accounts page (where each account has `Sign in again` and `Sign out`), the chips of the Sessions list, the report and `cursio account list` read these six.
/// Gemini CLI has a variable that names its folder too (`env_var`), so `add_in` takes it where it is named, but it is not listed here. pi is, last, after omp, whose fork it is and whose variable it
/// shares: its sessions are read in the folder of the account in use as omp's are (`sessions::Homes`), so a Thread that runs on a second pi account is found in the Sessions list.
pub const PRODUCTS: [Product; 6] = [
    Product::Claude,
    Product::Codex,
    Product::Cursor,
    Product::OpenCode,
    Product::Omp,
    Product::Pi,
];

const USAGE: &str = "\
usage: cursio account [list|add|use|status|rotate|auto-rotate] [AGENT] [PROFILE] [--json]
       cursio account list [AGENT] [--json]
       cursio account add <AGENT> <PROFILE> [--json]
       cursio account use <AGENT> <PROFILE> [--json]
       cursio account status [AGENT] [PROFILE] [--json]
       cursio account rotate <AGENT> [PROFILE] [--json]
       cursio account auto-rotate [on|off|status] [AGENT]
           named account profiles for Claude Code, Codex, Cursor Agent, OpenCode, omp and pi
           list         list profiles and which one is active (all agents, or one)
           add          create ~/.config/cursio/accounts/<agent>/<profile>/
           use          switch the active profile for <agent> to <profile>
           status       show rate-limit / quota status (ok, warning, exhausted) per profile
           rotate       mark <profile> (the active one without it) as at its limit, and switch to the next ready one
           auto-rotate  switch by itself when an agent runs into a limit: on or off for every agent or the one named,
                        status says which
           --json       print machine-readable JSON
           --machine NAME  on another computer
";

/// What `cursio account help` says on this system. `USAGE` is what a Mac and a Linux read, with the folder of Cursio's settings as they have it; a PC has it in
/// `%APPDATA%\cursio` (`os_paths::config_dir`), with the separator of Windows, as the help of the program says it (`win_help`). The system is a value, so that a test reads both.
pub(crate) fn usage_on(windows: bool) -> String {
    if windows {
        USAGE.replace("~/.config/cursio/accounts/<agent>/<profile>/", r"%APPDATA%\cursio\accounts\<agent>\<profile>\")
    } else {
        USAGE.to_string()
    }
}

/// How a profile stands against its rate limits or quota.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum QuotaStatus {
    #[default]
    Ok,
    Warning,
    Exhausted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reset_at: Option<i64>,
    },
}

/// How long a profile that is exhausted with no time of reset is kept out of the rotation: six hours. Some limits are worded with no time
/// at all (`You've hit your limit`), `effective` lets back in only a status that has a time, and nothing else would, so the rotation
/// would pass such a profile by for good. Six hours is the five-hour window and an hour over it, room for a reset that came late; a
/// longer window, the week's, says its own time where it can. If the limit has not lifted when the ceiling comes, the profile's next
/// turn meets it again and stores it again, which costs one failed turn and not an account that is never tried.
pub const EXHAUSTED_CEILING: i64 = 6 * 60 * 60;

impl QuotaStatus {
    /// The short word for the status: `"ok"`, `"warning"`, or `"exhausted"`.
    pub fn word(self) -> &'static str {
        match self {
            QuotaStatus::Ok => "ok",
            QuotaStatus::Warning => "warning",
            QuotaStatus::Exhausted { .. } => "exhausted",
        }
    }

    /// When an exhausted quota resets (unix epoch seconds), if known.
    pub fn reset_at(self) -> Option<i64> {
        match self {
            QuotaStatus::Exhausted { reset_at } => reset_at,
            QuotaStatus::Ok | QuotaStatus::Warning => None,
        }
    }

    /// The status at `now`: an exhausted window whose `reset_at` has passed is `Ok` again.
    pub fn effective(self, now: i64) -> QuotaStatus {
        match self {
            QuotaStatus::Exhausted { reset_at: Some(at) } if now >= at => QuotaStatus::Ok,
            other => other,
        }
    }

    /// `effective`, and an exhausted status that has no time of reset is `Ok` again `EXHAUSTED_CEILING` seconds after `stored_at`, when it
    /// was stored. Where nothing says when, there is nothing to count from and it is let back in at once: a profile that the rotation
    /// passes by for good is the worse mistake.
    pub fn effective_since(self, stored_at: Option<i64>, now: i64) -> QuotaStatus {
        match self.effective(now) {
            QuotaStatus::Exhausted { reset_at: None } if stored_at.is_none_or(|at| now >= at.saturating_add(EXHAUSTED_CEILING)) => QuotaStatus::Ok,
            other => other,
        }
    }

    /// Whether the profile is exhausted at `now`.
    pub fn is_exhausted(self, now: i64) -> bool {
        matches!(self.effective(now), QuotaStatus::Exhausted { .. })
    }

    /// Derives quota status from 5-hour and weekly usage windows at `now`.
    /// Windows that have already passed their `resets_at` timestamp are ignored.
    pub fn from_limits(limits: &Limits, now: i64) -> QuotaStatus {
        let Some(live) = limits.live(now) else {
            return QuotaStatus::Ok;
        };
        let five = live.five_hour;
        let week = live.long();
        let exhausted_reset = match (five.filter(|w| w.used >= 100.0), week.filter(|w| w.used >= 100.0)) {
            (Some(a), Some(b)) => Some(Some(a.resets_at.max(b.resets_at))),
            (Some(w), None) | (None, Some(w)) => Some(Some(w.resets_at)),
            (None, None) => None,
        };
        if let Some(reset_at) = exhausted_reset {
            return QuotaStatus::Exhausted { reset_at };
        }
        if five.is_some_and(|w| w.used >= 80.0) || week.is_some_and(|w| w.used >= 80.0) {
            return QuotaStatus::Warning;
        }
        QuotaStatus::Ok
    }

    /// Infers a quota / rate-limit status change from an agent error or status message.
    pub fn from_error_message(message: &str, now: i64) -> Option<QuotaStatus> {
        // A limit of one model (`You've hit your Opus limit`) is not the account's: the other models of it work, and it is not written off for all of them.
        if model_limit_of(message).is_some() {
            return None;
        }
        if is_rate_limit_error(message) {
            return Some(QuotaStatus::Exhausted { reset_at: parse_reset_at(message, now) });
        }
        let lower = message.to_ascii_lowercase();
        if is_quota_warning(&lower) {
            return Some(QuotaStatus::Warning);
        }
        None
    }
}

/// Pure classifier that detects rate-limit and quota-exhaustion error messages across coding agents:
/// Claude (`rate_limit_error`, `exceeded your current quota`, `5-hour limit`, `429`),
/// Codex (`insufficient_quota`, `rate limit reached`, `usage limit`),
/// Cursor (`resource_exhausted`, `fast requests limit`), and
/// Gemini (`RESOURCE_EXHAUSTED`, `quota_exceeded`, `rateLimitExceeded`).
pub fn is_rate_limit_error(text: &str) -> bool {
    if login_failure::expired(text) {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    if lower.trim().is_empty() || is_quota_warning(&lower) {
        return false;
    }
    lower.contains("rate limit")
        || lower.contains("rate-limit")
        || lower.contains("rate_limit")
        || lower.contains("ratelimit")
        || lower.contains("too many requests")
        || lower.contains("exceeded your current quota")
        || lower.contains("quota exceeded")
        || lower.contains("quota_exceeded")
        || lower.contains("insufficient_quota")
        || lower.contains("insufficient quota")
        || lower.contains("resource_exhausted")
        || lower.contains("resource exhausted")
        || lower.contains("fast requests limit")
        || lower.contains("fast request limit")
        || lower.contains("5-hour limit")
        || lower.contains("five-hour limit")
        || lower.contains("weekly limit")
        || lower.contains("usage limit")
        || lower.contains("usage_limit")
        || lower.contains("plan limit")
        || lower.contains("limit reached")
        || lower.contains("hit your limit")
        || says_limit_hit(&lower)
        || lower.contains("out of credits")
        || lower.contains("credit balance is too low")
        || lower.contains("exhausted")
        || has_status_429(&lower)
}

fn is_quota_warning(lower: &str) -> bool {
    let hard_error = lower.contains("rate_limit_error")
        || lower.contains("insufficient_quota")
        || lower.contains("resource_exhausted")
        || lower.contains("quota_exceeded")
        || lower.contains("ratelimitexceeded")
        || lower.contains("exceeded your current quota")
        || lower.contains("too many requests")
        || lower.contains("limit reached")
        || lower.contains("hit your limit")
        || says_limit_hit(lower)
        || lower.contains("out of credits")
        || has_status_429(lower);
    if hard_error {
        return false;
    }
    (lower.contains("approaching") && (lower.contains("limit") || lower.contains("quota")))
        || (lower.contains("warning") && (lower.contains("limit") || lower.contains("quota") || lower.contains("credit")))
        || lower.contains("low credits")
}

pub(crate) mod login_failure;

/// Whether the words say that the plan's own allowance is used up, as Claude words it (one model's is told from the account's by `model_limit_of`): `You've hit your Opus limit`, `You've reached your
/// spend limit`, `You're out of extra usage`, `Your org is out of usage`, a `seat type` or a `usage allocation` that does not allow the call, a
/// model that `requires usage credits`, an organization whose `prepaid balance is insufficient` and an account that `has no available quota`.
/// `hit your` and `reached your` count only with `limit` in the same sentence (`you've hit your stride` is no limit), and the apostrophe of
/// `you've` is not looked at, so the straight and the curly one are the same. The warning words (`approaching your limit`) are not here, and
/// this is in the hard-error list of `is_quota_warning` too, so that a `warning` beside these words does not turn them back into a warning.
fn says_limit_hit(lower: &str) -> bool {
    const WORDS: [&str; 7] = [
        "out of extra usage",
        "out of usage",
        "seat type",
        "usage allocation",
        "requires usage credits",
        "prepaid balance is insufficient",
        "has no available quota",
    ];
    WORDS.iter().any(|words| lower.contains(words))
        || sentences(lower).any(|said| (said.contains("hit your") || said.contains("reached your")) && said.contains("limit"))
}

/// The sentences of a text: it is cut after a full stop, `!` or `?` that a space or the end follows, and at a line break. A dot inside a word or a
/// number (`Opus 4.1`) does not end one.
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let bytes = rest.as_bytes();
        let end = (0..bytes.len()).find(|&at| match bytes[at] {
            b'\n' => true,
            b'.' | b'!' | b'?' => bytes.get(at + 1).is_none_or(u8::is_ascii_whitespace),
            _ => false,
        });
        let (sentence, after) = rest.split_at(end.map_or(rest.len(), |at| at + 1));
        rest = after;
        Some(sentence)
    })
}

/// The families of the models that Claude names in the words of a limit that is one model's (`You've hit your Opus limit`). Any other name between `your` and `limit` is a kind of limit of the account
/// (`spend`, `usage`, `weekly`, `session`), which is no model.
const LIMITED_MODELS: [&str; 5] = ["opus", "sonnet", "haiku", "fable", "mythos"];

/// The model that a limit is of, as its words name it (`Opus`, `Opus 4.1`), where that is the only limit in them: `You've hit your Opus limit · resets 6:20pm` is, and so are the same words in the
/// body of a `429`, and so is a refusal that carries the adapter's kind for the week of one model (`seven_day_opus`). The account is not out: its other models work. None for every other limit
/// (`You've hit your limit`, `your spend limit`, a rate limit), and for words that name a model in one sentence and say another limit in the next: that is the account's, and it is taken as
/// it always was.
pub fn model_limit_of(text: &str) -> Option<String> {
    // The kind that the adapter gives the week of one model (`rateLimitType` `seven_day_opus`) names it where the words do not, whatever else the same body calls the refusal (`rate_limit`).
    let week_of = text
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .find_map(|word| crate::limits::model_of_rate_limit_type(&word.to_ascii_lowercase()));
    if let Some(model) = week_of {
        return is_rate_limit_error(text).then(|| model.to_string());
    }
    let mut model = None;
    for said in sentences(text) {
        match model_of_sentence(said) {
            Some(name) => {
                model.get_or_insert(name);
            }
            None if is_rate_limit_error(said) => return None,
            None => {}
        }
    }
    model
}

/// The model that one sentence says a limit of (`hit your Opus limit`, `reached your Fable limit`), as it was written.
fn model_of_sentence(said: &str) -> Option<String> {
    let lower = said.to_ascii_lowercase();
    ["hit your ", "reached your "].iter().find_map(|lead| {
        let from = lower.find(lead)? + lead.len();
        let to = from + lower[from..].find(" limit")?;
        let name = said[from..to].trim();
        names_a_model(name).then(|| name.to_string())
    })
}

/// Whether the words between `your` and `limit` are a model: a family of Claude's and at most a version after it (`Opus`, `Opus 4.1`).
fn names_a_model(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    (1..=3).contains(&words.len())
        && words.first().is_some_and(|first| LIMITED_MODELS.contains(&first.to_ascii_lowercase().as_str()))
        && words.iter().all(|word| word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-')))
}

fn has_status_429(lower: &str) -> bool {
    lower.split(|ch: char| !ch.is_ascii_alphanumeric()).any(|word| word == "429")
        && (lower.trim() == "429"
            || lower.contains("http")
            || lower.contains("status")
            || lower.contains("error")
            || lower.contains("code")
            || lower.contains("limit")
            || lower.contains("quota")
            || lower.contains("retry")
            || lower.contains("too many")
            || lower.contains("claude")
            || lower.contains("codex")
            || lower.contains("cursor")
            || lower.contains("gemini"))
}

fn normalize_reset_timestamp(n: i64, now: i64) -> i64 {
    if n > 100_000_000_000 {
        n / 1000
    } else if n > 1_000_000_000 {
        n
    } else {
        now.saturating_add(n)
    }
}

/// Extracts a reset unix timestamp from JSON fields (`reset_at`, `resets_at`, `retry_after`), relative text (`in 2h`, `in 30m`) or, last, a
/// clock and the zone it is read in (`resets 6:20pm (Asia/Calcutta)`, `resets tomorrow 9am (Europe/Moscow)`, `resets Nov 14, 5am (Asia/Calcutta)`).
/// A clock that names no zone, or one that this computer has not got, is no time: nothing is guessed.
pub fn parse_reset_at(message: &str, now: i64) -> Option<i64> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(message)
        && let Some(at) = reset_from_json(&value, now)
    {
        return Some(at);
    }
    let lower = message.to_ascii_lowercase();
    for key in ["\"reset_at\"", "\"resets_at\"", "\"resetsat\"", "reset_at=", "resets_at="] {
        if let Some(pos) = lower.find(key) {
            let tail = &lower[pos + key.len()..];
            if let Some(num) = first_number(tail) {
                return Some(normalize_reset_timestamp(num, now));
            }
        }
    }
    for key in ["\"retry_after\"", "\"retry-after\"", "retry-after:", "retry_after:", "retry after "] {
        if let Some(pos) = lower.find(key) {
            let tail = &lower[pos + key.len()..];
            if let Some(secs) = first_number(tail) {
                return Some(now.saturating_add(secs));
            }
        }
    }
    if let Some(secs) = parse_relative_in(&lower) {
        return Some(now.saturating_add(secs));
    }
    reset_clock::clock_reset(message, &lower, now)
}

fn reset_from_json(value: &serde_json::Value, now: i64) -> Option<i64> {
    let obj = value.as_object()?;
    for key in ["reset_at", "resets_at", "resetsAt"] {
        if let Some(n) = obj.get(key).and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as i64))
        }) {
            return Some(normalize_reset_timestamp(n, now));
        }
    }
    for key in ["retry_after", "retryAfter"] {
        if let Some(n) = obj.get(key).and_then(|v| v.as_i64()) {
            return Some(now.saturating_add(n));
        }
    }
    for nested in ["error", "data", "details"] {
        if let Some(child) = obj.get(nested)
            && let Some(at) = reset_from_json(child, now)
        {
            return Some(at);
        }
    }
    None
}

fn first_number(text: &str) -> Option<i64> {
    let trimmed = text.trim_start_matches(|ch: char| ch.is_whitespace() || ch == ':' || ch == '=' || ch == '"');
    let digits: String = trimmed.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    (!digits.is_empty()).then(|| digits.parse::<i64>().ok()).flatten()
}

fn parse_relative_in(lower: &str) -> Option<i64> {
    for marker in ["try again in ", "resets in ", "reset in ", "retry in ", "available in "] {
        let mut rest = lower;
        while let Some(pos) = rest.find(marker) {
            let valid_start = pos == 0 || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric();
            let after_marker = &rest[pos + marker.len()..];
            rest = after_marker;
            if !valid_start {
                continue;
            }
            // Only the first three words are read (the amount, its unit and what may follow it): the rest of the text is not cut into words again for each marker, which took the square of a message of markers.
            let tokens: Vec<&str> = after_marker
                .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '.' | ';' | ')' | '('))
                .filter(|s| !s.is_empty())
                .take(3)
                .collect();
            let Some(&first) = tokens.first() else {
                continue;
            };
            if let Some(secs) = compact_duration(first) {
                if tokens.get(1).is_some_and(|&w| matches!(w, "window" | "windows" | "ago")) {
                    continue;
                }
                return Some(secs);
            }
            if let Ok(amount) = first.parse::<i64>()
                && let Some(&unit) = tokens.get(1)
            {
                if tokens.get(2).is_some_and(|&w| matches!(w, "window" | "windows" | "ago")) {
                    continue;
                }
                let mult = match unit {
                    "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
                    "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
                    "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
                    "d" | "day" | "days" => Some(86_400),
                    _ => None,
                };
                if let Some(mult) = mult {
                    return Some(amount.saturating_mul(mult));
                }
            }
        }
    }
    None
}

fn compact_duration(word: &str) -> Option<i64> {
    let digits: String = word.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let amount = digits.parse::<i64>().ok()?;
    let unit = &word[digits.len()..];
    match unit {
        "s" | "sec" | "secs" => Some(amount),
        "m" | "min" | "mins" => Some(amount.saturating_mul(60)),
        "h" | "hr" | "hrs" => Some(amount.saturating_mul(3600)),
        "d" => Some(amount.saturating_mul(86_400)),
        _ => None,
    }
}

/// Resolves an agent name or slug (`claude`, `claude-code`, `codex`, `cursor`, `cursor-agent`, `opencode`, `omp`, `pi`) to its `Product`.
pub fn product_named(word: &str) -> Option<Product> {
    let vendor = crate::vendors::by_key(word).or_else(|| crate::vendors::by_binary(word))?;
    Product::try_from(vendor).ok()
}

/// Infers the `Product` from a command vector and/or display name (`who`).
pub fn product_for_command(command: &[String], who: &str) -> Option<Product> {
    for raw in command.iter().map(String::as_str).chain(std::iter::once(who)) {
        let base = Path::new(raw.trim()).file_name().and_then(|s| s.to_str()).unwrap_or(raw.trim());
        if let Some(prod) = product_named(base) {
            return Some(prod);
        }
        for token in base.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-') {
            if let Some(prod) = product_named(token) {
                return Some(prod);
            }
        }
    }
    None
}

/// The canonical slug for `<product>` in `~/.config/cursio/accounts/<product>/<profile>/` and `account-switch-{product}`.
pub fn product_slug(product: Product) -> &'static str {
    product.spec().key
}

/// The environment variable that overrides the agent's config and credential directory.
pub fn env_var(product: Product) -> Option<&'static str> {
    product.spec().config_env_var
}

/// Where named account profiles live (`~/.config/cursio/accounts` by default, or `CURSIO_ACCOUNTS_DIR`).
pub fn accounts_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(dir) = STORE_IN_TEST.with(|slot| slot.borrow().clone()) {
        return dir;
    }
    if let Some(dir) = std::env::var_os("CURSIO_ACCOUNTS_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    accounts_dir_of(&crate::config::config_path())
}

#[cfg(test)]
std::thread_local! {
    /// The store of accounts that a test names for its own thread (`accounts_dir_for_test`); none: `accounts_dir` is the person's own.
    static STORE_IN_TEST: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Whether this test thread has named a store (`accounts_dir_for_test`): where it has not, the store of whoever runs the test is not read for it.
#[cfg(test)]
pub(crate) fn store_is_named_in_test() -> bool {
    STORE_IN_TEST.with(|slot| slot.borrow().is_some())
}

/// Puts the store of accounts of this test thread in `dir` until the guard is dropped, so that a test that switches an account, or starts an
/// agent that takes the active profile, never reads or writes the store of whoever runs it. (The environment is no place to say it: a
/// variable is the whole process's, and the tests of a process run side by side.)
#[cfg(test)]
pub(crate) fn accounts_dir_for_test(dir: &Path) -> impl Drop {
    struct Guard(Option<PathBuf>);
    impl Drop for Guard {
        fn drop(&mut self) {
            STORE_IN_TEST.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    Guard(STORE_IN_TEST.with(|slot| slot.replace(Some(dir.to_path_buf()))))
}

/// Where named account profiles live beside a given `config.toml` path.
pub fn accounts_dir_of(config_file: &Path) -> PathBuf {
    config_file.parent().map_or_else(|| PathBuf::from("accounts"), |dir| dir.join("accounts"))
}

/// The isolated directory for one `<product>/<profile>` under `base`.
pub fn profile_dir_in(base: &Path, product: Product, profile: &str) -> PathBuf {
    base.join(product_slug(product)).join(profile)
}

/// Validates a profile name: non-empty ASCII letters, digits, `-`, `_`, or `.` (never `.` or `..`), and on Windows not one that the system reads as another folder.
pub fn valid_profile_name(profile: &str) -> Result<&str, String> {
    valid_profile_name_on(profile, cfg!(windows))
}

/// `valid_profile_name` as it is on Windows or not, so that the rule of Windows is tested where the tests run: the system drops the dots at the end of a name (`...` is the folder
/// of the agent that holds every account, and `work.` is the folder `work`) and keeps the name of a device (`NUL`, `COM1`, also with an ending: `NUL.x`) for the device.
fn valid_profile_name_on(profile: &str, windows: bool) -> Result<&str, String> {
    let trimmed = profile.trim();
    if trimmed.is_empty() {
        return Err("a profile name cannot be empty".to_string());
    }
    if trimmed == "." || trimmed == ".." {
        return Err(format!("`{trimmed}` is not a valid profile name"));
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')) {
        return Err(format!(
            "`{trimmed}` is not a valid profile name: use letters, digits, `-`, `_` or `.`"
        ));
    }
    if windows && (trimmed.ends_with('.') || names_a_device(trimmed)) {
        return Err(format!("`{trimmed}` is not a valid profile name: Windows reads a name that ends with a dot as the folder without it, and the name of a device (`NUL`, `COM1`) as no folder"));
    }
    Ok(trimmed)
}

/// Refuses the name of an account that the agent has in other letters: `Work` beside `work` is one folder on a Mac and on Windows, so it would be a second account of
/// the store with the login of the first. Accounts are rotated into each other when one is out of its limit, and a rename says so already.
fn refuse_a_twin(base: &Path, store: &Store, product: Product, profile: &str) -> Result<(), String> {
    let names = profile_names_in(base, store, product);
    if names.iter().any(|name| name == profile) {
        return Ok(());
    }
    match names.iter().find(|name| name.eq_ignore_ascii_case(profile)) {
        Some(other) => Err(format!("There is already an account called {other}")),
        None => Ok(()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct StoredWindow {
    used: f32,
    resets_at: i64,
}

impl From<Window> for StoredWindow {
    fn from(w: Window) -> Self {
        StoredWindow { used: w.used, resets_at: w.resets_at }
    }
}

impl From<StoredWindow> for Window {
    fn from(w: StoredWindow) -> Self {
        Window { used: w.used, resets_at: w.resets_at }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct StoredProfile {
    #[serde(default)]
    status: QuotaStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    five_hour: Option<StoredWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week: Option<StoredWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    updated_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exhausted_at: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ProductStore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auto_rotate: Option<bool>,
    /// The projects that work on an account of their own: the folder of the project, as the person's settings name it, and the name of the account. A folder that is in none of them,
    /// and every folder while this is empty, works on the one in use (`active`), as it always did.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    projects: BTreeMap<String, String>,
    /// The names of the accounts in the order the person put them in (`order`): the rotation takes them in it. Empty until one is moved, and the accounts are then in the order of their names, as they always were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<String>,
    #[serde(default)]
    profiles: BTreeMap<String, StoredProfile>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    auto_rotate: bool,
    #[serde(default)]
    products: BTreeMap<String, ProductStore>,
}

fn state_file(base: &Path) -> PathBuf {
    base.join(STATE_FILE)
}

fn load_store(base: &Path) -> Store {
    read_store(base).unwrap_or_default()
}

/// A switch must not commit an empty snapshot over another assistant's selection.
fn read_store(base: &Path) -> Result<Store, String> {
    try_read_store(base).map_err(|error| crate::io_words::cannot("read", state_file(base).display(), &error))
}

// Rotation already supplies the context of a failed switch. Keep the underlying
// cause separate so a read failure cannot look like an empty or writable store.
fn try_read_store(base: &Path) -> std::io::Result<Store> {
    let bytes = match std::fs::read(state_file(base)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(error) => return Err(error),
    };
    let mut store: Store = serde_json::from_slice(&bytes).map_err(|_| std::io::ErrorKind::InvalidData)?;
    for ps in store.products.values_mut() {
        ps.profiles.retain(|name, _| valid_profile_name(name).is_ok());
        if ps.active.as_deref().is_some_and(|name| valid_profile_name(name).is_err()) {
            ps.active = None;
        }
        // A project that names an account that is no name, or has no folder to be a project of, is not read; a name that is a name but no account is looked at when the folder is asked about.
        ps.projects.retain(|folder, account| !folder.trim().is_empty() && valid_profile_name(account).is_ok());
        // An order that names what is no name, or names one twice, is read for the names that are there once (a name that is a name but no account is passed over where the accounts are listed).
        order::tidy(&mut ps.order);
    }
    Ok(store)
}

/// Writes the store, and waits for the disk (`atomic_file::write`): for what runs off the window's thread, where a wait of some
/// milliseconds costs nothing and a store that a power cut cut in the middle of is the person's accounts gone, with the folders of the
/// profiles left and no list that knows them: `cursio account`, and the note of a rate limit that the engine of a Thread makes with the
/// rotation that goes with it (b56).
fn save_store(base: &Path, store: &Store) -> Result<(), String> {
    put_store(base, store, true)
}

/// The same for a click in the window (the switch of the active profile: the chip of the Sessions card, the settings page, the retry of
/// a failed turn), which does not wait for the disk (`limits::write_private`): a flush is held against the window's thread, and the
/// next switch makes the store again (b38).
fn save_store_in_a_click(base: &Path, store: &Store) -> Result<(), String> {
    put_store(base, store, false)
}

fn put_store(base: &Path, store: &Store, to_disk: bool) -> Result<(), String> {
    ensure_private_dir(base)?;
    write_store(base, store, to_disk).map_err(|e| crate::io_words::cannot("write", state_file(base).display(), &e))?;
    // An agent may be on another account now: the limits are read again at once, and what the account that was left told is let go of.
    limits::accounts_moved();
    Ok(())
}

/// The store put in its file, with the failure as the system gave it: the caller words it (`put_store` names the file, a rotation says
/// only why, in `could_not_save`).
fn write_store(base: &Path, store: &Store, to_disk: bool) -> std::io::Result<()> {
    // A store that cannot be read (a crash cut it, a hand edit, another shape) would be replaced by one that has only what is known
    // now: it is kept as `accounts.json.bad` first.
    crate::atomic_file::keep_what_cannot_be_read::<Store>(&state_file(base));
    let text = serde_json::to_string_pretty(store).map_err(std::io::Error::other)?;
    let text = format!("{text}\n");
    if to_disk {
        crate::atomic_file::write(&state_file(base), text.as_bytes(), crate::atomic_file::PRIVATE)
    } else {
        limits::write_private(&state_file(base), &text)
    }
}

struct StoreLock {
    file: std::fs::File,
}

#[cfg(unix)]
impl Drop for StoreLock {
    fn drop(&mut self) {
        use std::os::fd::AsRawFd;
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

#[cfg(windows)]
impl Drop for StoreLock {
    fn drop(&mut self) {
        // Let go by name: the next writer must not wait for the handle to be closed (`os_socket::unlock`).
        crate::os_socket::unlock(&self.file);
    }
}

fn lock_store(base: &Path) -> Result<StoreLock, String> {
    ensure_private_dir(base)?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        let lock_path = base.join("accounts.lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&lock_path)
            .map_err(|e| format!("{}: {}", lock_path.display(), crate::io_words::why(&e)))?;
        loop {
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
            if rc == 0 {
                break;
            }
            let err = std::io::Error::last_os_error();
            if err.kind() != std::io::ErrorKind::Interrupted {
                return Err(format!("{}: {}", lock_path.display(), crate::io_words::why(&err)));
            }
        }
        Ok(StoreLock { file })
    }
    #[cfg(windows)]
    {
        // The same lock as `flock` gives, waited for in the same way: `LockFileEx` for the whole file (`File::lock`, which `os_socket::try_lock` asks the other way).
        let lock_path = base.join("accounts.lock");
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            // Windows refuses a folder where a file is wanted as `access denied`, which says nothing of a folder: `why_at` looks at the path.
            .map_err(|e| format!("{}: {}", lock_path.display(), crate::io_words::why_at(&lock_path, &e)))?;
        file.lock().map_err(|e| format!("{}: {}", lock_path.display(), crate::io_words::why(&e)))?;
        Ok(StoreLock { file })
    }
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), crate::io_words::why(&crate::atomic_file::folder_cause(dir, e))))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// One profile and its current status, ready for the UI or `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub product: String,
    pub agent: String,
    pub profile: String,
    pub active: bool,
    /// The folder of the profile; a name that is no text is written in its lossy form (`serde` writes no path that is not UTF-8, and one such folder made the whole of a list an error).
    #[serde(serialize_with = "crate::config::folder_as_text")]
    pub dir: PathBuf,
    pub env_var: String,
    #[serde(flatten)]
    pub status: QuotaStatus,
    // The three keys below are always said, `null` when there is nothing to say: `account list|status|use|add --json` has one key set
    // whatever the data (`src/cli_contract_tests/shapes/`).
    #[serde(default)]
    pub five_hour_pct: Option<u8>,
    #[serde(default)]
    pub seven_day_pct: Option<u8>,
    #[serde(default)]
    pub exhausted_at: Option<i64>,
}

/// Alias for an account profile entry returned by rotation and status helpers.
pub type AccountProfile = ProfileInfo;

impl ProfileInfo {
    /// Returns the environment variable pair `(ENV_VAR, dir)` for launching or handing off a session with this profile.
    pub fn handoff_env(&self) -> (&str, &Path) {
        (&self.env_var, &self.dir)
    }
}

/// Discovers profile names for `product`: both what `accounts.json` recorded and any subdirectories on disk. They are in the order of their names, or where the person has put the accounts in an
/// order of their own (`order`), in that: every list of accounts, and so every pick of one, goes by the same order.
fn profile_names_in(base: &Path, store: &Store, product: Product) -> Vec<String> {
    let slug = product_slug(product);
    let mut names = BTreeSet::new();
    if let Some(ps) = store.products.get(slug) {
        for name in ps.profiles.keys() {
            names.insert(name.clone());
        }
        if let Some(active) = &ps.active {
            names.insert(active.clone());
        }
    }
    if let Ok(entries) = std::fs::read_dir(base.join(slug)) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|ft| ft.is_dir())
                && let Some(name) = entry.file_name().to_str()
                && valid_profile_name(name).is_ok()
            {
                names.insert(name.to_string());
            }
        }
    }
    let names: Vec<String> = names.into_iter().collect();
    match store.products.get(slug) {
        Some(ps) => order::arranged(names, &ps.order),
        None => names,
    }
}

/// Reads any newer limits found inside the profile's own directory (`claude-limits.json`, `limits.json`, or Codex `sessions/`).
fn probe_profile_limits(dir: &Path, product: Product, now: i64) -> Option<Limits> {
    for candidate in ["claude-limits.json", "limits.json"] {
        let path = dir.join(candidate);
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Some(parsed) = limits::parse_claude_statusline(&text)
        {
            return parsed.live(now);
        }
    }
    if product == Product::Codex {
        let sessions = dir.join("sessions");
        if sessions.is_dir() {
            return limits::newest_codex(&sessions, now);
        }
    }
    None
}

fn probe_profile_error(dir: &Path, now: i64) -> Option<QuotaStatus> {
    let text = std::fs::read_to_string(dir.join("last-error.txt")).ok()?;
    QuotaStatus::from_error_message(&text, now)
}

fn build_profile_info(
    base: &Path,
    store: &Store,
    product: Product,
    profile: &str,
    now: i64,
) -> ProfileInfo {
    build_profile(base, store, product, profile, now).0
}

/// Where the long window of a plan that the store kept belongs. The store holds it in the account's `week` whatever it is (a plan that has a month keeps it there: Codex on Free and Go), and says no length of its
/// own, so it is told by how far off its reset is, as every window that says none is (`Period::by_reach`): the month's where it resets further off than a week reaches, the week's otherwise.
fn kept_long_window(window: Option<Window>, now: i64) -> (Option<Window>, Option<Window>) {
    match window {
        Some(window) if limits::Period::by_reach(window.resets_at - now) == limits::Period::Month => (None, Some(window)),
        other => (other, None),
    }
}

/// The profile as `build_profile_info` says it, and the windows it was told as the plan's card needs them (`limits::said` makes the bars of them): none where it was told none. A reading in the account's folder
/// names the period of each window itself (Claude Code's file says the 5 hours and the week, the rollouts of Codex say the week or the month by the length that the window has), and it is kept in that slot, as the
/// feed that the Thread's ring reads keeps it, so that the bars and the ring never say another period of one window, whatever the clock says. What the store kept names none (`kept_long_window`). The long
/// window is the account's `week`.
fn build_profile(base: &Path, store: &Store, product: Product, profile: &str, now: i64) -> (ProfileInfo, Option<Limits>) {
    let slug = product_slug(product);
    let ps = store.products.get(slug);
    let active = ps.and_then(|p| p.active.as_deref()) == Some(profile);
    let stored = ps.and_then(|p| p.profiles.get(profile));
    let dir = profile_dir_in(base, product, profile);
    let probed = probe_profile_limits(&dir, product, now);

    // The reading in the folder stands where it was told no earlier than what the store kept, by the clock now: a time that no clock could have told yet (the clock stepped back since one of them was written) is
    // not the later one (`limits::told_no_earlier`), as it is not for the feed, so that a limit or a reading that the old clock stamped does not keep out what the clock tells next.
    let folder_is_later = |told: &Limits| stored.is_none_or(|s| s.updated_at.is_none_or(|kept| limits::told_no_earlier(told.seen_at, kept, now)));
    let (five_hour, week, month, status, seen_at) = match (stored, probed) {
        (_, Some(p)) if folder_is_later(&p) => (p.five_hour, p.week, p.month, QuotaStatus::from_limits(&p, now), p.seen_at),
        (Some(s), _) => {
            let five = s.five_hour.map(Window::from);
            let seven = s.week.map(Window::from);
            let effective = s.status.effective_since(s.exhausted_at.or(s.updated_at), now);
            let status = if effective != QuotaStatus::Ok {
                effective
            } else if five.is_some() || seven.is_some() {
                QuotaStatus::from_limits(
                    &Limits { five_hour: five, week: seven, month: None, seen_at: s.updated_at.unwrap_or(now), plan: None },
                    now,
                )
            } else {
                effective
            };
            let (week, month) = kept_long_window(seven, now);
            (five, week, month, status, s.updated_at.unwrap_or(now))
        }
        (None, _) => (None, None, None, probe_profile_error(&dir, now).unwrap_or(QuotaStatus::Ok), now),
    };

    let pct_of = |w: Option<Window>| -> Option<u8> {
        w.filter(|w| w.resets_at > now).map(|w| w.used.round().clamp(0.0, 100.0) as u8)
    };

    let exhausted_at = if matches!(status, QuotaStatus::Exhausted { .. }) {
        stored.and_then(|s| s.exhausted_at.or(s.updated_at)).or(Some(now))
    } else {
        None
    };

    // The account's `week` is its long window, the month's where a plan has one in the week's place.
    let long = week.or(month);
    let told = (five_hour.is_some() || long.is_some()).then_some(Limits { five_hour, week, month, seen_at, plan: None });

    let info = ProfileInfo {
        product: slug.to_string(),
        agent: product.name().to_string(),
        profile: profile.to_string(),
        active,
        dir,
        env_var: env_var(product).unwrap_or_default().to_string(),
        status,
        five_hour_pct: pct_of(five_hour),
        seven_day_pct: pct_of(long),
        exhausted_at,
    };
    (info, told)
}

/// Creates a named account profile under `<base>/<product>/<profile>/` and registers it.
/// If `product` has no active profile yet, the first added profile becomes active.
pub fn add_in(base: &Path, product: Product, profile: &str, now: i64) -> Result<ProfileInfo, String> {
    add_with(base, product, profile, now, false)
}

/// The same for the Agents page (`Add account`), where the new profile is only made: the active one is left as it was, and an agent that
/// has none stays on its own login until `Switch account` or a rotation turns to a profile. Written as a click is (`save_store_in_a_click`).
pub fn add_in_a_click(base: &Path, product: Product, profile: &str, now: i64) -> Result<ProfileInfo, String> {
    add_with(base, product, profile, now, true)
}

fn add_with(base: &Path, product: Product, profile: &str, now: i64, click: bool) -> Result<ProfileInfo, String> {
    let env = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let dir = profile_dir_in(base, product, profile);

    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    // Before a folder is made: where the letters of a name make another folder (a Linux), one that was made is listed as an account.
    refuse_a_twin(base, &store, product, profile)?;
    let was_there = dir.is_dir();
    ensure_private_dir(&dir)?;
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    ps.profiles.entry(profile.to_string()).or_default();
    if !click && ps.active.is_none() {
        ps.active = Some(profile.to_string());
    }
    let saved = if click { save_store_in_a_click(base, &store) } else { save_store(base, &store) };
    if let Err(why) = saved {
        // A folder that this call made and that no store knows is not an account: folders are listed as accounts too.
        if click && !was_there {
            let _ = std::fs::remove_dir(&dir);
        }
        return Err(why);
    }
    let info = build_profile_info(base, &store, product, profile, now);
    debug_assert_eq!(info.env_var, env);
    Ok(info)
}

fn use_profile_locked(
    base: &Path,
    store: &mut Store,
    product: Product,
    profile: &str,
    now: i64,
) -> Result<ProfileInfo, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    refuse_a_twin(base, store, product, profile)?;
    let slug = product_slug(product);
    let dir = profile_dir_in(base, product, profile);
    let known = store
        .products
        .get(slug)
        .is_some_and(|ps| ps.profiles.contains_key(profile) || ps.active.as_deref() == Some(profile));
    if !known && !dir.is_dir() && profile != "default" {
        return Err(format!(
            "profile `{profile}` does not exist for {} (run `cursio account add {slug} {profile}` first)",
            product.name()
        ));
    }
    ensure_private_dir(&dir)?;
    let ps = store.products.entry(slug.to_string()).or_default();
    ps.profiles.entry(profile.to_string()).or_default();
    ps.active = Some(profile.to_string());
    save_store_in_a_click(base, store)?;
    Ok(build_profile_info(base, store, product, profile, now))
}

/// Switches the active profile for `product` to `profile`.
/// The profile must already exist (via `add` or as a directory under `<base>/<product>/<profile>`),
/// except `"default"` which is created on demand.
pub fn use_profile_in(base: &Path, product: Product, profile: &str, now: i64) -> Result<ProfileInfo, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let _lock = lock_store(base)?;
    let mut store = read_store(base)?;
    use_profile_locked(base, &mut store, product, profile, now)
}

/// Switches the active profile for `product` in `accounts_dir()`.
pub fn use_profile(product: Product, profile: &str) -> Result<ProfileInfo, String> {
    use_profile_in(&accounts_dir(), product, profile, limits::now())
}

/// The words for a folder of an account that is a link and not a folder: it is left alone, since what it points at is not the accounts' own.
fn link_words(profile: &str, dir: &Path) -> String {
    format!("The folder of {profile} is a link, not a folder, so it is left alone: {}", dir.display())
}

/// What is at the folder of an account, looked at without following a link: `Ok(true)` for a folder, `Ok(false)` for no folder at all (an account that only the store
/// knows), and an error, in the words of the window, for a link or a file, which an account is not and which are never moved or deleted.
fn account_folder(profile: &str, dir: &Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_symlink() => Err(link_words(profile, dir)),
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(format!("{} is a file, not a folder, so it is left alone", dir.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(crate::io_words::cannot("look at", dir.display(), &e)),
    }
}

/// Gives the account `from` of `product` the name `to` for the Agents page (`Rename`): its folder moves with what the agent kept in it, and the store follows, which
/// account is in use and what was last read of its limits. A name that another account has in any case (a folder of the same name in other letters is the same folder on a
/// Mac), one that is no name, an account that is not there and a folder that is a link are told and nothing moves; the same name is no change; the letters of a name alone
/// are a rename. The store is written as a click writes it (`save_store_in_a_click`), and a store that cannot be written gives the folder back.
pub fn rename_in_a_click(base: &Path, product: Product, from: &str, to: &str, now: i64) -> Result<ProfileInfo, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let from = valid_profile_name(from)?;
    let to = valid_profile_name(to)?;
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let slug = product_slug(product);
    let known = profile_names_in(base, &store, product);
    if !known.iter().any(|name| name == from) {
        return Err(format!("There is no account called {from}"));
    }
    if from == to {
        return Ok(build_profile_info(base, &store, product, from, now));
    }
    if let Some(other) = known.iter().find(|name| name.as_str() != from && name.eq_ignore_ascii_case(to)) {
        return Err(format!("There is already an account called {other}"));
    }
    let (old, new) = (profile_dir_in(base, product, from), profile_dir_in(base, product, to));
    let moves = account_folder(from, &old)?;
    if moves {
        // Another folder under the new name is no place to move to (for the letters of one name alone, the folder that is there is the old one).
        if !from.eq_ignore_ascii_case(to) && std::fs::symlink_metadata(&new).is_ok() {
            return Err(format!("{} is there already", new.display()));
        }
        crate::os_fs::rename_over(&old, &new).map_err(|e| crate::io_words::cannot("rename", old.display(), &e))?;
    }
    let ps = store.products.entry(slug.to_string()).or_default();
    if let Some(stored) = ps.profiles.remove(from) {
        ps.profiles.insert(to.to_string(), stored);
    }
    if ps.active.as_deref() == Some(from) {
        ps.active = Some(to.to_string());
    }
    // The projects that work on it go on working on it, by its new name, and it keeps its place in the order the person put the accounts in.
    for account in ps.projects.values_mut().filter(|account| account.as_str() == from) {
        *account = to.to_string();
    }
    order::renamed(ps, from, to);
    if let Err(why) = save_store_in_a_click(base, &store) {
        if moves {
            let _ = crate::os_fs::rename_over(&new, &old);
        }
        return Err(why);
    }
    Ok(build_profile_info(base, &store, product, to, now))
}

/// Takes the account `profile` of `product` away for the Agents page (`Remove`): the store forgets it (the agent goes back to its own login where it was the one in use),
/// and then its folder is deleted with what the agent kept in it, its login too. Only `<base>/<agent>/<name>` is ever deleted: a link inside the folder is taken away as a
/// link and never followed, and a folder that is itself a link, a name that is no account and one that is no name are told before anything is touched.
pub fn remove_in_a_click(base: &Path, product: Product, profile: &str) -> Result<(), String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let slug = product_slug(product);
    if !profile_names_in(base, &store, product).iter().any(|name| name == profile) {
        return Err(format!("There is no account called {profile}"));
    }
    let dir = profile_dir_in(base, product, profile);
    let present = account_folder(profile, &dir)?;
    if let Some(ps) = store.products.get_mut(slug) {
        ps.profiles.remove(profile);
        if ps.active.as_deref() == Some(profile) {
            ps.active = None;
        }
        // The projects that worked on it are on the one in use again.
        ps.projects.retain(|_, account| account.as_str() != profile);
        order::removed(ps, profile);
    }
    // The store is written first, so that a store that cannot be written leaves the account whole, and a folder that cannot be deleted is listed again as the account it is.
    save_store_in_a_click(base, &store)?;
    if present {
        std::fs::remove_dir_all(&dir).map_err(|e| crate::io_words::cannot("remove", dir.display(), &e))?;
    }
    Ok(())
}

/// Lists configured profiles for `product` (or all supported products when `None`).
pub fn list_in(base: &Path, product: Option<Product>, now: i64) -> Vec<ProfileInfo> {
    let store = load_store(base);
    let products: &[Product] = match product {
        Some(ref one) => std::slice::from_ref(one),
        None => &PRODUCTS,
    };
    let mut out = Vec::new();
    for &prod in products {
        if env_var(prod).is_none() {
            continue;
        }
        for name in profile_names_in(base, &store, prod) {
            out.push(build_profile_info(base, &store, prod, &name, now));
        }
    }
    out
}

/// Lists configured profiles in `accounts_dir()`.
pub fn list(product: Option<Product>) -> Vec<ProfileInfo> {
    list_in(&accounts_dir(), product, limits::now())
}

/// Returns the active profile for `product` in `base`, if one is set.
#[cfg(test)]
pub fn active_profile_in(base: &Path, product: Product, now: i64) -> Option<ProfileInfo> {
    let store = load_store(base);
    let active = store.products.get(product_slug(product)).and_then(|ps| ps.active.as_deref())?;
    Some(build_profile_info(base, &store, product, active, now))
}

/// Returns the active profile directory for `product`, if an active profile is configured: for the readers that have no folder to ask with (`cursor_store::thread_base`, which a test does not run).
#[cfg(not(test))]
pub fn active_dir(product: Product) -> Option<PathBuf> {
    active_env(product).map(|(_, dir)| dir)
}

/// Returns the environment variable override `(ENV_VAR, dir)` for `product`'s active profile, if one is set.
///
/// It reads the store and nothing else: the folder is the profile's name under `base`, so the limits of the profile (which
/// `active_profile_in` looks for in its files, and for Codex in every session it has) are not needed, and an agent that begins a turn
/// asks this each time (`acp::Engine::account_moved`). `_now` stays for the callers that pass it.
pub fn active_env_in(base: &Path, product: Product, _now: i64) -> Option<(&'static str, PathBuf)> {
    let var = env_var(product)?;
    let store = load_store(base);
    let active = store.products.get(product_slug(product)).and_then(|ps| ps.active.as_deref())?;
    Some((var, profile_dir_in(base, product, active)))
}

/// Returns the environment variable override `(ENV_VAR, dir)` for `product`'s active profile in `accounts_dir()`.
pub fn active_env(product: Product) -> Option<(&'static str, PathBuf)> {
    active_env_in(&accounts_dir(), product, limits::now())
}

// ---- one account for a project ---------------------------------------------------------------------------------------------

/// The account that the project of `folder` works on, when it has one of its own (`use_for_project_in`): the project is the deepest of the stored folders that `folder` is in (or is a copy of: a
/// Worktree of the project is the project's), and its account has to be one that is there. None where no stored project holds the folder, or its account is gone: the folder works on the one in use.
fn project_account_of(base: &Path, store: &Store, product: Product, folder: &Path) -> Option<String> {
    project_account_among(base, store, product, |projects| projects.iter().map(|project| crate::projects::belongs_to(project, folder)).collect())
}

/// `project_account_of` with a bound: whether `folder` belongs to each project that has an account of its own is asked of all of them at once, for `within` at most in all (`os_exec::asked_of_dirs`),
/// because reading a project's repository for its copies (`belongs`, which is `projects::belongs_to`) holds whoever asks it for as long as its disk does not answer. A project that had not answered counts
/// as not holding the folder for this answer, and is asked again the next time. The window reads `active_env_kept` and not this; the tests pin how a bound read goes.
#[cfg(test)]
fn project_account_within(
    base: &Path,
    store: &Store,
    product: Product,
    folder: &Path,
    within: std::time::Duration,
    belongs: impl Fn(&Path, &Path) -> bool + Send + Sync + 'static,
) -> Option<String> {
    let folder = folder.to_path_buf();
    project_account_among(base, store, product, move |projects| {
        crate::os_exec::asked_of_dirs(projects, within, move |project| belongs(project, &folder)).into_iter().map(|answer| answer.unwrap_or(false)).collect()
    })
}

/// The account of the deepest of the projects with an account of its own that `belong` says hold the folder: it is given those projects' folders and says, for each and in their order, whether the folder is in it.
fn project_account_among(base: &Path, store: &Store, product: Product, belong: impl FnOnce(&[PathBuf]) -> Vec<bool>) -> Option<String> {
    let ps = store.products.get(product_slug(product)).filter(|ps| !ps.projects.is_empty())?;
    let names = profile_names_in(base, store, product);
    let own: Vec<(&String, &String)> = ps.projects.iter().filter(|(_, account)| names.contains(account)).collect();
    let places: Vec<PathBuf> = own.iter().map(|(project, _)| PathBuf::from(project.as_str())).collect();
    own.into_iter()
        .zip(belong(&places))
        .filter(|(_, holds)| *holds)
        .map(|(own, _)| own)
        .max_by_key(|(project, _)| Path::new(project.as_str()).components().count())
        .map(|(_, account)| account.clone())
}

/// Returns the `(ENV_VAR, dir)` of the account that an agent that works in `folder` runs on: the account of the project that holds the folder, where it has one of its own, and the one in use
/// everywhere else, and for no folder (`active_env_in`). What an agent that begins a turn asks, with the folder it works in (`acp::Engine::account_moved`); `_now` stays for the callers that pass it.
pub fn active_env_for_in(base: &Path, product: Product, folder: Option<&Path>, _now: i64) -> Option<(&'static str, PathBuf)> {
    active_env_choosing(base, product, |store| folder.and_then(|folder| project_account_of(base, store, product, folder)))
}

/// `active_env_for_in` with a bound: the projects' repositories are asked together and waited for a moment at most (`project_account_within`). The window reads `active_env_kept` instead, which waits for
/// nothing; what runs off the window's thread asks `active_env_for_in`.
#[cfg(test)]
pub fn active_env_within(base: &Path, product: Product, folder: Option<&Path>) -> Option<(&'static str, PathBuf)> {
    active_env_choosing(base, product, |store| {
        folder.and_then(|folder| project_account_within(base, store, product, folder, crate::os_exec::dirs_within(), crate::projects::belongs_to))
    })
}

/// `active_env_within` for what the window reads again and again (the tick that looks at a held adapter, the plan of a Thread that goes on by itself): whether the folder is in a project with an account of
/// its own is what the window last heard (`kept_belongs`), so a tick waits for no project's disk, not even for a moment; the account in use is the answer until a project's disk has said otherwise.
pub fn active_env_kept(base: &Path, product: Product, folder: Option<&Path>) -> Option<(&'static str, PathBuf)> {
    active_env_choosing(base, product, |store| folder.and_then(|folder| project_account_among(base, store, product, |projects| kept_belongs::kept_belongs(projects, folder))))
}

/// The `(ENV_VAR, dir)` of the account that `own` names for the folder, or else of the one in use.
fn active_env_choosing(base: &Path, product: Product, own: impl FnOnce(&Store) -> Option<String>) -> Option<(&'static str, PathBuf)> {
    let var = env_var(product)?;
    let store = load_store(base);
    let name = own(&store).or_else(|| store.products.get(product_slug(product)).and_then(|ps| ps.active.clone()))?;
    Some((var, profile_dir_in(base, product, &name)))
}

/// An identity check cannot mistake unreadable settings or an invalid profile name for the default account.
/// Use the same project selection as a launch. Nothing here opens the account directory or its credentials.
pub(crate) fn codex_profile_matches(base: &Path, folder: Option<&Path>, expected: Option<&Path>) -> bool {
    profile_matches(base, Product::Codex, folder, expected)
}

pub(crate) fn profile_matches(base: &Path, product: Product, folder: Option<&Path>, expected: Option<&Path>) -> bool {
    let store: Store = match std::fs::read(state_file(base)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return expected.is_none(),
        Err(_) => return false,
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(store) => store,
            Err(_) => return false,
        },
    };
    let Some(settings) = store.products.get(product_slug(product)) else { return expected.is_none() };
    if settings.projects.keys().any(|folder| folder.trim().is_empty())
        || settings.active.iter().chain(settings.projects.values()).any(|name| valid_profile_name(name).is_err()) {
        return false;
    }
    let selected = folder.and_then(|folder| project_account_of(base, &store, product, folder)).or_else(|| settings.active.clone());
    selected.map(|name| profile_dir_in(base, product, &name)).as_deref() == expected
}

/// `active_env_for_in` in `accounts_dir()`.
pub fn active_env_for(product: Product, folder: Option<&Path>) -> Option<(&'static str, PathBuf)> {
    active_env_for_in(&accounts_dir(), product, folder, limits::now())
}

/// The account that the project of `folder` works on, when it has one of its own (`active_env_for_in` asks the same): for the places that move an account for a Thread, which must first
/// know whether the Thread is on the one in use at all.
pub fn project_account_in(base: &Path, product: Product, folder: &Path) -> Option<String> {
    project_account_of(base, &load_store(base), product, folder)
}

/// A limit that an agent ran into where `folder` is. Where the project of the folder works on an account of its own, and the agent was begun on that account (`ran_on`, as `profile_of_folder_in` names it),
/// the limit is that account's: it is noted against it, as `on_rate_limit_in` notes one against the account in use, and nothing is rotated, since the account in use did not run into it and a project that was
/// given an account stays on it. `Some((account, why))` where it is so, with the cause when the note could not be kept; None for every other folder, whose limit is the one in use's (`on_rate_limit_in`), and for an
/// agent that was begun on another account than the one the project has now (the project was given this one after the agent began, as it moved from one account to another and back): it ran into the limit
/// of the account it ran on, which `on_rate_limit_of_in` writes down, and the account of the project did not meet it. The limit of one model (`model_limit_of`) is told and not noted: the account stays ready for
/// its other models.
pub fn note_limit_of_project_in(base: &Path, product: Product, folder: Option<&Path>, ran_on: Option<&str>, error_message: &str, now: i64) -> Option<(String, Option<String>)> {
    env_var(product)?;
    let account = project_account_in(base, product, folder?)?;
    if ran_on != Some(account.as_str()) {
        return None;
    }
    // The limit of one model is told as it was, and the account is left as it is: its other models work (`model_limit_of`).
    let not_saved = if model_limit_of(error_message).is_some() {
        None
    } else {
        let reset_at = parse_reset_at(error_message, now);
        set_status_in(base, product, &account, QuotaStatus::Exhausted { reset_at }, now).err()
    };
    Some((account, not_saved))
}

/// The projects of `product` that work on an account of their own, with the account, in the order of their folders: only those whose account is there.
pub fn projects_in(base: &Path, product: Product) -> Vec<(PathBuf, String)> {
    let store = load_store(base);
    let names = profile_names_in(base, &store, product);
    store.products.get(product_slug(product)).map_or_else(Vec::new, |ps| {
        ps.projects.iter().filter(|(_, account)| names.contains(account)).map(|(folder, account)| (PathBuf::from(folder), account.clone())).collect()
    })
}

/// Gives the project at `folder` the account `profile` of `product` (`Some`), or takes the account it was given away so that the project works on the one in use again (`None`). The folder
/// has to be a whole path, and the account one that is there; nothing is written otherwise. A project that the store has under another spelling of the folder is the same one. The store is
/// written as a click writes it (`save_store_in_a_click`).
pub fn use_for_project_in(base: &Path, product: Product, folder: &Path, profile: Option<&str>) -> Result<(), String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    if !folder.is_absolute() {
        return Err(format!("A project is a whole path, and {:?} is not one", folder.display().to_string()));
    }
    let profile = profile.map(valid_profile_name).transpose()?;
    let _lock = lock_store(base)?;
    let mut store = read_store(base)?;
    if let Some(profile) = profile
        && !profile_names_in(base, &store, product).iter().any(|name| name == profile)
    {
        return Err(format!("There is no account called {profile}"));
    }
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    ps.projects.retain(|stored, _| !crate::os_fs::same_place(Path::new(stored.as_str()), folder));
    if let Some(profile) = profile {
        ps.projects.insert(folder.to_string_lossy().into_owned(), profile.to_string());
    }
    save_store_in_a_click(base, &store)
}

/// Whether at least one profile is configured under `base`.
pub fn any_configured_in(base: &Path) -> bool {
    let store = load_store(base);
    PRODUCTS.iter().any(|&prod| !profile_names_in(base, &store, prod).is_empty())
}

/// Whether at least one profile is configured in `accounts_dir()`.
pub fn any_configured() -> bool {
    any_configured_in(&accounts_dir())
}

/// Updates the stored rate-limit windows and derived `QuotaStatus` for `<product>/<profile>`.
#[cfg(test)]
pub fn record_limits_in(
    base: &Path,
    product: Product,
    profile: &str,
    limits: &Limits,
    now: i64,
) -> Result<QuotaStatus, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let status = QuotaStatus::from_limits(limits, now);
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    let entry = ps.profiles.entry(profile.to_string()).or_default();
    entry.five_hour = limits.five_hour.map(StoredWindow::from);
    entry.week = limits.long().map(StoredWindow::from);
    entry.status = status;
    entry.updated_at = Some(now);
    entry.exhausted_at = matches!(status, QuotaStatus::Exhausted { .. }).then_some(now);
    save_store(base, &store)?;
    Ok(status)
}

/// Updates a profile's quota status from an agent error message when the message indicates a rate limit or warning.
#[cfg(test)]
pub fn record_error_in(
    base: &Path,
    product: Product,
    profile: &str,
    message: &str,
    now: i64,
) -> Result<Option<QuotaStatus>, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let Some(status) = QuotaStatus::from_error_message(message, now) else {
        return Ok(None);
    };
    set_status_in(base, product, profile, status, now)?;
    Ok(Some(status))
}

/// Directly sets the `QuotaStatus` for `<product>/<profile>` in `base`.
pub fn set_status_in(
    base: &Path,
    product: Product,
    profile: &str,
    status: QuotaStatus,
    now: i64,
) -> Result<(), String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let profile = valid_profile_name(profile)?;
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    let ps = store.products.entry(product_slug(product).to_string()).or_default();
    let entry = ps.profiles.entry(profile.to_string()).or_default();
    entry.status = status;
    entry.updated_at = Some(now);
    entry.exhausted_at = matches!(status, QuotaStatus::Exhausted { .. }).then_some(now);
    save_store(base, &store)
}

/// Returns whether automatic profile rotation on rate-limit errors is enabled for `product` in `base`.
pub fn auto_rotate_in(base: &Path, product: Product) -> bool {
    let store = load_store(base);
    store
        .products
        .get(product_slug(product))
        .and_then(|ps| ps.auto_rotate)
        .unwrap_or(store.auto_rotate)
}

/// Enables or disables automatic profile rotation on rate-limit errors in `base` (globally when `product` is `None`,
/// or for a specific product when `Some(product)`).
pub fn set_auto_rotate_in(base: &Path, product: Option<Product>, enabled: bool) -> Result<(), String> {
    set_auto_rotate_with(base, product, enabled, true)
}

/// The same for the switch of the Agents page, written as a click is (`save_store_in_a_click`).
pub fn set_auto_rotate_in_a_click(base: &Path, product: Option<Product>, enabled: bool) -> Result<(), String> {
    set_auto_rotate_with(base, product, enabled, false)
}

fn set_auto_rotate_with(base: &Path, product: Option<Product>, enabled: bool, to_disk: bool) -> Result<(), String> {
    let _lock = lock_store(base)?;
    let mut store = load_store(base);
    match product {
        Some(prod) => {
            let _ = env_var(prod).ok_or_else(|| format!("{} does not support account profiles", prod.name()))?;
            store.products.entry(product_slug(prod).to_string()).or_default().auto_rotate = Some(enabled);
        }
        None => {
            store.auto_rotate = enabled;
        }
    }
    if to_disk { save_store(base, &store) } else { save_store_in_a_click(base, &store) }
}

/// What a rotation says when its change could not be kept: the store would not take it, so the next start is on what it was. `why` is the
/// cause in the words of the window (`io_words::why`). One sentence for the note of a rate limit (after `Rate limit reached on profile X; `)
/// and for `cursio account rotate`, so that neither says that there was no other profile where there was one (b114).
pub(crate) fn could_not_save(why: &str) -> String {
    format!("could not save the change: {why}")
}

/// Marks `current_profile` as exhausted at `now` (with an optional error message for `reset_at` extraction)
/// and selects and activates the next non-exhausted profile for `product` in `base`. `Ok(None)` is that there is none to switch to (or the
/// agent has no profiles, or the name is not one); `Err` is that the store could not be locked or written, with the cause: a switch that
/// was not kept is no switch, and "no other profile" is not what is told of it (b114).
pub fn rotate_on_limit_with_error_in(
    base: &Path,
    product: Product,
    current_profile: &str,
    error_message: Option<&str>,
    now: i64,
) -> Result<Option<AccountProfile>, String> {
    if env_var(product).is_none() {
        return Ok(None);
    }
    // An invalid name cannot request a switch, even when the store is unavailable.
    let requested = match current_profile.trim() {
        "" => None,
        _ => match valid_profile_name(current_profile) {
            Ok(name) => Some(name),
            Err(_) => return Ok(None),
        },
    };
    let _lock = lock_store(base)?;
    let slug = product_slug(product);
    let mut store = try_read_store(base).map_err(|error| crate::io_words::why(&error))?;
    let names = profile_names_in(base, &store, product);
    let target = if let Some(name) = requested {
        name.to_string()
    } else if let Some(active) = store.products.get(slug).and_then(|ps| ps.active.clone()) {
        active
    } else {
        match names.first() {
            Some(first) => first.clone(),
            None => return Ok(None),
        }
    };

    let reset_at = error_message.and_then(|msg| parse_reset_at(msg, now));
    {
        let ps = store.products.entry(slug.to_string()).or_default();
        let entry = ps.profiles.entry(target.clone()).or_default();
        entry.status = QuotaStatus::Exhausted { reset_at };
        entry.exhausted_at = Some(now);
        entry.updated_at = Some(now);
    }

    let all_names = profile_names_in(base, &store, product);
    let infos: Vec<ProfileInfo> = all_names
        .iter()
        .map(|name| build_profile_info(base, &store, product, name, now))
        .collect();
    // The account that the limit was met on has just been written off, so it is never the one moved to; the rest are tried as the page says they are (`tried`).
    let from = infos.iter().position(|p| p.profile == target);
    let next_name = tried::Tried::after(&infos, from, now).next().map(|at| infos[at].profile.clone());

    if let Some(ref next) = next_name {
        let dir = profile_dir_in(base, product, next);
        let _ = ensure_private_dir(&dir);
        let ps = store.products.entry(slug.to_string()).or_default();
        ps.profiles.entry(next.clone()).or_default();
        ps.active = Some(next.clone());
    }
    let _ = ensure_private_dir(base);
    // A store that could not be written has switched nothing: the next start is on the profile that was active. That is given back as the
    // failure it is, and not as "no other profile", so that nobody is told (the note of a rate limit, the handoff of the turn) of a switch
    // that never was, nor that there was nothing to switch to.
    write_store(base, &store, true).map_err(|error| crate::io_words::why(&error))?;
    // The account in use may be another now, as after every other write of the store (`put_store`): the limits are read again at once, and what the account that was left told is let go of.
    limits::accounts_moved();

    let Some(next) = next_name else { return Ok(None) };
    Ok(Some(build_profile_info(base, &store, product, &next, now)))
}

/// Marks `current_profile` as exhausted at `now` and rotates to the next non-exhausted profile for `product` in `base` (what
/// `rotate_on_limit_with_error_in` gives back).
pub fn rotate_on_limit_in(
    base: &Path,
    product: Product,
    current_profile: &str,
    now: i64,
) -> Result<Option<AccountProfile>, String> {
    rotate_on_limit_with_error_in(base, product, current_profile, None, now)
}

/// `crate::config::folder_as_text` for the pair that a handoff sets in the environment, written as the pair is: a list of the name and the folder.
fn env_as_text<S: serde::Serializer>(pair: &Option<(String, PathBuf)>, serializer: S) -> Result<S::Ok, S::Error> {
    match pair {
        Some((name, folder)) => serializer.collect_seq([std::borrow::Cow::Borrowed(name.as_str()), folder.to_string_lossy()]),
        None => serializer.serialize_none(),
    }
}

/// Result of handling a rate-limit error against the account store: which profile hit the limit,
/// the next ready profile (if any), whether `auto_rotate` automatically switched the active profile,
/// and the environment override `(ENV_VAR, dir)` for handoff/retry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimitOutcome {
    pub product: String,
    pub exhausted_profile: String,
    pub next_profile: Option<AccountProfile>,
    pub auto_rotated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "env_as_text")]
    pub handoff_env: Option<(String, PathBuf)>,
    /// Why the rotation could not be kept, when it could not (the cause as `io_words::why` words it): nothing was switched, and the note
    /// says that in place of what it says of the next profile (b114).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_saved: Option<String>,
}

impl RateLimitOutcome {
    /// Human-readable actionable note emitted when a turn fails with a rate-limit error.
    pub fn note(&self) -> String {
        self.note_of("Rate limit")
    }

    /// The same note for the limit of one model (`model_limit_of`), which names the model in the place of `Rate limit`: the account is not written off, and the note says so.
    pub fn note_of_model(&self, model: &str) -> String {
        format!("{}; the other models of it still work", self.note_of(&format!("{model} limit")))
    }

    fn note_of(&self, limit: &str) -> String {
        if let Some(why) = &self.not_saved {
            return format!("{limit} reached on profile {}; {}", self.exhausted_profile, could_not_save(why));
        }
        match (&self.next_profile, self.auto_rotated) {
            (Some(next), true) => format!(
                "{limit} reached on profile {}; next ready profile: {} (auto-rotated active profile)",
                self.exhausted_profile, next.profile
            ),
            (Some(next), false) => format!(
                "{limit} reached on profile {}; next ready profile: {}",
                self.exhausted_profile, next.profile
            ),
            (None, _) => format!(
                "{limit} reached on profile {}; no other ready profile available",
                self.exhausted_profile
            ),
        }
    }
}

/// Handles a rate-limit error for `product` in `base`, met by an agent that runs on the account in use (`on_rate_limit_of_in` with no account told): what the tests of the rule at a limit ask.
#[cfg(test)]
pub fn on_rate_limit_in(
    base: &Path,
    product: Product,
    error_message: &str,
    now: i64,
) -> Option<RateLimitOutcome> {
    on_rate_limit_of_in(base, product, None, error_message, now)
}

/// The name of the account whose folder is `folder` (what an agent was begun with, `CLAUDE_CONFIG_DIR` and the like), none for any other folder: the person's own login is no account of the store.
pub fn profile_of_folder_in(base: &Path, product: Product, folder: &Path) -> Option<String> {
    let name = folder.file_name()?.to_str()?;
    let store = load_store(base);
    (profile_names_in(base, &store, product).iter().any(|named| named == name) && crate::os_fs::same_place(&profile_dir_in(base, product, name), folder)).then(|| name.to_string())
}

/// Handles a rate-limit error for `product` in `base`: marks the current profile exhausted and either
/// automatically switches the active profile (when `auto_rotate` is enabled) or returns the next ready
/// profile and its handoff environment without changing `active`. The limit of one model (`model_limit_of`)
/// marks nothing: the account stays ready for its other models, and neither does a limit met with no account in use
/// (`limit_of_own_login`).
///
/// `ran_on` is the account that the agent which met the limit was begun on, where that is known (`profile_of_folder_in`). The account in use is the one that met it unless the store moved
/// since the agent began: the limit of another Thread on the same account moved it first (every Thread on an account meets the same limit, one after the other), or the person did. Then the
/// limit is the account's that the agent ran on, and the account in use, which did not meet it, is neither written off nor moved off (`limit_of_account_left`).
pub fn on_rate_limit_of_in(
    base: &Path,
    product: Product,
    ran_on: Option<&str>,
    error_message: &str,
    now: i64,
) -> Option<RateLimitOutcome> {
    if login_failure::expired(error_message) {
        return None;
    }
    env_var(product)?;
    let profiles = list_in(base, Some(product), now);
    if profiles.is_empty() {
        return None;
    }
    let should_rotate = auto_rotate_in(base, product);
    let Some(in_use) = profiles.iter().find(|p| p.active) else {
        return Some(limit_of_own_login(base, product, &profiles, should_rotate, now));
    };
    if let Some(ran) = ran_on.filter(|ran| *ran != in_use.profile).and_then(|ran| profiles.iter().find(|p| p.profile == ran)) {
        return Some(limit_of_account_left(base, product, ran, in_use, error_message, now));
    }
    let current = in_use.profile.clone();
    let mut not_saved = None;
    // The limit of one model is not the account's: the account is left as it is, its other models work, and a message to another of them is not warned of. Where a rotation is asked for the
    // account that is ready next takes the Thread, which may have the model (`model_limit_of`).
    let next_profile = if model_limit_of(error_message).is_some() {
        match next_available_profile_in(base, product, now).filter(|next| *next != current) {
            Some(next) if should_rotate => match use_profile_in(base, product, &next, now) {
                Ok(info) => Some(info),
                Err(why) => {
                    not_saved = Some(why);
                    None
                }
            },
            Some(next) => Some(build_profile_info(base, &load_store(base), product, &next, now)),
            None => None,
        }
    } else if should_rotate {
        match rotate_on_limit_with_error_in(base, product, &current, Some(error_message), now) {
            Ok(next) => next,
            Err(why) => {
                not_saved = Some(why);
                None
            }
        }
    } else {
        let reset_at = parse_reset_at(error_message, now);
        let _ = set_status_in(base, product, &current, QuotaStatus::Exhausted { reset_at }, now);
        next_available_profile_in(base, product, now).and_then(|next_name| {
            let store = load_store(base);
            (next_name != current).then(|| build_profile_info(base, &store, product, &next_name, now))
        })
    };
    let handoff_env = next_profile
        .as_ref()
        .map(|p| (p.env_var.clone(), p.dir.clone()));
    Some(RateLimitOutcome {
        product: product_slug(product).to_string(),
        exhausted_profile: current,
        next_profile,
        auto_rotated: should_rotate && handoff_env.is_some(),
        handoff_env,
        not_saved,
    })
}

/// What a limit comes to where the agent that met it ran on `ran`, which is not the account in use any more (`on_rate_limit_of_in`). The limit is `ran`'s: it is written down against it, with the time
/// the message gives, or the one it already had where the message has none. Nothing is rotated: the account in use did not meet the limit, so it keeps its place, and the Thread goes on with it at its next
/// turn (`Engine::account_moved`). The account in use is told as the next one only while it is not out itself.
fn limit_of_account_left(base: &Path, product: Product, ran: &ProfileInfo, in_use: &ProfileInfo, error_message: &str, now: i64) -> RateLimitOutcome {
    let mut not_saved = None;
    if model_limit_of(error_message).is_none() {
        let reset_at = parse_reset_at(error_message, now).or(ran.status.effective(now).reset_at());
        if let Err(why) = set_status_in(base, product, &ran.profile, QuotaStatus::Exhausted { reset_at }, now) {
            not_saved = Some(why);
        }
    }
    let next_profile = Some(in_use.clone()).filter(|in_use| !in_use.status.is_exhausted(now));
    let handoff_env = next_profile.as_ref().map(|p| (p.env_var.clone(), p.dir.clone()));
    RateLimitOutcome { product: product_slug(product).to_string(), exhausted_profile: ran.profile.clone(), next_profile, auto_rotated: false, handoff_env, not_saved }
}

/// What a limit comes to where no account is in use (`on_rate_limit_in`): the agent ran on its own login, so no account of the store met it, and none is written off. The first of them in the
/// order the rotation takes them would have been, which is the one a person that puts accounts in an order wants to keep most. The one the rotation takes first is the one to move to, and where
/// the rotation is on the agent moves to it. The login that met the limit is `default`, as the note of a limit that no account could be found for has it.
fn limit_of_own_login(base: &Path, product: Product, profiles: &[ProfileInfo], should_rotate: bool, now: i64) -> RateLimitOutcome {
    let mut not_saved = None;
    let next_profile = match tried::Tried::after(profiles, None, now).next() {
        Some(at) if should_rotate => match use_profile_in(base, product, &profiles[at].profile, now) {
            Ok(info) => Some(info),
            Err(why) => {
                not_saved = Some(why);
                None
            }
        },
        Some(at) => Some(profiles[at].clone()),
        None => None,
    };
    let handoff_env = next_profile.as_ref().map(|p| (p.env_var.clone(), p.dir.clone()));
    RateLimitOutcome {
        product: product_slug(product).to_string(),
        exhausted_profile: "default".to_string(),
        next_profile,
        auto_rotated: should_rotate && handoff_env.is_some(),
        handoff_env,
        not_saved,
    }
}

fn next_available_for_profiles(profiles: &[ProfileInfo], now: i64) -> Option<String> {
    if profiles.is_empty() {
        return None;
    }
    let len = profiles.len();
    let start = profiles
        .iter()
        .position(|p| p.active)
        .map_or(0, |ix| (ix + 1) % len);
    let ordered: Vec<&ProfileInfo> = (0..len).map(|offset| &profiles[(start + offset) % len]).collect();
    if let Some(ok) = ordered
        .iter()
        .find(|p| !p.status.is_exhausted(now) && p.status.effective(now) == QuotaStatus::Ok)
    {
        return Some(ok.profile.clone());
    }
    if let Some(warn) = ordered
        .iter()
        .find(|p| !p.status.is_exhausted(now) && p.status.effective(now) == QuotaStatus::Warning)
    {
        return Some(warn.profile.clone());
    }
    None
}

/// Selects the next non-exhausted profile for `product` in `base`.
///
/// Candidates are ordered starting immediately after the currently active profile (wrapping around to the
/// active profile last). Profiles with `QuotaStatus::Ok` are preferred over `QuotaStatus::Warning`;
/// profiles that are `QuotaStatus::Exhausted` at `now` are skipped.
pub fn next_available_profile_in(base: &Path, product: Product, now: i64) -> Option<String> {
    let profiles = list_in(base, Some(product), now);
    next_available_for_profiles(&profiles, now)
}

/// Selects the next non-exhausted profile for `product` in `accounts_dir()`.
pub fn next_available_profile(product: Product) -> Option<String> {
    next_available_profile_in(&accounts_dir(), product, limits::now())
}

/// Returns another ready (non-exhausted) profile for `product` in `base` that can be switched to
/// after a rate-limit or plan-limit error. Returns `None` when fewer than two profiles exist or no
/// other profile is ready.
pub fn another_ready_profile_in(base: &Path, product: Product, now: i64) -> Option<ProfileInfo> {
    let profiles = list_in(base, Some(product), now);
    if profiles.len() < 2 {
        return None;
    }
    // The one the page marks as next in line (`standing`): the same answer, from the same place.
    let in_use = profiles.iter().position(|p| p.active);
    if let Some(next) = tried::Tried::after(&profiles, in_use, now).next() {
        return Some(profiles[next].clone());
    }
    if profiles.iter().any(|p| p.status.is_exhausted(now))
        && let Some(active) = profiles.iter().find(|p| p.active && !p.status.is_exhausted(now))
    {
        return Some(active.clone());
    }
    None
}

/// `another_ready_profile_in` for a Thread that works in `folder`: none where the project of the folder works on an account of its own, which `Switch account` would not move (it writes the
/// account in use, and the project stays on the account it was given).
pub fn another_ready_profile_for_in(base: &Path, product: Product, folder: Option<&Path>, now: i64) -> Option<ProfileInfo> {
    if folder.is_some_and(|folder| project_account_in(base, product, folder).is_some()) {
        return None;
    }
    another_ready_profile_in(base, product, now)
}

/// Returns another ready profile for `product` in `accounts_dir()`, for a Thread that works in `folder` (`another_ready_profile_for_in`).
pub fn another_ready_profile_for(product: Product, folder: Option<&Path>) -> Option<ProfileInfo> {
    another_ready_profile_for_in(&accounts_dir(), product, folder, limits::now())
}

/// `Switch account` at the press, for a Thread that works in `folder`: it switches to `offered`, the account that the button named when it was drawn, and to no other. What was true when the offer was
/// drawn can be false at the press: the account met its own limit in another Thread since, or the folder's project was given an account of its own. The press then changes nothing and says why. An
/// account that is still working is switched to even if it is no longer the first in line: the person was told which, and what the order says at the press is for the offer that is drawn next.
pub fn switch_to_offered_in(base: &Path, product: Product, folder: Option<&Path>, offered: &str, now: i64) -> Result<ProfileInfo, String> {
    if folder.is_some_and(|folder| project_account_in(base, product, folder).is_some()) {
        return Err("This project works on an account of its own and stays on it".to_string());
    }
    let wanted = list_in(base, Some(product), now).into_iter().find(|info| info.profile == offered).ok_or_else(|| format!("There is no account called {offered}"))?;
    if wanted.status.is_exhausted(now) {
        return Err(format!("{offered} has reached its limit since this was offered"));
    }
    use_profile_in(base, product, offered, now)
}

/// `switch_to_offered_in` in `accounts_dir()`.
pub fn switch_to_offered(product: Product, folder: Option<&Path>, offered: &str) -> Result<ProfileInfo, String> {
    switch_to_offered_in(&accounts_dir(), product, folder, offered, limits::now())
}

/// Cycles to the next available profile for `product` (or the next profile in rotation if all are exhausted)
/// and marks it active. If no profiles exist yet, creates and activates `"default"`.
pub fn cycle_profile_in(base: &Path, product: Product, now: i64) -> Result<ProfileInfo, String> {
    let _ = env_var(product).ok_or_else(|| format!("{} does not support account profiles", product.name()))?;
    let _lock = lock_store(base)?;
    let mut store = read_store(base)?;
    let profiles: Vec<ProfileInfo> = profile_names_in(base, &store, product)
        .into_iter()
        .map(|name| build_profile_info(base, &store, product, &name, now))
        .collect();
    if profiles.is_empty() {
        return use_profile_locked(base, &mut store, product, "default", now);
    }
    if let Some(next) = next_available_for_profiles(&profiles, now) {
        return use_profile_locked(base, &mut store, product, &next, now);
    }
    let len = profiles.len();
    let next_ix = profiles.iter().position(|p| p.active).map_or(0, |ix| (ix + 1) % len);
    use_profile_locked(base, &mut store, product, &profiles[next_ix].profile, now)
}

/// Cycles to the next available profile for `product` in `accounts_dir()`.
pub fn cycle_profile(product: Product) -> Result<ProfileInfo, String> {
    if let Some(next) = next_available_profile(product) {
        return use_profile(product, &next);
    }
    cycle_profile_in(&accounts_dir(), product, limits::now())
}

// ---- CLI (`cursio account`) ---------------------------------------------------------------------

pub fn command(args: &[String]) -> i32 {
    match run_in(args, &accounts_dir(), limits::now()) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

pub fn run_in(args: &[String], base: &Path, now: i64) -> Result<String, String> {
    let usage = usage_on(crate::win_help::here());
    if args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help")) {
        return Ok(usage);
    }
    let parsed = Args::read(args, &["--json"], &[])?;
    let json = parsed.flag(&["--json"]);
    let sub = parsed.words.first().map(String::as_str).unwrap_or("list");

    match sub {
        "list" => {
            if parsed.words.len() > 2 {
                return Err(format!("`cursio account list` takes at most one agent\n\n{usage}"));
            }
            let product = match parsed.words.get(1) {
                Some(word) => Some(parse_product_arg(word)?),
                None => None,
            };
            let items = list_in(base, product, now);
            if json {
                return to_json_line(&items);
            }
            Ok(format_list(&items, product))
        }
        "add" => {
            let Some(agent_word) = parsed.words.get(1) else {
                return Err(format!("`cursio account add` needs <AGENT> and <PROFILE>\n\n{usage}"));
            };
            let Some(profile_word) = parsed.words.get(2) else {
                return Err(format!("`cursio account add` needs <PROFILE>\n\n{usage}"));
            };
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account add`\n\n{usage}"));
            }
            let product = parse_product_arg(agent_word)?;
            let info = add_in(base, product, profile_word, now)?;
            if json {
                return to_json_line(&info);
            }
            Ok(format!(
                "added {} profile `{}` ({}={})\n",
                info.product,
                info.profile,
                info.env_var,
                info.dir.display()
            ))
        }
        "use" => {
            let Some(agent_word) = parsed.words.get(1) else {
                return Err(format!("`cursio account use` needs <AGENT> and <PROFILE>\n\n{usage}"));
            };
            let Some(profile_word) = parsed.words.get(2) else {
                return Err(format!("`cursio account use` needs <PROFILE>\n\n{usage}"));
            };
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account use`\n\n{usage}"));
            }
            let product = parse_product_arg(agent_word)?;
            let info = use_profile_in(base, product, profile_word, now)?;
            if json {
                return to_json_line(&info);
            }
            Ok(format!(
                "using {} profile `{}` ({}={})\n",
                info.product,
                info.profile,
                info.env_var,
                info.dir.display()
            ))
        }
        "status" => {
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account status`\n\n{usage}"));
            }
            let product = match parsed.words.get(1) {
                Some(word) => Some(parse_product_arg(word)?),
                None => None,
            };
            let profile_filter = parsed.words.get(2).map(String::as_str);
            let mut items = list_in(base, product, now);
            if let Some(filter) = profile_filter {
                let had = items.len();
                items.retain(|item| item.profile == filter);
                // An agent that has profiles and not this one is not an agent with no profiles at all.
                if items.is_empty() && had > 0 {
                    return Err(no_such_profile(product, filter));
                }
            }
            if json {
                let next = product.and_then(|p| next_available_profile_in(base, p, now));
                let payload = serde_json::json!({
                    "profiles": items,
                    "next_available": next,
                });
                return to_json_line(&payload);
            }
            Ok(format_status(&items, base, product, now))
        }
        "rotate" => {
            let Some(agent_word) = parsed.words.get(1) else {
                return Err(format!("`cursio account rotate` needs <AGENT> [PROFILE]\n\n{usage}"));
            };
            // A word more than the agent and its profile was dropped, and the rotation went on without it.
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account rotate`\n\n{usage}"));
            }
            let product = parse_product_arg(agent_word)?;
            let current = parsed.words.get(2).map(String::as_str).unwrap_or("");
            // A name that is no profile's is not marked as at its limit: the store would keep it, and `list` would show an account that was never made.
            if !current.is_empty() && !profile_names_in(base, &load_store(base), product).iter().any(|name| name == current) {
                return Err(no_such_profile(Some(product), current));
            }
            let next = rotate_on_limit_in(base, product, current, now)
                .map_err(|why| could_not_save(&why))?
                .ok_or_else(|| format!("no ready non-exhausted profile available for {}", product.name()))?;
            if json {
                return to_json_line(&next);
            }
            let (var, dir) = next.handoff_env();
            Ok(format!("rotated {} to profile `{}` ({}={})\n", next.product, next.profile, var, dir.display()))
        }
        "auto-rotate" => {
            if parsed.words.len() > 3 {
                return Err(format!("too many words for `cursio account auto-rotate`\n\n{usage}"));
            }
            let toggle = parsed.words.get(1).map(String::as_str).unwrap_or("status");
            let product = match parsed.words.get(2) {
                Some(word) => Some(parse_product_arg(word)?),
                None => None,
            };
            match toggle {
                "on" | "true" | "enable" => {
                    set_auto_rotate_in(base, product, true)?;
                    Ok(auto_rotate_words(base, product))
                }
                "off" | "false" | "disable" => {
                    set_auto_rotate_in(base, product, false)?;
                    Ok(auto_rotate_words(base, product))
                }
                "status" => Ok(auto_rotate_words(base, product)),
                other => Err(format!("`{other}` is not valid for `auto-rotate` (expected on, off, or status)")),
            }
        }
        other => Err(format!("`{other}` is not an account command (expected list, add, use, status, rotate, or auto-rotate)\n\n{usage}")),
    }
}

/// What is told of a profile that the agent does not have: the name, and where the profiles that it does have are listed.
fn no_such_profile(product: Option<Product>, profile: &str) -> String {
    match product {
        Some(product) => format!("profile `{profile}` does not exist for {} (`cursio account list {}` shows the ones that do)", product.name(), product_slug(product)),
        None => format!("profile `{profile}` does not exist"),
    }
}

/// What `auto-rotate` says of the switch. For one agent, its value (its own setting, else the one for every agent). For none, the one for every
/// agent, and a line for each agent whose own setting is the other: an `off` for every agent is not the last word while one of them goes on rotating.
fn auto_rotate_words(base: &Path, product: Option<Product>) -> String {
    let word = |on: bool| if on { "on" } else { "off" };
    if let Some(product) = product {
        return format!("auto-rotate: {}\n", word(auto_rotate_in(base, product)));
    }
    let all = load_store(base).auto_rotate;
    let mut text = format!("auto-rotate: {}\n", word(all));
    for own in PRODUCTS.into_iter().filter(|own| auto_rotate_in(base, *own) != all) {
        text.push_str(&format!("{}: {} (its own setting)\n", product_slug(own), word(!all)));
    }
    text
}

fn parse_product_arg(word: &str) -> Result<Product, String> {
    product_named(word).ok_or_else(|| {
        format!("`{word}` is not a supported agent (expected claude, codex, cursor, opencode, omp, or pi)")
    })
}

fn to_json_line<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|text| format!("{text}\n"))
        .map_err(|error| error.to_string())
}

fn format_list(items: &[ProfileInfo], product: Option<Product>) -> String {
    if items.is_empty() {
        return match product {
            Some(p) => format!("no account profiles for {}\n", product_slug(p)),
            None => "no account profiles\n".to_string(),
        };
    }
    let mut out = String::new();
    for item in items {
        let mark = if item.active { "*" } else { " " };
        out.push_str(&format!(
            "{mark} {:<10} {:<14} {:<10} {}={}\n",
            item.product,
            item.profile,
            item.status.word(),
            item.env_var,
            item.dir.display()
        ));
    }
    out
}

fn format_status(items: &[ProfileInfo], base: &Path, product: Option<Product>, now: i64) -> String {
    if items.is_empty() {
        return match product {
            Some(p) => format!("no account profiles for {}\n", product_slug(p)),
            None => "no account profiles\n".to_string(),
        };
    }
    let mut out = String::new();
    for item in items {
        let mark = if item.active { "*" } else { " " };
        let mut detail = item.status.word().to_string();
        if let Some(reset) = item.status.reset_at() {
            detail.push_str(&format!(" (reset_at {reset})"));
        }
        if let Some(five) = item.five_hour_pct {
            detail.push_str(&format!(" 5h:{five}%"));
        }
        if let Some(seven) = item.seven_day_pct {
            detail.push_str(&format!(" 7d:{seven}%"));
        }
        out.push_str(&format!("{mark} {:<10} {:<14} {detail}\n", item.product, item.profile));
    }
    if let Some(prod) = product
        && let Some(next) = next_available_profile_in(base, prod, now)
    {
        out.push_str(&format!("next available: {next}\n"));
    }
    out
}

#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod refused_rotation_tests;
#[cfg(test)]
mod not_saved_tests;
#[cfg(test)]
mod reset_clock_tests;
// Renaming and removing an account of the Agents page.
#[cfg(test)]
mod rename_remove_tests;
// Names that a system reads as another folder, and an account in other letters.
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod twins_tests;
// The order of the Accounts page: the one in use, the one the rotation moves to next, and the windows each was told (b2756).
#[cfg(all(test, feature = "gui"))]
mod standing_tests;
// One account for a project (`products.<agent>.projects`): a project that has an account of its own is read on it, and every other folder on the one in use.
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod not_text_paths_tests;
// A message of limits that says "try again in" a hundred thousand times is read in the time of its length.
#[cfg(test)]
mod relative_reset_tests;
// The account of a project is read for the thread that draws the window in a moment, whatever a project's disk does.
#[cfg(test)]
mod within_tests;
// And from memory, with no moment at all: a project's disk that holds its question holds no tick.
#[cfg(test)]
mod kept_answer_tests;
// The refusals of an account that cannot pay for the call are limits too, and no warning word turns them back.
#[cfg(test)]
mod claude_credit_words_tests;
// A limit that names one model is that model's: the account is not written off for it, and the words name the model.
#[cfg(test)]
mod model_limit_tests;
#[cfg(test)]
mod command_words_tests;
// The order a person puts the accounts of an agent in: kept, read again, and what a rename, a removal and a list that is out of date do to it.
#[cfg(test)]
mod order_tests;
// A limit met while no account is in use is no account's.
#[cfg(test)]
mod own_login_tests;
// What an agent keeps for an account stays in that account's folder, whatever the rotation or the order does.
#[cfg(test)]
mod boundary_tests;
// Which account the rotation moves to and which it passes by: the page, `Switch account` and the rotation never differ, in any state or order.
#[cfg(all(test, feature = "gui"))]
mod tried_tests;
// The same against windows that a fake agent told: a reset while the page is open, a reading that is out of date, the limit of one model.
#[cfg(all(test, feature = "gui"))]
mod fake_window_tests;
// A limit met at a retry, on a clock of the test's own: the account that took the Thread, the one that was written off, a project that keeps its account, and an offer that went stale.
#[cfg(all(test, feature = "gui"))]
mod retry_tests;
// Where the order a person put, a project's own account and the clock that resets a window meet, and a limit that is met late after an account was moved to another and back.
#[cfg(all(test, feature = "gui"))]
mod switch_clock_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_dir(label: &str) -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cursio-accounts-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn env_var_maps_each_agent_to_its_isolated_config_variable() {
        assert_eq!(env_var(Product::Claude), Some("CLAUDE_CONFIG_DIR"));
        assert_eq!(env_var(Product::Codex), Some("CODEX_HOME"));
        assert_eq!(env_var(Product::Cursor), Some("CURSOR_CONFIG_DIR"));
        assert_eq!(env_var(Product::OpenCode), Some("OPENCODE_CONFIG_DIR"));
        assert_eq!(env_var(Product::Omp), Some("PI_CODING_AGENT_DIR"));
        assert_eq!(env_var(Product::Pi), Some("PI_CODING_AGENT_DIR"), "pi, whose folder omp's is a fork of, is told it by the same name (S09)");
    }

    #[test]
    fn adding_and_switching_profiles_creates_isolated_directories_and_updates_active_env() {
        let base = temp_dir("add-use");
        let work = add_in(&base, Product::Claude, "work", 1_760_000_000).unwrap();
        assert!(work.active);
        assert_eq!(work.dir, base.join("claude").join("work"));
        assert!(work.dir.is_dir());
        assert_eq!(work.env_var, "CLAUDE_CONFIG_DIR");

        let personal = add_in(&base, Product::Claude, "personal", 1_760_000_000).unwrap();
        assert!(!personal.active);
        assert_eq!(personal.dir, base.join("claude").join("personal"));
        assert!(personal.dir.is_dir());

        assert_eq!(
            active_env_in(&base, Product::Claude, 1_760_000_000),
            Some(("CLAUDE_CONFIG_DIR", base.join("claude").join("work")))
        );

        let switched = use_profile_in(&base, Product::Claude, "personal", 1_760_000_000).unwrap();
        assert!(switched.active);
        assert_eq!(
            active_env_in(&base, Product::Claude, 1_760_000_000),
            Some(("CLAUDE_CONFIG_DIR", base.join("claude").join("personal")))
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quota_status_tracks_limits_error_messages_and_reset_expiry() {
        let now = 1_760_000_000;
        let ok_limits = Limits {
            five_hour: Some(Window { used: 42.0, resets_at: now + 3600 }),
            week: Some(Window { used: 30.0, resets_at: now + 86_400 }),
            month: None,
            seen_at: now,
            plan: None,
        };
        assert_eq!(QuotaStatus::from_limits(&ok_limits, now), QuotaStatus::Ok);

        let warn_limits = Limits {
            five_hour: Some(Window { used: 85.0, resets_at: now + 3600 }),
            week: Some(Window { used: 50.0, resets_at: now + 86_400 }),
            month: None,
            seen_at: now,
            plan: None,
        };
        assert_eq!(QuotaStatus::from_limits(&warn_limits, now), QuotaStatus::Warning);
        // The warning begins at 80 used: a window that is at 80 is one, and one a little under it is not.
        let at = |used: f32| Limits { five_hour: Some(Window { used, resets_at: now + 3600 }), ..ok_limits.clone() };
        assert_eq!(QuotaStatus::from_limits(&at(80.0), now), QuotaStatus::Warning);
        assert_eq!(QuotaStatus::from_limits(&at(79.9), now), QuotaStatus::Ok);

        let exhausted_limits = Limits {
            five_hour: Some(Window { used: 100.0, resets_at: now + 1800 }),
            week: Some(Window { used: 60.0, resets_at: now + 86_400 }),
            month: None,
            seen_at: now,
            plan: None,
        };
        let status = QuotaStatus::from_limits(&exhausted_limits, now);
        assert_eq!(status, QuotaStatus::Exhausted { reset_at: Some(now + 1800) });
        assert_eq!(status.effective(now + 1799), QuotaStatus::Exhausted { reset_at: Some(now + 1800) });
        assert_eq!(status.effective(now + 1800), QuotaStatus::Ok);

        // design39: Codex on Free and Go tells ONE window of a month (it stood in the week's place until the month had its own); a profile whose month is used up is as exhausted as one
        // whose week is, and `long()` is the window the profiles keep as their "week".
        let month_only = Limits { month: Some(Window { used: 100.0, resets_at: now + 20 * 86_400 }), seen_at: now, ..Limits::default() };
        assert_eq!(month_only.long(), month_only.month);
        assert_eq!(QuotaStatus::from_limits(&month_only, now), QuotaStatus::Exhausted { reset_at: Some(now + 20 * 86_400) });
        let month_warm = Limits { month: Some(Window { used: 85.0, resets_at: now + 20 * 86_400 }), ..month_only.clone() };
        assert_eq!(QuotaStatus::from_limits(&month_warm, now), QuotaStatus::Warning);

        let err = QuotaStatus::from_error_message("HTTP 429: rate limit exceeded, retry-after: 120", now);
        assert_eq!(err, Some(QuotaStatus::Exhausted { reset_at: Some(now + 120) }));

        let err_in = QuotaStatus::from_error_message("You have hit your usage limit. Try again in 2h.", now);
        assert_eq!(err_in, Some(QuotaStatus::Exhausted { reset_at: Some(now + 7200) }));
    }

    #[test]
    fn next_available_profile_skips_exhausted_and_prefers_ok_over_warning() {
        let base = temp_dir("next-avail");
        let now = 1_760_000_000;
        add_in(&base, Product::Codex, "alpha", now).unwrap();
        add_in(&base, Product::Codex, "beta", now).unwrap();
        add_in(&base, Product::Codex, "gamma", now).unwrap();

        // alpha is active and exhausted; beta is warning; gamma is ok -> prefers gamma.
        record_error_in(&base, Product::Codex, "alpha", "quota exceeded, retry_after: 600", now).unwrap();
        set_status_in(&base, Product::Codex, "beta", QuotaStatus::Warning, now).unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now).as_deref(), Some("gamma"));

        // When gamma is also exhausted, beta (warning) is chosen.
        set_status_in(
            &base,
            Product::Codex,
            "gamma",
            QuotaStatus::Exhausted { reset_at: Some(now + 900) },
            now,
        )
        .unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now).as_deref(), Some("beta"));

        // When beta is also exhausted, none is available until reset_at passes.
        set_status_in(&base, Product::Codex, "beta", QuotaStatus::Exhausted { reset_at: None }, now).unwrap();
        assert_eq!(next_available_profile_in(&base, Product::Codex, now), None);

        // Once alpha's reset_at (now + 600) has passed, alpha is available again!
        assert_eq!(next_available_profile_in(&base, Product::Codex, now + 601).as_deref(), Some("alpha"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cli_list_add_use_and_status_work_in_text_and_json() {
        let base = temp_dir("cli");
        let now = 1_760_000_000;
        let words = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();

        let added = run_in(&words(&["add", "cursor", "team", "--json"]), &base, now).unwrap();
        let val: serde_json::Value = serde_json::from_str(&added).unwrap();
        assert_eq!(val["product"], "cursor");
        assert_eq!(val["profile"], "team");
        assert_eq!(val["env_var"], "CURSOR_CONFIG_DIR");
        assert_eq!(val["status"], "ok");

        run_in(&words(&["add", "cursor", "solo"]), &base, now).unwrap();
        run_in(&words(&["use", "cursor", "solo"]), &base, now).unwrap();
        record_error_in(&base, Product::Cursor, "solo", "rate_limit reached, reset_at=1760000900", now).unwrap();

        let status_json = run_in(&words(&["status", "cursor", "--json"]), &base, now).unwrap();
        let status_val: serde_json::Value = serde_json::from_str(&status_json).unwrap();
        assert_eq!(status_val["next_available"], "team");
        let profiles = status_val["profiles"].as_array().unwrap();
        assert_eq!(profiles.len(), 2);

        let listed = run_in(&words(&["list", "cursor"]), &base, now).unwrap();
        assert!(listed.contains("* cursor     solo           exhausted"));
        assert!(listed.contains("  cursor     team           ok"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cycle_profile_and_profile_limits_probe_work_across_all_products() {
        let base = temp_dir("cycle-probe");
        let now = 1_760_000_000;
        let slugs: Vec<&str> = PRODUCTS.into_iter().map(product_slug).collect();
        assert_eq!(slugs, vec!["claude", "codex", "cursor", "opencode", "omp", "pi"]);

        // Cycling when no profile is configured creates and activates "default".
        let first = cycle_profile_in(&base, Product::OpenCode, now).unwrap();
        assert_eq!(first.profile, "default");
        assert!(first.active);

        // Adding a second profile and cycling switches to it.
        add_in(&base, Product::OpenCode, "backup", now).unwrap();
        let second = cycle_profile_in(&base, Product::OpenCode, now).unwrap();
        assert_eq!(second.profile, "backup");
        assert!(second.active);

        // Writing a claude-limits.json inside a profile folder updates its status on read.
        let claude_work = add_in(&base, Product::Claude, "work", now).unwrap();
        let statusline = serde_json::json!({
            "rate_limits": {
                "five_hour": { "used_percentage": 92.0, "resets_at": now + 3600 },
                "seven_day": { "used_percentage": 40.0, "resets_at": now + 86_400 }
            }
        });
        std::fs::write(claude_work.dir.join("claude-limits.json"), statusline.to_string()).unwrap();
        let refreshed = active_profile_in(&base, Product::Claude, now).unwrap();
        assert_eq!(refreshed.status, QuotaStatus::Warning);
        assert_eq!(refreshed.five_hour_pct, Some(92));
        assert_eq!(refreshed.seven_day_pct, Some(40));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rate_limit_classifier_recognises_claude_codex_cursor_and_gemini_errors() {
        // Claude patterns
        for msg in [
            "Error: rate_limit_error: This request would exceed your account's rate limit.",
            "You have exceeded your current quota, please check your plan and billing details.",
            "Claude 5-hour limit reached. Resets at 5pm.",
            "HTTP 429: Too Many Requests",
        ] {
            assert!(is_rate_limit_error(msg), "expected rate limit for Claude message: {msg}");
        }

        // Codex patterns
        for msg in [
            "Error: insufficient_quota: You exceeded your current quota.",
            "Rate limit reached for gpt-5-codex in organization org-123.",
            "You've hit your usage limit for this billing period.",
        ] {
            assert!(is_rate_limit_error(msg), "expected rate limit for Codex message: {msg}");
        }

        // Cursor patterns
        for msg in [
            "rpc error: code = ResourceExhausted desc = resource_exhausted",
            "You have reached your fast requests limit for the month.",
        ] {
            assert!(is_rate_limit_error(msg), "expected rate limit for Cursor message: {msg}");
        }

        // Gemini patterns
        for msg in [
            "status: RESOURCE_EXHAUSTED, message: Quota exceeded for quota metric",
            "error: quota_exceeded on generativelanguage.googleapis.com",
            "reason: rateLimitExceeded, domain: usageLimits",
        ] {
            assert!(is_rate_limit_error(msg), "expected rate limit for Gemini message: {msg}");
        }

        // Non-rate-limit errors and warnings are not classified as rate-limit exhaustion
        for msg in [
            "",
            "syntax error on line 42",
            "connection refused (os error 61)",
            "listening on port 8080 (pid 429)",
            "Warning: approaching your weekly quota limit (85%)",
        ] {
            assert!(!is_rate_limit_error(msg), "unexpected rate limit for: {msg}");
        }
    }

    #[test]
    fn the_refusals_that_claude_words_this_way_are_limits_and_a_warning_word_does_not_turn_them_back() {
        let now = 1_760_000_000;
        // `hit your` or `reached your` with `limit` in the same sentence, a straight and a curly apostrophe, and the
        // words of an account that has no usage left.
        for msg in [
            "You've hit your spend limit",
            "You\u{2019}ve reached your spend limit",
            "You're out of extra usage \u{b7} resets Nov 14, 5am (Asia/Calcutta)",
            "You\u{2019}re out of usage for now",
            "Your org is out of usage",
            "Your seat type does not include this model",
            "Your usage allocation for this month is used up",
            // A warning word beside the same refusals does not make a warning of them.
            "Warning: your org is out of extra usage",
        ] {
            assert!(is_rate_limit_error(msg), "expected a limit: {msg}");
            assert!(matches!(QuotaStatus::from_error_message(msg, now), Some(QuotaStatus::Exhausted { .. })), "expected Exhausted: {msg}");
        }
        // Mended to the new fact: a refusal that names one model (`You've hit your Opus limit`) is still a limit, and so is told, but it is that model's and not the account's: the account is
        // not written off for its other models, so no `Exhausted` is read from it. (These were in the list above, which pinned the account as out.)
        for msg in [
            "You've hit your Opus limit \u{b7} resets 6:20pm (Asia/Calcutta)",
            "You\u{2019}ve hit your Opus limit",
            "You've hit your Fable limit",
            "You've reached your Fable limit. Resets tomorrow 9am (Europe/Moscow)",
            // A dot inside a model's name does not end the sentence that holds `limit`.
            "You've hit your Opus 4.1 limit",
            "Warning: you've hit your Opus limit",
        ] {
            assert!(is_rate_limit_error(msg), "expected a limit: {msg}");
            assert_eq!(QuotaStatus::from_error_message(msg, now), None, "a limit of one model is not the account's: {msg}");
        }
        for msg in [
            "You've hit your stride",
            "You've reached your destination",
            // `limit` is in another sentence than `hit your`.
            "You've hit your stride. The limit is far away.",
            "approaching your usage limit",
            "You're approaching your limit",
            "Warning: approaching your Opus limit (90%)",
        ] {
            assert!(!is_rate_limit_error(msg), "unexpected limit: {msg}");
        }
        // The warnings stay warnings: they come from the same list of words, only the other way round.
        assert_eq!(QuotaStatus::from_error_message("approaching your usage limit", now), Some(QuotaStatus::Warning));
        assert_eq!(QuotaStatus::from_error_message("You've hit your stride", now), None);
    }

    #[test]
    fn a_store_with_no_entry_says_off_for_every_product() {
        // The rotation moves a person to the next login at a limit, which a vendor may read as misuse of an account: it is on only where the person turned the switch on.
        let base = temp_dir("rotate-default-off");
        for product in PRODUCTS {
            assert!(!auto_rotate_in(&base, product), "{}: no store yet", product_slug(product));
        }
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(state_file(&base), "{}").unwrap();
        for product in PRODUCTS {
            assert!(!auto_rotate_in(&base, product), "{}: a store with nothing in it", product_slug(product));
        }
        let now = 1_760_000_000;
        for product in PRODUCTS {
            add_in(&base, product, "work", now).unwrap();
            add_in(&base, product, "personal", now).unwrap();
        }
        for product in PRODUCTS {
            assert!(!auto_rotate_in(&base, product), "{}: two accounts and no press of the switch", product_slug(product));
        }
    }

    #[test]
    fn rotate_on_limit_and_auto_rotate_switch_to_next_ready_profile() {
        let base = temp_dir("rotate-on-limit");
        let now = 1_760_000_000;
        add_in(&base, Product::Claude, "work", now).unwrap();
        add_in(&base, Product::Claude, "personal", now).unwrap();
        add_in(&base, Product::Claude, "team", now).unwrap();

        assert_eq!(active_profile_in(&base, Product::Claude, now).unwrap().profile, "work");
        assert!(!auto_rotate_in(&base, Product::Claude));

        // With auto_rotate disabled, on_rate_limit marks "work" exhausted and reports "personal" as next ready
        // without switching the active profile.
        let outcome = on_rate_limit_in(
            &base,
            Product::Claude,
            "rate_limit_error: 5-hour limit reached, resets in 1h",
            now,
        )
        .unwrap();
        assert_eq!(outcome.exhausted_profile, "work");
        assert_eq!(outcome.next_profile.as_ref().unwrap().profile, "personal");
        assert!(!outcome.auto_rotated);
        assert_eq!(outcome.note(), "Rate limit reached on profile work; next ready profile: personal");
        assert_eq!(active_profile_in(&base, Product::Claude, now).unwrap().profile, "work");
        let work_info = list_in(&base, Some(Product::Claude), now)
            .into_iter()
            .find(|p| p.profile == "work")
            .unwrap();
        assert_eq!(work_info.exhausted_at, Some(now));
        assert_eq!(work_info.status, QuotaStatus::Exhausted { reset_at: Some(now + 3600) });

        // Direct rotate_on_limit_in marks the given profile exhausted and activates the next non-exhausted one.
        let rotated = rotate_on_limit_in(&base, Product::Claude, "work", now + 5).unwrap().unwrap();
        assert_eq!(rotated.profile, "personal");
        assert!(rotated.active);
        assert_eq!(active_profile_in(&base, Product::Claude, now + 5).unwrap().profile, "personal");

        // Enable auto_rotate and trigger on_rate_limit on "personal" -> automatically switches active to "team".
        set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
        assert!(auto_rotate_in(&base, Product::Claude));
        let auto_outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", now + 10).unwrap();
        assert_eq!(auto_outcome.exhausted_profile, "personal");
        assert_eq!(auto_outcome.next_profile.as_ref().unwrap().profile, "team");
        assert!(auto_outcome.auto_rotated);
        assert!(auto_outcome
            .note()
            .starts_with("Rate limit reached on profile personal; next ready profile: team"));
        assert_eq!(active_profile_in(&base, Product::Claude, now + 10).unwrap().profile, "team");

        // Exhausting the last remaining profile returns None for next_profile.
        let none_left = rotate_on_limit_in(&base, Product::Claude, "team", now + 20);
        assert_eq!(none_left, Ok(None), "no other profile is not a failure to save");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn invalid_profile_names_in_accounts_json_are_ignored() {
        let base = temp_dir("invalid-store");
        let outside = base.join("outside");
        let now = 1_760_000_000;
        std::fs::write(
            base.join("accounts.json"),
            serde_json::json!({
                "products": {
                    "claude": {
                        "active": "../outside",
                        "profiles": {
                            "../outside": {},
                            "/tmp/injected": {},
                            "valid": {}
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        assert!(active_profile_in(&base, Product::Claude, now).is_none());
        let listed = list_in(&base, Some(Product::Claude), now);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].profile, "valid");
        assert!(!outside.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn save_store_creates_private_accounts_directory() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir("private-dir");
        let base = root.join("nested").join("accounts");
        record_error_in(&base, Product::Claude, "work", "rate limit exceeded", 1_760_000_000).unwrap();
        let mode = std::fs::metadata(&base).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_of_the_accounts_that_cannot_be_made_or_locked_says_why_in_plain_words() {
        let root = temp_dir("why");
        // A file where the folder should be: the way to it is not a way.
        let file = root.join("in-the-way");
        std::fs::write(&file, "x").unwrap();
        let base = file.join("accounts");
        let said = format!("{}: part of the path is not a folder", base.display());
        assert_eq!(save_store(&base, &Store::default()), Err(said.clone()));
        assert_eq!(lock_store(&base).err(), Some(said));
        // A folder where the lock should be (a Windows refuses to open it as `access denied`, which `io_words::why_at` turns into the same words).
        {
            let base = root.join("accounts");
            std::fs::create_dir_all(base.join("accounts.lock")).unwrap();
            let lock = base.join("accounts.lock");
            assert_eq!(lock_store(&base).err(), Some(format!("{}: it is a folder, not a file", lock.display())));
        }
        // A folder where the file of the accounts should be.
        let base = root.join("kept");
        std::fs::create_dir_all(state_file(&base)).unwrap();
        assert_eq!(save_store(&base, &Store::default()), Err(format!("cannot write {}: it is a folder, not a file", state_file(&base).display())));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn millisecond_reset_timestamps_are_normalized_to_seconds() {
        let now = 1_760_000_000;
        let json_msg = r#"{"error":{"message":"rate limit exceeded","reset_at":1760000900000}}"#;
        let status = QuotaStatus::from_error_message(json_msg, now).unwrap();
        assert_eq!(status, QuotaStatus::Exhausted { reset_at: Some(1_760_000_900) });
        assert_eq!(status.effective(1_760_000_900), QuotaStatus::Ok);

        let text_msg = "HTTP 429: rate limit exceeded, reset_at=1760001800000";
        let status2 = QuotaStatus::from_error_message(text_msg, now).unwrap();
        assert_eq!(status2, QuotaStatus::Exhausted { reset_at: Some(1_760_001_800) });
    }

    #[test]
    fn relative_reset_parser_matches_explicit_markers_and_ignores_unrelated_in_clauses() {
        let now = 1_760_000_000;
        for msg in [
            "Rate limit reached in 5h window; try again later",
            "Quota exceeded (logged in 2 hours ago)",
            "Rate limit error: reset in 5h window",
        ] {
            let status = QuotaStatus::from_error_message(msg, now).unwrap();
            assert_eq!(status, QuotaStatus::Exhausted { reset_at: None }, "unexpected reset_at for: {msg}");
        }
        assert_eq!(
            QuotaStatus::from_error_message("Rate limit exceeded, available in 15m", now),
            Some(QuotaStatus::Exhausted { reset_at: Some(now + 900) })
        );
        assert_eq!(
            QuotaStatus::from_error_message("Rate limit reached, retry in 45 seconds", now),
            Some(QuotaStatus::Exhausted { reset_at: Some(now + 45) })
        );
    }

    #[test]
    fn concurrent_store_mutations_preserve_all_updates_under_flock() {
        let base = temp_dir("concurrent-lock");
        let now = 1_760_000_000;
        for i in 0..8 {
            add_in(&base, Product::Claude, &format!("p{i}"), now).unwrap();
        }
        std::thread::scope(|s| {
            for i in 0..8 {
                let base = &base;
                s.spawn(move || {
                    let limits = Limits {
                        five_hour: Some(Window { used: (10 + i * 5) as f32, resets_at: now + 3600 }),
                        week: None,
                        month: None,
                        seen_at: now + i,
                        plan: None,
                    };
                    record_limits_in(base, Product::Claude, &format!("p{i}"), &limits, now + i).unwrap();
                });
            }
        });
        let items = list_in(&base, Some(Product::Claude), now);
        assert_eq!(items.len(), 8);
        for i in 0..8 {
            let item = items.iter().find(|p| p.profile == format!("p{i}")).unwrap();
            assert_eq!(item.five_hour_pct, Some((10 + i * 5) as u8));
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
