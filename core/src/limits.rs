//! How much of the 5-hour window and of the week a subscriber has used, for Claude Code and for Codex, and when each
//! resets.
//!
//! The two tell it in different ways. Codex writes it in every `token_count` event of its rollout files, which are read
//! (the tail of the newest few, now and then). Claude Code tells it to the command that draws its status line, on
//! standard input: `cursio statusline` is that command (see `install` for how it is put there), and it keeps what it was
//! told in a file of Cursio's, which is read like the Codex files are; and its adapter tells it to a Thread with each
//! turn (`parse_claude_rate_limit`), which the engine keeps in the same file, so that a Thread shows it where the hook is
//! not installed. Nothing is asked of a network, and no credential is read: when an agent has not told, there is no
//! data, and that is what is shown (nothing). Antigravity tells nothing by itself: its quotas are asked of its own CLI,
//! once, when a person presses the sign on its card (`antigravity_ask`, as `codex_ask` does for Codex); so does the
//! unified Cursor Agent, whose own program has a command that prints the usage limit of the plan (`cursor_ask`).
//!
//! Everything here works without a window, so that the parsers are plain functions of text, and the parts that touch
//! the disk take the place they work in. Times are Unix seconds throughout.

use crate::sessions::Product;
use fresh::{newer, newest, told_when};
pub use fresh::told_no_earlier;
use login::Logins;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{IsTerminal as _, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long the two windows are, in seconds: what a share of the time that has gone is counted against.
pub const FIVE_HOURS: i64 = 5 * 3600;
pub const WEEK: i64 = 7 * 86_400;
/// The month of a plan that has one (Codex Free and Go tell a window of 30 days): counted against 30 days, as the others are against theirs.
pub const MONTH: i64 = 30 * 86_400;
/// What was seen longer ago than this is said to be "as of" then: it may not be so any more.
pub const STALE: i64 = 600;
/// Codex's files are read no more often than this.
pub const EVERY: Duration = Duration::from_secs(60);
/// How far a window may be ahead of its time before it is "over pace", and behind before it is "under", in points of
/// a hundred.
pub const SLACK: f32 = 5.0;
/// Of a Codex rollout, the last bytes that are read: a session can run for days and be many megabytes.
const TAIL: u64 = 256 * 1024;
/// How many of the newest rollouts are looked in, and how many are listed to find them (the days are folders that are
/// named by the day, so the newest are found in the last folders; a few more than needed are looked at, since the time
/// a file was written to is what counts).
const NEWEST: usize = 5;
const LISTED: usize = 24;
/// The file that `cursio statusline` keeps what Claude Code told it in, and where the status line that the user had is
/// kept, both in the `usage` folder of Cursio's data.
const CLAUDE_FILE: &str = "claude-limits.json";
pub const ORIGINAL_FILE: &str = "claude-statusline-original.json";
/// What the shared file says whose reading it holds when a status line, or a Thread's engine, ran on no account of the store: the person's own login. No profile can be named so (`accounts::valid_profile_name`
/// takes letters, digits, `-`, `_` and `.` alone), so the reading of the own login is told apart from that of every account.
pub const OWN_LOGIN: &str = "(own login)";
/// What the status line of the user is told in its environment, to be known for one that Cursio's runs.
const INSIDE: &str = "CURSIO_STATUSLINE";

/// How much later than five hours or a week a reset may be and still be of that window: an agent counts to the minute, and a window that was just renewed says a little more than its length.
const REACH_SLACK: i64 = 600;
const DAY: i64 = 86_400;

/// The three periods that a window of a plan can be of, named by how long the window is: the 5 hours, the week and the month. The card lists them in this order, and it is the order that decides
/// between two windows that say the same figure (`Said::pressing`). A window is of one period and of no other, whatever its agent calls it; one that says no length of its own is put in one by when
/// it resets (`by_reach`), and a plan that has no window of a period has none of it (nothing is made up for a plan that tells the week alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Period {
    Five,
    Week,
    Month,
}

impl Period {
    /// Every period, in the order of the card.
    pub const ALL: [Period; 3] = [Period::Five, Period::Week, Period::Month];

    /// How long a window of this period is, in seconds: what the time that has passed in it is counted against (`pace`).
    pub const fn span(self) -> i64 {
        match self {
            Period::Five => FIVE_HOURS,
            Period::Week => WEEK,
            Period::Month => MONTH,
        }
    }

    /// The period of a window that says no length of its own, from how far off its reset is: a reset is never later than the window is long (and a little more, `REACH_SLACK`, for one that was just
    /// renewed), so one that is further off than that is of a longer period. A day more than the week is the month's.
    pub fn by_reach(resets_in: i64) -> Period {
        if resets_in <= FIVE_HOURS + REACH_SLACK {
            Period::Five
        } else if resets_in <= WEEK + DAY {
            Period::Week
        } else {
            Period::Month
        }
    }
}

/// One window of a limit: how much of it is used (0 to 100), and when it resets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub used: f32,
    pub resets_at: i64,
}

/// Windows shared by a group of models, independent of the other groups on the same plan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoolLimits {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub five_hour: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week: Option<Window>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<Window>,
}

impl PoolLimits {
    fn has_a_window(&self) -> bool {
        self.five_hour.is_some() || self.week.is_some() || self.month.is_some()
    }
}

/// What an agent said of its limits, and when.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub five_hour: Option<Window>,
    pub week: Option<Window>,
    /// A window of a month, which an agent tells where its plan has one instead of the week (Codex on Free and Go: 43,200 minutes).
    pub month: Option<Window>,
    /// When it was told: what the agent wrote it, or the time it reached Cursio.
    pub seen_at: i64,
    /// The plan, when the agent says it (Codex does).
    pub plan: Option<String>,
    /// Independent model groups in preference order. The windows above are the compact summary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pools: Vec<PoolLimits>,
}

impl Limits {
    /// What has not reset yet at `now`: a window that has is not what the agent has used any more (it is a new one, of
    /// which nothing is known). Nothing when both are over.
    pub fn live(&self, now: i64) -> Option<Limits> {
        let keep = |window: Option<Window>| window.filter(|window| window.resets_at > now);
        let mut live = self.clone();
        live.pools.retain_mut(|pool| {
            pool.five_hour = keep(pool.five_hour);
            pool.week = keep(pool.week);
            pool.month = keep(pool.month);
            pool.has_a_window()
        });
        // Re-select on every reset. Antigravity lists Gemini first, but a full window
        // must yield to a usable one. Reports without a group still supply their own periods.
        let summary = |period: fn(&PoolLimits) -> Option<Window>, fallback| {
            live.pools.iter().filter_map(period).min_by_key(|window| window.used >= 100.0).or_else(|| keep(fallback))
        };
        live.five_hour = summary(|pool| pool.five_hour, self.five_hour);
        live.week = summary(|pool| pool.week, self.week);
        live.month = summary(|pool| pool.month, self.month);
        live.has_a_window().then_some(live)
    }

    /// Whether the agent told any window at all, reset or not: what tells a reading whose windows have all run out (`told, and over`) from no reading.
    pub fn has_a_window(&self) -> bool {
        self.five_hour.is_some() || self.week.is_some() || self.month.is_some() || self.pools.iter().any(PoolLimits::has_a_window)
    }

    /// The window of this period, where the agent told one.
    pub fn window(&self, period: Period) -> Option<Window> {
        match period {
            Period::Five => self.five_hour,
            Period::Week => self.week,
            Period::Month => self.month,
        }
    }

    /// The plan's long window: the week where there is one, else the month (the week's place on Codex's Free and Go). What the account profiles keep as their "week".
    pub fn long(&self) -> Option<Window> {
        self.week.or(self.month)
    }
}

// ---- reading what the agents said ---------------------------------------------------------

/// A number, as the agents write them: whole or with a fraction, and not an odd one.
fn number(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|number| number.is_finite())
}

/// How much is used, from 0 to 100: a figure that is out of that is what the agent meant at its end.
fn percent(value: Option<&Value>) -> Option<f32> {
    number(value).map(|number| number.clamp(0.0, 100.0) as f32)
}

/// A time as Unix seconds. One that is too large to be a year is milliseconds. None for one that no calendar holds (past the year 9999): it is
/// told as a time of day, and the sum of 1970 and a number of seconds that large panics on Windows.
fn seconds(value: Option<&Value>) -> Option<i64> {
    let at = number(value)?;
    if at < 0.0 {
        return None;
    }
    let at = if at > 100_000_000_000.0 { (at / 1000.0) as i64 } else { at as i64 };
    (at <= crate::asked::LAST_SECOND as i64).then_some(at)
}

/// What the status line command of Claude Code Pro and Max is given on standard input (Claude Code 2.1.80 and after):
/// `rate_limits` has `five_hour` and `seven_day`, each with `used_percentage` and `resets_at`. It is only there for a
/// subscriber, after the first answer of a session, and each window may be missing alone. What Cursio itself keeps in
/// its file has the same shape, with `seen_at` beside it.
pub fn parse_claude_statusline(json: &str) -> Option<Limits> {
    let root: Value = serde_json::from_str(json).ok()?;
    let rates = root.get("rate_limits")?.as_object()?;
    let window = |key: &str| -> Option<Window> {
        let one = rates.get(key)?;
        Some(Window { used: percent(one.get("used_percentage"))?, resets_at: seconds(one.get("resets_at"))? })
    };
    let seen_at = root.get("seen_at").and_then(Value::as_i64).unwrap_or(0);
    let limits = Limits { pools: Vec::new(), five_hour: window("five_hour"), week: window("seven_day"), month: None, seen_at, plan: None };
    limits.has_a_window().then_some(limits)
}

/// What the adapter of Claude Code says of the allowance in the `usage_update` that follows a turn, in `_meta["_claude/rateLimit"]` (`fix185` t3,
/// b742; `claude-agent-acp` 0.99.0, `acp-agent.js` 6187): the SDK's rate-limit info, of which `rateLimitType` says the window (`five_hour` or
/// `seven_day`: the others, `seven_day_opus`, `seven_day_sonnet` and `overage`, are not windows of the chip; the week of one model is read for the line of a limit by
/// `model_of_rate_limit_type`), `resetsAt` says when it resets in
/// Unix seconds, and `utilization` is the part that is used, a fraction from 0 to 1 that Claude Code's own screen multiplies by a hundred (it is
/// left out while nothing is near a limit: then nothing is known of how much is used). A window that was `rejected` is all used, with a figure or
/// without. `now` is when it was told. One window at most, for each update says one; `save_claude` puts it with what was told before.
pub fn parse_claude_rate_limit(update: &Value, now: i64) -> Option<Limits> {
    let rate = update.get("_meta")?.get("_claude/rateLimit")?;
    let resets_at = seconds(rate.get("resetsAt"))?;
    let used = if rate.get("status").and_then(Value::as_str) == Some("rejected") { 100.0 } else { number(rate.get("utilization"))? * 100.0 };
    let window = Some(Window { used: used.clamp(0.0, 100.0) as f32, resets_at });
    let mut told = Limits { pools: Vec::new(), five_hour: None, week: None, month: None, seen_at: now, plan: None };
    match rate.get("rateLimitType").and_then(Value::as_str)? {
        "five_hour" => told.five_hour = window,
        "seven_day" => told.week = window,
        _ => return None,
    }
    Some(told)
}

/// The model whose own week the adapter's `rateLimitType` names: `seven_day_opus` is Opus's and `seven_day_sonnet` Sonnet's. They are no window of the chip (`parse_claude_rate_limit`
/// leaves them out), but a refusal of one of them is the limit of that one model and not of the account, and the line of the limit says which (`accounts::model_limit_of`). None for
/// every other kind, and for a word that is not the kind as the adapter writes it.
pub fn model_of_rate_limit_type(kind: &str) -> Option<&'static str> {
    match kind {
        "seven_day_opus" => Some("Opus"),
        "seven_day_sonnet" => Some("Sonnet"),
        _ => None,
    }
}

/// What a line of a Codex rollout says of the limits, when it is a `token_count` event that has some: `primary` is the
/// 5-hour window and `secondary` the week, each with `used_percent` and a reset time (`resets_at`, or `resets_in_seconds`
/// from the time of the event), or `null` where the account has no limit of that kind. A window is told by its length
/// (`window_minutes`) when that is given, and by its place when it is not. (For a line on its own: the files are read
/// with `codex_event`, which is told when the file was written for a line that has no time of its own.)
#[cfg(any(test, test_support))]
pub fn parse_codex_token_count(line: &str) -> Option<Limits> {
    codex_event(line, 0)
}

/// The same, for a line whose event has no time of its own: `fallback` is when it was written.
fn codex_event(line: &str, fallback: i64) -> Option<Limits> {
    let root: Value = serde_json::from_str(line).ok()?;
    let payload = root.get("payload")?;
    if payload.get("type").and_then(Value::as_str) != Some("token_count") {
        return None;
    }
    let rates = payload.get("rate_limits")?.as_object()?;
    let seen_at = root.get("timestamp").and_then(Value::as_str).and_then(rfc3339).unwrap_or(fallback);
    codex_rates(rates, seen_at)
}

/// Which of the three windows a length in minutes says it is, where the agent gave one: 5 hours or less, a month from three weeks up, and a week from 5 days up to that;
/// a length in between, or none, is told by its place (the second window of the two is the longer).
fn slot_of(minutes: Option<f64>, place: usize) -> Period {
    match minutes {
        Some(minutes) if minutes <= 600.0 => Period::Five,
        Some(minutes) if minutes >= 20_160.0 => Period::Month,
        Some(minutes) if minutes >= 7200.0 => Period::Week,
        _ if place == 1 => Period::Week,
        _ => Period::Five,
    }
}

/// The first of the keys that `one` has with a value that is not `null`: Codex says the same thing under another name in a rollout and in its server's answer.
fn first<'a>(one: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| one.get(*key).filter(|value| !value.is_null()))
}

/// What the `rate_limits` of Codex say, in the two shapes that Codex gives them: in a rollout's `token_count` (`used_percent`, `window_minutes`, `resets_at`, `plan_type`) and in the
/// answer of its app-server to `account/rateLimits/read` (`usedPercent`, `windowDurationMins`, `resetsAt`, `planType`). `primary` and `secondary` are two windows, each told by its
/// length (`slot_of`) and not by its name, with a time of reset (`resets_at`, or `resets_in_seconds` from `seen_at`), or `null` where the account has no limit of that kind.
fn codex_rates(rates: &serde_json::Map<String, Value>, seen_at: i64) -> Option<Limits> {
    let plan = rates
        .get("plan_type")
        .or_else(|| rates.get("planType"))
        .and_then(Value::as_str)
        .filter(|plan| !plan.trim().is_empty())
        .map(str::to_string);
    let mut limits = Limits { pools: Vec::new(), five_hour: None, week: None, month: None, seen_at, plan };
    for (place, key) in ["primary", "secondary"].into_iter().enumerate() {
        let Some(one) = rates.get(key).filter(|one| one.is_object()) else { continue };
        let Some(used) = percent(first(one, &["used_percent", "usedPercent", "used_percentage"])) else { continue };
        let resets_at = match seconds(first(one, &["resets_at", "resetsAt"])) {
            Some(at) => at,
            // From the time it was written: with no time of its own, it cannot be put anywhere.
            None => match seconds(first(one, &["resets_in_seconds", "resetsInSeconds"])) {
                Some(after) if seen_at > 0 => seen_at + after,
                _ => continue,
            },
        };
        let minutes = number(first(one, &["window_minutes", "windowDurationMins", "window_duration_mins"]));
        let mut period = slot_of(minutes, place);
        // With no length a window is the 5 hours only for being the first, and the first window of an account that has the week alone is the week: a reset further off than the 5 hours can reach says
        // so, and a 5-hour limit is not made up for a plan that has none. (Where the time of the event is not known the reset cannot be measured, and the place stands.)
        if minutes.is_none() && period == Period::Five && seen_at > 0 {
            period = Period::by_reach(resets_at - seen_at);
        }
        let slot = match period {
            Period::Five => &mut limits.five_hour,
            Period::Week => &mut limits.week,
            Period::Month => &mut limits.month,
        };
        if slot.is_none() {
            *slot = Some(Window { used, resets_at });
        }
    }
    limits.has_a_window().then_some(limits)
}

/// What the answer of Codex's app-server to `account/rateLimits/read` says: its `result` has the account's limits in `rateLimits` (the default bucket; `rateLimitsByLimitId` is
/// every bucket and is not read), told at `now`, which is when Cursio asked. None when the account has no window to tell.
pub fn parse_codex_rate_limits_read(result: &Value, now: i64) -> Option<Limits> {
    let rates = result.get("rateLimits").unwrap_or(result).as_object()?;
    codex_rates(rates, now)
}

/// `2026-10-12T10:00:00.123Z` (or with an offset instead of the Z) as Unix seconds.
pub fn rfc3339(text: &str) -> Option<i64> {
    let (day, time) = text.split_once(['T', 't', ' '])?;
    let mut parts = day.split('-');
    let (year, month, date): (i64, i64, i64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }
    let split = time.find(['Z', 'z', '+', '-']).unwrap_or(time.len());
    let (clock, zone) = time.split_at(split);
    let mut parts = clock.split(':');
    let (hour, minute): (i64, i64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    let second: i64 = parts.next().map_or(Some(0), |second| second.split('.').next()?.parse().ok())?;
    // A time has the digits of a time (four for the year, two for each of the rest): a longer number is no time, and its sum below is past what a 64-bit number holds.
    if !(0..=9999).contains(&year) || ![hour, minute, second].iter().all(|part| (0..=99).contains(part)) {
        return None;
    }
    let offset = match zone.chars().next() {
        None | Some('Z' | 'z') => 0,
        Some(sign) => {
            let (hours, minutes) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
            let (hours, minutes) = (hours.parse::<i64>().ok()?, minutes.parse::<i64>().ok()?);
            if ![hours, minutes].iter().all(|part| (0..=99).contains(part)) {
                return None;
            }
            let seconds = hours * 3600 + minutes * 60;
            if sign == '-' { -seconds } else { seconds }
        }
    };
    // Days from the civil date (the days of the calendar do not have to be counted one by one).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_year = year - era * 400;
    let of_days = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + date - 1;
    let days = era * 146_097 + of_year * 365 + of_year / 4 - of_year / 100 + of_days - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

fn unix(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// The time now in Unix seconds and how many seconds the local clock is ahead of UTC: fixed to `12:58:47` UTC on the first day of
/// the epoch when `deterministic` is on (as `loadmeter::now_unix` is), so that a picture of the limits says the same time on every
/// machine.
fn clock_for(deterministic: bool) -> (i64, i64) {
    if deterministic {
        return (12 * 3600 + 58 * 60 + 47, 0);
    }
    let now = SystemTime::now();
    (unix(now), crate::sessions::utc_offset(now))
}

/// The time now and how far the user's clock is ahead of UTC, as the cards say a reset (a scripted run has a fixed one, and a test the one it says: `clock_in_test`).
pub fn clock() -> (i64, i64) {
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    if let Some(now) = CLOCK_IN_TEST.with(std::cell::Cell::get) {
        return (now, 0);
    }
    clock_for(crate::host::deterministic_clock())
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
thread_local! {
    /// The time that a test says it is (`clock_in_test`), in the place of the system's. It is the thread of the test's, so that no other test's clock is moved by it.
    static CLOCK_IN_TEST: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

/// What `clock_in_test` hands back: while it is held, `clock` and `now` say the time that was set (with no zone), and the clock is the system's again when it is dropped.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub struct TestClock;

#[cfg(all(any(test, test_support), feature = "offscreen"))]
impl TestClock {
    /// Moves the clock to `now`, in Unix seconds. It goes where the test says and nowhere else; the timers of a window are moved apart from it, by the executor of the test.
    pub fn set(&self, now: i64) {
        CLOCK_IN_TEST.with(|clock| clock.set(Some(now)));
    }
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
impl Drop for TestClock {
    fn drop(&mut self) {
        CLOCK_IN_TEST.with(|clock| clock.set(None));
    }
}

/// For a window that is looked at at the second something changes by the clock alone (a window of a limit that resets): the time that `clock` and `now` say is `now` until what this returns is dropped, and
/// the test moves it by `TestClock::set`. Whatever reads the clock reads this one, the card's reads and the offers of the Thread alike.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn clock_in_test(now: i64) -> TestClock {
    CLOCK_IN_TEST.with(|clock| clock.set(Some(now)));
    TestClock
}

/// The time now, in Unix seconds.
pub fn now() -> i64 {
    clock().0
}

/// How far the user's clock is ahead of UTC at a moment (Unix seconds). It is not what it is now for a moment after the clock changes (summer time): a reset that comes after the night it
/// goes forward is said on the clock of its own day (`reset_clock_by`, b4927). A scripted run has the fixed clock of `clock`.
pub fn offset_at(at: i64) -> i64 {
    if crate::host::deterministic_clock() {
        return clock().1;
    }
    match u64::try_from(at) {
        Ok(secs) => crate::sessions::utc_offset(UNIX_EPOCH + Duration::from_secs(secs)),
        Err(_) => clock().1,
    }
}

/// The rollouts of Codex under its `sessions` folder, as many as are needed to find the newest by when they were
/// written to: the folders are named by year, month and day, and the files by the day and the time, so the newest names
/// come first.
fn rollouts(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        let mut entries: Vec<(String, PathBuf, bool)> = read
            .flatten()
            .filter_map(|entry| {
                let kind = entry.file_type().ok()?;
                (kind.is_dir() || kind.is_file()).then(|| (entry.file_name().to_string_lossy().into_owned(), entry.path(), kind.is_dir()))
            })
            .collect();
        entries.sort_by(|a, b| b.0.cmp(&a.0));
        for (name, path, is_dir) in entries {
            if found.len() >= LISTED {
                return;
            }
            if is_dir {
                if depth < 3 {
                    walk(&path, depth + 1, found);
                }
            } else if name.starts_with("rollout-") && name.ends_with(".jsonl") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, 0, &mut found);
    found
}

#[cfg(any(test, test_support))]
thread_local! {
    static CODEX_TAIL_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

type KnownTail = (SystemTime, u64, Option<Limits>);

/// What the tails of the newest Codex rollouts said when they were last read, keyed by path, modified time and length.
fn codex_tails() -> &'static Mutex<std::collections::HashMap<PathBuf, KnownTail>> {
    static TAILS: std::sync::OnceLock<Mutex<std::collections::HashMap<PathBuf, KnownTail>>> = std::sync::OnceLock::new();
    TAILS.get_or_init(Mutex::default)
}

/// The last `token_count` of a rollout that has a window in it, out of the end of the file: a first line that was cut
/// by where the reading began is not JSON, and is skipped as any line that is not, and so is a file that is not text.
fn last_codex(path: &Path, len: u64, modified: i64) -> std::io::Result<Option<Limits>> {
    let mut file = File::open(path)?;
    #[cfg(any(test, test_support))]
    CODEX_TAIL_READS.with(|reads| reads.set(reads.get().saturating_add(1)));
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL)))?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text.lines().rev().filter(|line| line.contains("rate_limits")).find_map(|line| codex_event(line, modified)))
}

/// What Codex said last of its limits, out of the newest few rollouts under `sessions` (the one that was told last
/// wins, by the clock `now`: a time that no clock could have told yet is not the last, `fresh`), with a window that has
/// reset left out. Nothing when no rollout has a limit in it: an account with none writes `null`. Each rollout tail is
/// cached by `(path, mtime, len)` so unchanged files are not re-read on every poll.
pub fn newest_codex(sessions: &Path, now: i64) -> Option<Limits> {
    let mut stamped: Vec<(SystemTime, u64, PathBuf)> = rollouts(sessions)
        .into_iter()
        .filter_map(|path| {
            let meta = fs::metadata(&path).ok()?;
            Some((meta.modified().ok()?, meta.len(), path))
        })
        .collect();
    // The few that are read are the newest by when they were written to, by the clock `now` (`fresh`): a file that a clock that was ahead wrote says a time that no clock could have told yet, so it is not newer than
    // one that was written since the clock was put right, and a handful of such files does not take every place and keep that one out.
    stamped.sort_by_key(|(at, _, _)| std::cmp::Reverse((told_when(unix(*at), now), *at)));
    stamped.truncate(NEWEST);
    stamped
        .into_iter()
        .filter_map(|(at, len, path)| {
            if let Ok(known) = codex_tails().lock()
                && let Some((seen_at, seen_len, limits)) = known.get(&path)
                && *seen_at == at
                && *seen_len == len
            {
                return limits.clone();
            }
            let limits = last_codex(&path, len, unix(at)).ok()?;
            if let Ok(mut known) = codex_tails().lock() {
                if known.len() >= LISTED * 4 && !known.contains_key(&path) {
                    known.clear();
                }
                known.insert(path, (at, len, limits.clone()));
            }
            limits
        })
        .filter_map(|limits| limits.live(now))
        .max_by_key(|limits| told_when(limits.seen_at, now))
}

// ---- what Claude Code told ----------------------------------------------------------------

/// Where Cursio keeps what it tells of the limits, and what it set aside for them.
pub fn usage_dir() -> PathBuf {
    usage_dir_in(&crate::config::data_dir())
}

/// The same in the data folder of a run: what a Thread's engine writes in (`thread_usage::state_dir`), and a test reads from.
pub fn usage_dir_in(data: &Path) -> PathBuf {
    data.join("usage")
}

/// What was told last, from a file that `cursio statusline` wrote: with a window that has reset left out.
#[cfg(any(test, test_support))]
fn read_saved(path: &Path) -> Option<Limits> {
    read_saved_of(path).map(|(limits, _)| limits)
}

/// The same, and whose it is where the file says (`save_claude_as`): the name of the profile's folder, `OWN_LOGIN` for the person's own login, none for a file that does not say (a reading of a writer that
/// could not say whose it was, or a file that an older Cursio wrote).
fn read_saved_of(path: &Path) -> Option<(Limits, Option<String>)> {
    let text = fs::read_to_string(path).ok()?;
    let account = serde_json::from_str::<Value>(&text).ok().and_then(|root| root.get("account").and_then(Value::as_str).map(str::to_string));
    Some((parse_claude_statusline(&text)?, account))
}

/// What a reading says, once there was one before it. An agent in a session that has been idle tells what it knew
/// when it last was asked, which can be less than another session has told since: what is used in a window only goes
/// up, so a figure for the same window (one that resets at the same time) is the greater of the two, and a window that
/// resets sooner than the one that is known is an older one, and is not believed.
pub fn merge(old: &Limits, new: Limits, now: i64) -> Limits {
    let pick = |old: Option<Window>, new: Option<Window>| match (old.filter(|old| old.resets_at > now), new) {
        (Some(old), Some(new)) if new.resets_at == old.resets_at => Some(Window { used: old.used.max(new.used), ..new }),
        (Some(old), Some(new)) if new.resets_at < old.resets_at => Some(old),
        (_, Some(new)) => Some(new),
        (old, None) => old,
    };
    Limits { five_hour: pick(old.five_hour, new.five_hour), week: pick(old.week, new.week), month: pick(old.month, new.month), ..new }
}

/// What is kept: the shape that Claude Code tells it in, with when and, where it is known, whose (`account`, which a reader of the shape that Claude Code tells does not look at).
fn saved_text(limits: &Limits, account: Option<&str>) -> String {
    let mut rates = serde_json::Map::new();
    let mut put = |key: &str, window: Option<Window>| {
        if let Some(window) = window {
            rates.insert(key.to_string(), json!({ "used_percentage": window.used, "resets_at": window.resets_at }));
        }
    };
    put("five_hour", limits.five_hour);
    put("seven_day", limits.week);
    let mut kept = json!({ "seen_at": limits.seen_at, "rate_limits": rates });
    if let Some(account) = account {
        kept["account"] = json!(account);
    }
    let mut text = kept.to_string();
    text.push('\n');
    text
}

/// Writes a file whole or not at all, for the user alone to read, and where a link at its place points (`atomic_file`). It does not
/// wait for the disk, and that is a decision (b38, not done): the file of `cursio statusline` is written by a command that Claude Code
/// starts after each reply, and no more often than every 300 ms by its own account, and that Claude Code waits for to draw its status
/// line. Up to three writes a second would each hold that screen for a full flush (tens of milliseconds on a Mac) for a file that the
/// next run makes again, and that a power cut can only leave as "not told". The saved status line comes through here as well, and so
/// does the accounts' list when it is a click in the window that writes it (the switch of the active profile): what `cursio account`
/// and the engine of a Thread write to it waits for the disk (`accounts::save_store`, b56).
pub fn write_private(target: &Path, text: &str) -> std::io::Result<()> {
    crate::atomic_file::write_quick(target, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// What was told last in the `usage` folder `usage`, without a window that has reset: what Claude Code's file says, whoever's it is (`read_claude_for` keeps it for the login in use).
#[cfg(any(test, test_support))]
pub fn read_claude(usage: &Path, now: i64) -> Option<Limits> {
    read_claude_of(usage, now).map(|(limits, _)| limits)
}

/// What `read_claude` says, and whose reading it is where the file says: the name of the profile of the store, `OWN_LOGIN` for the person's own login, none for a reading of a writer that could
/// not say (`save_claude_as`). It is the one place that tells a place that draws the reading whether the login it was told of is the one that place is about.
pub fn read_claude_of(usage: &Path, now: i64) -> Option<(Limits, Option<String>)> {
    let (told, whose) = read_saved_of(&usage.join(CLAUDE_FILE))?;
    Some((told.live(now)?, whose))
}

/// Keeps what Claude Code told, with what was known, for a writer that does not say whose it is (`save_claude_as`): an agent that Cursio does not look at the account of (the person set it in the
/// environment themselves), and the account's own folder, which is one account's by where it is.
pub fn save_claude(usage: &Path, told: &Limits, now: i64) -> std::io::Result<()> {
    save_claude_as(usage, told, None, now)
}

/// Keeps what Claude Code told, with what was known of the same account. `account` is the name of the profile's folder that Claude Code ran on (`OWN_LOGIN` for one that ran on none: the status line says so),
/// none where the writer does not say. What the file holds of ANOTHER account is not merged: two accounts have windows that begin and end at their own times, and the merge (the later window
/// stays, and so does a window that this reading left out) would give one account the other's 5 hours or week, so the reading of the account that told last takes the file whole. A writer that does not say
/// whose it is is neither the same account nor another: it adds to a file that does not say whose it holds, as before accounts were told apart, and it leaves a file that names an account to that account,
/// since what it tells may be any login's and would be put in the windows of one that it is not. Only where nothing is live in such a file (every window it told is past its reset) is there no reading
/// left for it to spoil, and the unnamed reading takes the file, which then says nobody's. The reading and the writing of the file are one step among the threads of this program (`writing`): the Threads of
/// several Claude Code runs tell their limits from their own threads, and one that read the file before another had kept its reading would put back a file without it.
pub fn save_claude_as(usage: &Path, told: &Limits, account: Option<&str>, now: i64) -> std::io::Result<()> {
    let _turn = writing();
    save_claude_unlocked(usage, told, account, now)
}

/// `save_claude_as` with no turn taken. For a test that stands for another program of the computer (a window of another process, the status line command) writing in the middle of it, which no turn of
/// this program's holds back (`in_the_gap`).
fn save_claude_unlocked(usage: &Path, told: &Limits, account: Option<&str>, now: i64) -> std::io::Result<()> {
    let target = usage.join(CLAUDE_FILE);
    let (kept, whose) = match read_saved_of(&target) {
        Some((old, held)) if held.is_none() || held.as_deref() == account => (merge(&old, told.clone(), now), account.map(str::to_string).or(held)),
        Some((old, Some(_))) if account.is_none() && old.live(now).is_some() => return Ok(()),
        _ => (told.clone(), account.map(str::to_string)),
    };
    #[cfg(any(test, test_support))]
    in_the_gap();
    write_private(&target, &saved_text(&kept, whose.as_deref()))
}

/// The turn of a writer of what the status line and the agents that are asked keep in the `usage` folder (`save_claude_as`, `last::keep`): each reads its file, puts what it has told into it and
/// replaces it, and that is one step at a time among the threads of this program. Another program of the computer is not held back by it, nor does anything here wait for one: a window of another
/// process that writes in the very instant loses one reading, which the next report of the agent that told it keeps again. A turn is taken also when a thread that had it panicked: a file is replaced
/// whole or not at all, so nothing is left half done.
static WRITING: Mutex<()> = Mutex::new(());

fn writing() -> std::sync::MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What a test does once in the middle of a keeping of a file (after the file was read and before it is replaced), for the thread of the test alone: the moment that another program of the computer writes in.
    static IN_THE_GAP: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Does what a test left for the moment between the reading and the writing of a file, once.
#[cfg(any(test, test_support))]
fn in_the_gap() {
    let step = IN_THE_GAP.with(|gap| gap.borrow_mut().take());
    if let Some(step) = step {
        step();
    }
}

/// Keeps what Claude Code told as the reading of the login it ran on: `account` is the folder of the profile of the store that it ran on (the file says the folder's name), none for one that ran on no
/// profile, the person's own login (it says `OWN_LOGIN`). A writer that knows where Claude Code ran (the status line, a Thread's engine with the folder it was begun on) comes through here; one that does
/// not, through `save_claude`.
pub fn save_claude_on(usage: &Path, told: &Limits, account: Option<&Path>, now: i64) -> std::io::Result<()> {
    let whose = account.and_then(|dir| dir.file_name()).and_then(|name| name.to_str()).unwrap_or(OWN_LOGIN);
    save_claude_as(usage, told, Some(whose), now)
}

/// The status line that the user had, when it is a command that can be run: Cursio's goes in its place (see
/// `install`), and runs this inside its own so that the user's keeps drawing as it did. Not Cursio's own, which would
/// be a loop.
fn original_command(usage: &Path) -> Option<String> {
    let saved: Value = serde_json::from_str(&fs::read_to_string(usage.join(ORIGINAL_FILE)).ok()?).ok()?;
    let command = saved.get("command")?.as_str()?.to_string();
    (saved.get("type").and_then(Value::as_str).is_none_or(|kind| kind == "command") && !command.trim().is_empty() && !is_ours(&command))
        .then_some(command)
}

/// Whether a status line command is Cursio's: its program, whatever the path it is at and whether it is called `cursio` or is the file
/// of a build, or is the link `current` that an update of a Computer keeps beside its builds (`remote_update::is_cursio_path`, the rule of
/// every place that has a path; not any `cursio-...`, which may be a program of the person's own or cargo's test binary, and not a
/// program that is only called `current`, which is no one's but its owner's), without regard to case, and `statusline`. A Windows install is
/// known by the two names that it has (`is_windows_name`): the launcher it keeps beside the folders of its builds and the file in each of them.
pub fn is_ours(command: &str) -> bool {
    let Some(program) = command.trim().strip_suffix(" statusline") else { return false };
    let program = program.trim();
    let program = match (program.chars().next(), program.chars().last()) {
        (Some(open @ ('\'' | '"')), Some(close)) if open == close && program.len() > 1 => &program[1..program.len() - 1],
        _ => program,
    };
    let program = program.to_ascii_lowercase();
    crate::remote_update::is_cursio_path(&program) || is_windows_name(&program)
}

/// Whether the file that a path (in lower case, with `\` or `/`) ends in is one of the two that a Windows install runs as Cursio: `cursio.cmd`, the launcher beside the
/// folders of the builds, which is what an update leaves in place, and `cursio.exe`, the file in a folder of a build, which is what `current_exe` says even when the launcher
/// started it. They are the whole names, so `cursio-launch.exe` (the small program that starts the window), `cursio.cmd.bak` and `notcursio.exe` are no one's of Cursio.
/// The name rule that every place asks (`remote_update::is_cursio_program`) is not widened for them: a Unix has no file of that name that is Cursio's.
fn is_windows_name(program: &str) -> bool {
    matches!(program.rsplit(['\\', '/']).next(), Some("cursio.cmd" | "cursio.exe"))
}

/// How long the status line that the user had may take to print before it is given up (`run_original_within`): the bar of Claude Code is redrawn at every
/// message, and a line that does not end is no line that will print. A line that works takes a second or two (PowerShell starts in one, and a computer that is busy with
/// builds and a virus scan takes ten for a line that starts two of them: the tests of this file met that), so the limit is far over what a line needs and is only for one that never ends.
const ORIGINAL_MOST: Duration = Duration::from_secs(30);

/// `line` as the shell that is to read it needs it said. The line of the status bar is what the person wrote for the shell that Claude Code runs it in; PowerShell reads a
/// line that begins in quotes as a string and then words that are no command (`"C:\Program Files\x.exe" --a` prints nothing), and the call operator `&` makes it
/// the command it was meant as. Every other line, and every other shell (sh, `cmd`, a bash), reads it as it is.
pub fn spelt_for(shell: &Path, line: &str) -> String {
    let begins = line.trim_start();
    if crate::os_shell::dialect_of(shell) == crate::os_shell::Dialect::PowerShell && begins.starts_with(['"', '\'']) {
        format!("& {begins}")
    } else {
        line.to_string()
    }
}

/// The bash of Git for Windows that stands beside this `git`: Git installs `cmd\git.exe` (and `bin\git.exe`, and `mingw64\bin\git.exe`) and the shell that Claude Code runs a
/// status line in at `bin\bash.exe` or `usr\bin\bash.exe` of the same root. Only that root is looked in: the `bash.exe` of the system folder starts WSL, which is another
/// computer's shell with other paths, and a git that is not one of Git for Windows' has none beside it.
#[cfg(any(windows, any(test, test_support)))]
pub fn git_bash_beside(git: &Path) -> Option<PathBuf> {
    let named = |folder: &Path| folder.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase());
    let folder = git.parent()?;
    let mut root = folder.parent()?;
    match named(folder)?.as_str() {
        "cmd" => {}
        "bin" => {
            if matches!(named(root).as_deref(), Some("mingw64" | "mingw32" | "clangarm64")) {
                root = root.parent()?;
            }
        }
        _ => return None,
    }
    [root.join("bin").join("bash.exe"), root.join("usr").join("bin").join("bash.exe")].into_iter().find(|bash| bash.is_file())
}

/// The shell that Claude Code runs a status line in on Windows, as far as it can be found: the file that `CLAUDE_CODE_GIT_BASH_PATH` names (its own variable for it,
/// `variable` is its value) where there is one, else the bash that stands beside the `git` that Cursio found. None where neither is a file, and the caller goes on with the shell of
/// the pane.
#[cfg(any(windows, any(test, test_support)))]
pub fn claude_bash_in(variable: Option<std::ffi::OsString>, git: Option<&Path>) -> Option<PathBuf> {
    variable.filter(|named| !named.is_empty()).map(PathBuf::from).filter(|file| file.is_file()).or_else(|| git.and_then(git_bash_beside))
}

/// Whether a status line is looked for a bash in more places than Claude Code's own variable and the git that Cursio found (`git_bash`). OFF, and it stays off until a real Claude Code
/// has been watched on a Windows that has Git Bash only where this finds it (a Scoop git, a Git for Windows in a folder of its own with only its `bash` on the PATH): which bash Claude
/// Code itself runs a status line in there, and that this one is it, is not known from a stand-in, and a status line that is run by another bash than the one it was written for is
/// worse than one that is not run by a bash at all. A real check is owed (it is on the list of the checks that need a real Claude Code), and whoever has made it flips this; with it OFF
/// the line finds what it found before.
#[cfg(windows)]
const WIDE_BASH_LOOKUP: bool = false;

/// The shell that runs the status line of the person, and the line as that shell reads it. On a Unix `/bin/sh`, as it was written out in place. On Windows the line was written
/// for the bash that Claude Code starts it with (`bash ~/.claude/statusline.sh` is no line of PowerShell), so it goes to that bash where Cursio finds it (`original_bash`), and where it
/// does not, to the shell of the pane, with the line spelt as that shell reads it (`pane_line`). None where that shell would run a file of the folder that the line runs in in place of the program that was
/// chosen (`pane_line`): the line is not run then, as for a line that cannot be started.
fn original_shell(command: &str) -> Option<(PathBuf, String)> {
    #[cfg(windows)]
    let bash = original_bash();
    #[cfg(not(windows))]
    let bash = None;
    original_shell_in(command, bash, crate::os_shell::plain_shell)
}

/// `original_shell` for the bash that was found (none where none was) and the shell of the pane, which is asked for only when there is no bash.
fn original_shell_in(command: &str, bash: Option<PathBuf>, plain: impl FnOnce() -> PathBuf) -> Option<(PathBuf, String)> {
    if let Some(bash) = bash {
        return Some((bash, command.to_string()));
    }
    let shell = plain();
    let line = pane_line(&shell, command)?;
    Some((shell, line))
}

/// `command` as the shell of the pane reads it. On Windows that is what a line that starts a program in a pane is made (`os_shell::launch_line_for_c`): a program that npm made a shim of
/// (`npx -y ccstatusline@latest`: a `.cmd` with a `.ps1` beside it, which PowerShell takes first and a computer that has not allowed scripts, as Windows has it by default, refuses, so the bar
/// stays empty) goes through `cmd /c`, found where an agent is, and a line that begins in quotes has the call operator put before it. The line is run in the folder of this process, which `cmd` looks in
/// before the PATH and PowerShell does not look in at all: where that folder holds a program of the name of the shim, PowerShell is given the shim by its ending, and where it holds the name of an agent
/// `cmd` is given the file that was chosen, by its path, and no line is made where none was chosen (`os_shell::Refused`); the line of a person that starts no agent is as they wrote it. Elsewhere only the
/// call operator (`spelt_for`).
#[cfg(windows)]
fn pane_line(shell: &Path, command: &str) -> Option<String> {
    let here = std::env::current_dir().ok();
    crate::os_shell::launch_line_for_c(shell, command, |name| crate::agents::find(name, &crate::agents::search_dirs()), crate::os_shell::held_in(here.as_deref())).ok()
}

/// What a Unix reads: the line as it was written, spelt for the shell.
#[cfg(not(windows))]
fn pane_line(shell: &Path, command: &str) -> Option<String> {
    Some(spelt_for(shell, command))
}

/// The bash that the status line of the person goes to on Windows: what Claude Code's own variable names, else the one beside Git's `git` (`claude_bash_in`), and, only when
/// `WIDE_BASH_LOOKUP` is on, the one that `git_bash` finds in the usual places of Git for Windows and on the PATH.
#[cfg(windows)]
pub fn original_bash() -> Option<PathBuf> {
    let told = claude_bash_in(std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH"), crate::disk::git().as_deref());
    bash_by(WIDE_BASH_LOOKUP, told, git_bash)
}

/// `told` (what `claude_bash_in` found) where there is one; else, when `wide` is on, what `wider` finds, which is not asked when it is off or when `told` is there.
#[cfg(any(windows, any(test, test_support)))]
fn bash_by(wide: bool, told: Option<PathBuf>, wider: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    told.or_else(|| if wide { wider() } else { None })
}

/// The bash of a Git for Windows (or another of the family), looked for where `git_bash_beside` does not reach, for a person whose `git` is no part of it (a package manager's
/// shim) or is not on the PATH: first the `cmd` folders of the usual setups (`win_git::folders`, `git_folders`), and then every `bash` that the folders of the PATH have, in their
/// order (the list that `where bash` prints), each unless it is the launcher of WSL. They are told apart by where they stand and by nothing else: WSL's `bash.exe` is in the system's
/// own folder (`System32`, `Sysnative`, `SysWOW64`) or is the alias that the Store keeps (`WindowsApps`), and it starts another computer's shell with other paths; the `bash` of Git
/// for Windows, MSYS2 and Cygwin stands in a `bin` folder of a root that is their own.
#[cfg(any(windows, any(test, test_support)))]
pub fn git_bash_in(git_folders: &[PathBuf], path: &[PathBuf]) -> Option<PathBuf> {
    git_folders
        .iter()
        .find_map(|cmd| git_bash_beside(&cmd.join("git.exe")))
        .or_else(|| crate::agents::find_all("bash", path).into_iter().find(|bash| !is_wsl_launcher(bash)))
}

/// `git_bash_in` for the places of this computer.
#[cfg(windows)]
pub fn git_bash() -> Option<PathBuf> {
    git_bash_in(&crate::win_git::folders(|name| std::env::var_os(name)), &crate::agents::search_dirs())
}

/// Whether this `bash` is where WSL's is (see `git_bash_in`): in a folder of the system's own programs, or in the one that the Store keeps its aliases in. The names of the
/// folders are compared as Windows compares them, without regard to case, wherever the system is installed.
#[cfg(any(windows, any(test, test_support)))]
fn is_wsl_launcher(bash: &Path) -> bool {
    let lower = |part: &std::ffi::OsStr| part.to_string_lossy().to_ascii_lowercase();
    let Some(dir) = bash.parent() else { return false };
    dir.iter().any(|part| lower(part) == "windowsapps") || dir.file_name().is_some_and(|name| matches!(lower(name).as_str(), "system32" | "sysnative" | "syswow64"))
}

/// Whether a status line looks written for a POSIX shell, and so will not be read the way Claude Code reads it by a PowerShell or a `cmd` (`doctor` says so on Windows where no
/// bash was found for it): it begins with `bash`, `sh` or `jq` (the program, by whatever path and with or without `.exe`) or with a file that ends in `.sh`, or it names the person's
/// home as `~/` at the start of a word, a command substitution `$(`, the tool `jq` anywhere as a word, or a pipe `|`. A line that begins with `powershell`, `pwsh` or `cmd`, with a
/// `.ps1`, `.cmd` or `.bat` file, or with the call operator `&`, is written for the shells that Windows has, whatever it pipes or substitutes inside. It is a guess from the look of the
/// text and reads nothing else.
#[cfg(any(windows, any(test, test_support)))]
pub fn looks_posix(line: &str) -> bool {
    let first = first_word(line);
    let lower = first.to_ascii_lowercase();
    let stem = lower.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = stem.strip_suffix(".exe").unwrap_or(stem);
    if first == "&" || matches!(stem, "powershell" | "pwsh" | "cmd") || [".ps1", ".cmd", ".bat"].into_iter().any(|ending| stem.ends_with(ending)) {
        return false;
    }
    if matches!(stem, "bash" | "sh" | "jq") || stem.ends_with(".sh") {
        return true;
    }
    let home = line.match_indices("~/").any(|(at, _)| line[..at].chars().next_back().is_none_or(|before| before.is_whitespace() || matches!(before, '"' | '\'' | '=' | ':')));
    let jq = line.split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.'))).any(|word| word.eq_ignore_ascii_case("jq") || word.eq_ignore_ascii_case("jq.exe"));
    home || jq || line.contains("$(") || line.contains('|')
}

/// The first word of a line: what its first quote closes where it begins in one, else up to the first blank.
#[cfg(any(windows, any(test, test_support)))]
fn first_word(line: &str) -> &str {
    let line = line.trim_start();
    match line.chars().next() {
        Some(quote @ ('"' | '\'')) => line[1..].split(quote).next().unwrap_or(""),
        _ => line.split_whitespace().next().unwrap_or(""),
    }
}

/// The status line of the person that `looks_posix`, as it was saved (`ORIGINAL_FILE`), when there is one in the folder `usage`: what `doctor` tells on Windows.
#[cfg(any(windows, any(test, test_support)))]
pub fn posix_original(usage: &Path) -> Option<String> {
    original_command(usage).filter(|line| looks_posix(line))
}

/// Runs the status line command that the user had, with what Claude Code gave, and gives back what it printed, as
/// it was.
fn run_original(command: &str, input: &[u8]) -> Option<Vec<u8>> {
    run_original_within(command, input, ORIGINAL_MOST)
}

/// `run_original` for a limit that is given. A line that has not printed all it has by then is ended and is no line: None, as for a line that cannot be started, so that
/// what the bar says is the limits that Cursio has. What it printed when it ended in time is given back as it was, whatever its code.
pub fn run_original_within(command: &str, input: &[u8], limit: Duration) -> Option<Vec<u8>> {
    let (shell, line) = original_shell(command)?;
    run_line_in(&shell, &line, input, limit)
}

/// `run_original_within` for the shell and the line as it reads it, which `original_shell` chose.
fn run_line_in(shell: &Path, line: &str, input: &[u8], limit: Duration) -> Option<Vec<u8>> {
    // (It is told that it is inside Cursio's: see `statusline_command`.)
    let mut original = crate::os_exec::command(shell);
    original.args(crate::os_shell::command_args(shell));
    crate::os_shell::push_line(&mut original, shell, line);
    // A group of its own, so that a line that is given up on is ended with what it started.
    #[cfg(unix)]
    crate::os_process::own_group(&mut original);
    let mut child = original.env(INSIDE, "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let input = input.to_vec();
    // A thread gives it what it is to read, so that a command that prints before it has read all of it does not wait on us. It is not waited for: a line that
    // never reads what it was given leaves it at the end of its pipe, which breaks when the line is ended.
    std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    // Another reads what it prints, to the end of its pipe, and hands it over: the wait for it is the limit.
    let (sender, printed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        let _ = sender.send(bytes);
    });
    let began = Instant::now();
    let Ok(bytes) = printed.recv_timeout(limit) else {
        end_line(&mut child);
        return None;
    };
    // The end of its pipe is the end of the line, nearly always; one that closed it and goes on is given what is left of its time, and ended after it.
    while child.try_wait().ok().flatten().is_none() {
        if began.elapsed() >= limit {
            end_line(&mut child);
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Some(bytes)
}

/// Ends a line that has run out of its time, and what it started: its group, where the shell leads one, and then the shell, which is waited for.
fn end_line(child: &mut std::process::Child) {
    let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
    let _ = child.kill();
    let _ = child.wait();
}

/// A short word of what was told: `5h 24% · 7d 41%`.
fn status_line(limits: &Limits) -> String {
    let part = |label: &str, window: Option<Window>| window.map(|window| format!("{label} {}%", window.used.floor() as u32));
    [part("5h", limits.five_hour), part("7d", limits.week)].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
}

/// The profile of Cursio's store (`accounts`) that a Claude Code runs on, from the `CLAUDE_CONFIG_DIR` it was begun with (`config_dir`, which it hands on to the command of its status
/// line): the folder of a profile that the store has, however the variable names it (a link, a closing separator, the letters of a path on Windows: both are looked up on disk). A
/// Thread begins its Claude Code with that variable and keeps its limits in that folder (`acp::engine` `learn_allowance`); a Claude Code that a person runs in a Terminal pane on a
/// profile has the same variable, and this is how its status line finds the same folder (b3797). A folder that is no profile of the store (the person's own, or none: Claude Code on its
/// own login) is no account of the page of the accounts, and nothing is written into it.
pub fn account_of(accounts: &Path, config_dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let given = PathBuf::from(config_dir.filter(|dir| !dir.is_empty())?);
    let name = crate::accounts::valid_profile_name(given.file_name()?.to_str()?).ok()?;
    let profile = crate::accounts::profile_dir_in(accounts, Product::Claude, name);
    (fs::canonicalize(&given).ok()? == fs::canonicalize(&profile).ok()?).then_some(profile)
}

/// What `cursio statusline` prints for what Claude Code gave it on standard input: what it says of the limits is kept
/// (in `usage`, as the reading of the login it ran on, and in the folder of the account that Claude Code runs on, when it runs on one of the store's: `account_of`),
/// and then what the user's own status line prints when they had one (it is run with the same input, and
/// what it printed is passed on as it was), or else one short line of the limits. Whatever goes wrong, nothing is
/// printed and nothing is raised: this is run by Claude Code, whose status line it must not spoil.
pub fn statusline(input: &[u8], usage: &Path, account: Option<&Path>, now: i64) -> Vec<u8> {
    // What a Windows program pipes in can begin with the mark of a UTF-8 file, which is no JSON: it is taken off, as the hook takes it off (`hooks::read_report`).
    let input = crate::os_fs::without_mark(input);
    let told = parse_claude_statusline(&String::from_utf8_lossy(input)).map(|limits| Limits { seen_at: now, ..limits });
    if let Some(told) = &told {
        let _ = save_claude_on(usage, told, account, now);
        // The page of the accounts reads the bars of an account from its own folder (`accounts::probe_profile_limits`), where a Thread puts them too.
        if let Some(account) = account {
            let _ = save_claude(account, told, now);
        }
    }
    if let Some(printed) = original_command(usage).and_then(|command| run_original(&command, input)) {
        return printed;
    }
    told.map(|limits| status_line(&limits)).unwrap_or_default().into_bytes()
}

/// `cursio statusline`: the command that Claude Code's status line is set to run (`cursio hooks install claude --usage`).
pub fn statusline_command() -> i32 {
    // A status line that runs Cursio's (the user's own, put there by hand) inside Cursio's would be run inside itself
    // without end: what is run by Cursio's is told so, and prints nothing.
    if std::env::var_os(INSIDE).is_some() {
        return 0;
    }
    let mut input = Vec::new();
    // Run by hand there is no input to wait for.
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().take(1 << 20).read_to_end(&mut input);
    }
    // The account is in the environment that Claude Code gave the command (`CLAUDE_CONFIG_DIR`): this is where a Terminal pane's run had lost it, with only the one folder for everything told.
    let config_dir = crate::accounts::env_var(Product::Claude).and_then(std::env::var_os);
    let account = account_of(&crate::accounts::accounts_dir(), config_dir);
    let printed = statusline(&input, &usage_dir(), account.as_deref(), now());
    let mut out = std::io::stdout();
    let _ = out.write_all(&printed).and_then(|()| out.flush());
    0
}

// ---- what is shown ------------------------------------------------------------------------

/// What the agents that have told have said of their limits, as it was read last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub claude: Option<Limits>,
    pub codex: Option<Limits>,
    /// What Antigravity said when it was asked (`antigravity_ask`): it tells nothing of itself.
    pub antigravity: Option<Limits>,
    /// What the unified Cursor Agent said when it was asked (`cursor_ask`): it tells nothing of itself either.
    pub cursor: Option<Limits>,
    /// What Grok said when its own command was asked for the limits of the plan (`usage_ask`).
    pub grok: Option<Limits>,
    /// What omp said when its own command was asked for them (`usage_ask`).
    pub omp: Option<Limits>,
}

impl Shown {
    /// What the agent of this name (as the sessions' panel and the rail call it) said, when it has.
    pub fn of(&self, name: &str) -> Option<&Limits> {
        match Product::named(name)? {
            Product::Claude => self.claude.as_ref(),
            Product::Codex => self.codex.as_ref(),
            Product::Antigravity => self.antigravity.as_ref(),
            Product::Cursor => self.cursor.as_ref(),
            Product::Grok => self.grok.as_ref(),
            Product::Omp => self.omp.as_ref(),
            _ => None,
        }
    }

    /// The slot of the agent of this name (what `of` finds it in): none for an agent that has no slot.
    fn slot(&mut self, name: &str) -> Option<&mut Option<Limits>> {
        Some(match Product::named(name)? {
            Product::Claude => &mut self.claude,
            Product::Codex => &mut self.codex,
            Product::Antigravity => &mut self.antigravity,
            Product::Cursor => &mut self.cursor,
            Product::Grok => &mut self.grok,
            Product::Omp => &mut self.omp,
            _ => return None,
        })
    }

    /// Puts what the agent of this name said in its slot (what `of` finds it in). An agent that has no slot is not put anywhere.
    fn put(&mut self, name: &str, told: Limits) {
        if let Some(slot) = self.slot(name) {
            *slot = Some(told);
        }
    }

    /// Empties the slot of the agent of this name: what it told is not known any more (it is not a reading of zero).
    fn clear(&mut self, name: &str) {
        if let Some(slot) = self.slot(name) {
            *slot = None;
        }
    }

    /// Whether a window that is held ran out after `since` and no later than `now`: the moment that a ring, a line, a card or a page that says it has a window less to say (`said_by` leaves out a window at the
    /// second of its reset). A window that ran out before `since` was one that was drawn no more already.
    pub fn reset_between(&self, since: i64, now: i64) -> bool {
        [&self.claude, &self.codex, &self.antigravity, &self.cursor, &self.grok, &self.omp]
            .into_iter()
            .flatten()
            .any(|told| [told.five_hour, told.week, told.month].into_iter().flatten().any(|window| window.resets_at > since && window.resets_at <= now))
    }
}

/// `Shown::reset_between` for what the feed holds now, which a window asks once a tick of its own so that what it draws of a plan is drawn again at the moment that a window runs out, and not at the
/// next read of the limits.
pub fn reset_between(since: i64, now: i64) -> bool {
    shown().reset_between(since, now)
}

/// Whether the agent of this name can tell how much of its plan is used at all: Claude Code and Codex are the two whose limits are read here (`Shown`),
/// the others have no numbers to show, and the list of agents says so (`fix186` t6, b766). It says what the code can read, not whether the agent has told yet.
/// The name is looked up as every name of an agent is (`vendors::by_name`): what an agent says it is in `initialize` (`Claude Agent 0.99.0`) is Claude Code's card,
/// and `Product::named` knows only the names of the catalogue.
pub fn tells_plan_usage(name: &str) -> bool {
    matches!(crate::vendors::by_name(name), Some(crate::vendors::VendorId::Claude | crate::vendors::VendorId::Codex))
}

/// Whether the window reads how much of the plan of the agent of this name is used, from the agent's files or from its own answer when it is asked (the slots of `Shown`): the two of
/// `tells_plan_usage`, whose accounts have bars and whose full plan offers another agent, and Antigravity, Cursor Agent, Grok and omp, whose numbers the line under the field shows.
/// The list of agents says by it what an agent does not tell, so that a row never says of an agent whose numbers the window reads that it tells none. Like `tells_plan_usage`, it
/// says what the code can read and not whether the agent has told yet, and it looks the name up as every name of an agent is (`vendors::by_name`).
pub fn reads_plan_usage(name: &str) -> bool {
    let told = || Some(Limits::default());
    let every_slot = Shown { claude: told(), codex: told(), antigravity: told(), cursor: told(), grok: told(), omp: told() };
    crate::vendors::by_name(name).is_some_and(|card| every_slot.of(card.spec().display_name).is_some())
}

/// Reads what both of them have told, now, of the logins that are in use (`logins`). Slow (it reads files): not for a thread that draws. What Codex itself said when it was asked (`codex_ask`, the sign on the card)
/// stands beside what its files say, and the newer of the two is Codex's.
fn read(now: i64, logins: &Logins) -> Shown {
    let claude = read_claude_for(&usage_dir(), now, logins);
    let from_files = codex_files(now, logins);
    let codex = newer(from_files, codex_ask::asked(now), now);
    Shown {
        claude,
        codex,
        antigravity: antigravity_ask::asked(now),
        cursor: cursor_ask::asked(now),
        grok: usage_ask::asked(usage_ask::Which::Grok, now),
        omp: usage_ask::asked(usage_ask::Which::Omp, now),
    }
}

/// What Claude Code told of the login in use. The file holds the reading of the account that told last, whole, and another account's windows are not this one's (`login::belongs`), however alike the two
/// plans are. What an account told is kept in its own folder too (the status line and a Thread's engine put it there), so the account in use has its last reading to show where the file names another
/// (the person turned to it, or a Thread of another account told last), as Codex has its own sessions: the later of the two is its.
fn read_claude_for(usage: &Path, now: i64, logins: &Logins) -> Option<Limits> {
    read_claude_in(usage, login::store().as_deref(), now, logins.of(Product::Claude.name()))
}

/// `read_claude_for` with the store of accounts (none where nothing is known of it) and the login in use handed in: a test has a store and a login of its own.
fn read_claude_in(usage: &Path, store: Option<&Path>, now: i64, in_use: Option<&str>) -> Option<Limits> {
    let shared = read_claude_of(usage, now).and_then(|(told, whose)| login::belongs(whose.as_deref(), in_use).then_some(told));
    let own = store.zip(in_use).and_then(|(base, login)| claude_in_account_folder(base, login, now));
    newer(shared, own, now)
}

/// What Claude Code told on the account `login` of the store in `base`, as its own folder keeps it, which is one account's by where it is. None for the person's own login, which has no folder in the store.
fn claude_in_account_folder(base: &Path, login: &str, now: i64) -> Option<Limits> {
    if login == OWN_LOGIN {
        return None;
    }
    let folder = crate::accounts::profile_dir_in(base, Product::Claude, login);
    read_claude_of(&folder, now).map(|(told, _)| told)
}

/// What the rollout files of Codex say, when the sessions that are read are those of the login in use: the folder of a profile is its login's alone (`login::home_is_in_use`).
fn codex_files(now: i64, logins: &Logins) -> Option<Limits> {
    let homes = crate::sessions::Homes::here()?;
    let in_use = logins.of(Product::Codex.name());
    if !login::home_is_in_use(&crate::accounts::accounts_dir(), Product::Codex, &homes.codex, in_use) {
        return None;
    }
    newest_codex(&homes.codex.join("sessions"), now)
}

/// Puts what the last run kept (`last`) and what Claude Code's file says in the feed, before the first look: the lines of the agents that told then stand at once, with the age of their numbers. What was
/// read or answered before this ran is later than what was kept, and stays; the first read and the first answers take the place of the rest. Only what the logins in use told is taken: a run on another
/// login than the last one's starts with nothing of the last one's.
fn seed(feed: &Mutex<Feed>, usage: &Path, now: i64, logins: &Logins) {
    let mut first = last::kept(usage, now, logins);
    first.claude = read_claude_for(usage, now, logins);
    let mut feed = lock(feed);
    feed.settle(logins);
    let second = std::mem::take(&mut feed.shown);
    feed.shown = newest(first, second, now);
}

/// The feed is seeded once, at the first look at it, and never in a test (a test has a feed of its own, and the person's folder is not its business).
#[cfg(not(any(test, test_support)))]
static SEEDED: std::sync::Once = std::sync::Once::new();

/// Whether the limits are to be read again: Cursio is in front, none is being read, and the last was `EVERY` ago.
pub fn due(front: bool, reading: bool, last: Option<Instant>, now: Instant) -> bool {
    front && !reading && last.is_none_or(|last| now.saturating_duration_since(last) >= EVERY)
}

struct Feed {
    shown: Shown,
    /// Whose readings `shown` holds, agent by agent (`login`): the login that each was on when the feed was last settled.
    logins: Logins,
    last: Option<Instant>,
    reading: bool,
}

impl Feed {
    const fn empty() -> Feed {
        Feed {
            shown: Shown { claude: None, codex: None, antigravity: None, cursor: None, grok: None, omp: None },
            logins: Logins::none(),
            last: None,
            reading: false,
        }
    }

    /// Takes `logins` for the logins in use. What the feed holds of an agent whose login moved is what the login that was left told, and it is let go of (an agent that tells nothing of the new login
    /// shows nothing, not the old numbers under a new name). Says which agents moved, for what is kept beside the feed (`forget_asked`).
    fn settle(&mut self, logins: &Logins) -> Vec<&'static str> {
        let moved = self.logins.settle_to(logins);
        for name in &moved {
            self.shown.clear(name);
        }
        moved
    }

    /// Takes what the agent `name` answered when it was asked: it takes the place of what the feed holds of that agent unless that was told later by the clock `now` (`newer`), as a reading of the files that came
    /// in while the question was out is. A held reading that says a time that no clock could have told yet (the clock stepped back since) is not the later one.
    fn answered(&mut self, name: &str, told: Limits, now: i64) {
        if let Some(slot) = self.shown.slot(name) {
            *slot = newer(slot.take(), Some(told), now);
        }
    }

    /// What the feed holds of the agent `who`, when it is of the account that a Thread runs on (`feed_is_of`).
    fn reading_on(&self, who: &str, account: Option<&str>) -> Option<Limits> {
        self.logins.is_on(who, account).then(|| self.shown.of(who).cloned()).flatten()
    }
}

/// Lets go of what was asked of an agent, and of what came of it, for the login that was left (`Feed::settle`): its answer, a failure that was said of it, what its place says it came to and when it was last
/// asked. Until the login now in use is asked (the window does it at its next tick) the agent shows nothing, which is "not known", and not the numbers of the other account.
fn forget_asked(name: &str) {
    match Product::named(name) {
        Some(Product::Codex) => codex_ask::forget(),
        Some(Product::Antigravity) => antigravity_ask::forget(),
        Some(Product::Cursor) => cursor_ask::forget(),
        Some(Product::Grok) => usage_ask::forget(usage_ask::Which::Grok),
        Some(Product::Omp) => usage_ask::forget(usage_ask::Which::Omp),
        _ => {}
    }
    at_hand::forget(name);
}

/// What was read last, for whoever shows it, and when: the sessions' panel and the rail read it from here, and whichever of them
/// asks first in a minute has it read.
static FEED: Mutex<Feed> = Mutex::new(Feed::empty());
/// Whether Cursio is the app in front: the rail, which has to know, says it (see `rail_ui`).
static FRONT: AtomicBool = AtomicBool::new(false);

fn feed() -> std::sync::MutexGuard<'static, Feed> {
    lock(&FEED)
}

/// A feed's lock, taken also when a thread that held it panicked: what it holds is a few plain fields, and a panic in one read must not end the reading of the limits for all.
fn lock(feed: &Mutex<Feed>) -> std::sync::MutexGuard<'_, Feed> {
    feed.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn set_front(front: bool) {
    FRONT.store(front, Ordering::Relaxed);
}

pub fn in_front() -> bool {
    FRONT.load(Ordering::Relaxed)
}

/// What was read last (and, in a build for a test, what a test asked Codex, Antigravity, Cursor Agent, Grok or omp for beside it: `codex_ask::beside`). Before anything was read it is what the last run kept
/// (`seed`), so that the first look has the lines of the agents that told then.
pub fn shown() -> Shown {
    #[cfg(not(any(test, test_support)))]
    SEEDED.call_once(|| seed(&FEED, &usage_dir(), clock().0, &Logins::now()));
    let shown = feed().shown.clone();
    #[cfg(any(test, test_support))]
    let shown = usage_ask::beside(cursor_ask::beside(antigravity_ask::beside(codex_ask::beside(shown))));
    shown
}

/// Whether what the feed holds of the agent `who` is of the account that a Thread of it runs on (`account`: what its run says, `Said::account`, the name of the folder of its profile and empty for the person's
/// own login; none for a program that told nothing of it, which is taken to be on the account in use, as before accounts were told apart). The feed holds what the account in use told and of no other
/// (`Feed::settle`), so a Thread that was begun on another account, and not again on this one, has nothing of its own in it: not the numbers, and not the time at which a window resets. A build for a test has
/// no feed of its own to settle (it never writes the shared one), and what it holds beside it are the answers of the agents that it asked, which are of the login in use: so it asks the store that the test named.
pub fn feed_is_of(who: &str, account: Option<&str>) -> bool {
    #[cfg(not(any(test, test_support)))]
    {
        feed().logins.is_on(who, account)
    }
    #[cfg(any(test, test_support))]
    {
        Logins::now().is_on(who, account)
    }
}

/// What the agent `who` told, for the Thread that runs on `account` (`feed_is_of`): what the feed holds when it is of that account, and nothing where it is of another, which is not known and is
/// not a reading of zero either. The readings and the logins that they are of are looked at together (one lock), so that an account that moves between the two looks is not told of by the one and read by the other.
pub fn shown_on(who: &str, account: Option<&str>) -> Option<Limits> {
    #[cfg(not(any(test, test_support)))]
    {
        SEEDED.call_once(|| seed(&FEED, &usage_dir(), clock().0, &Logins::now()));
        feed().reading_on(who, account)
    }
    #[cfg(any(test, test_support))]
    {
        feed_is_of(who, account).then(|| shown().of(who).cloned()).flatten()
    }
}

/// Reads the limits now, if they are due (see `due`): what a thread that is not the window's does. `None` when they
/// were not due; else what was found, which is also what `shown` says from now on.
pub fn poll() -> Option<Shown> {
    let logins = Logins::now();
    let now = now();
    let found = poll_at(&FEED, in_front(), &logins, now, || read(now, &logins))?;
    // What the agents that are asked said is kept for the first look of the next run (`last`), with the login each was told on; a file that cannot be written is no harm. A login that moved while the read
    // went on (an account was switched in another window) has its numbers left out: they are not kept beside what the new login told.
    #[cfg(not(any(test, test_support)))]
    let _ = last::keep(&usage_dir(), &last::unmoved(&found, &logins, &Logins::now()), &logins);
    Some(found)
}

/// The store of accounts was written, so an agent may be on another login than the feed last read: the next look reads at once (`wanted`) and lets go of what the login that was left told, instead of
/// showing it for up to a minute under the name of the new one. A test never moves the shared feed.
pub fn accounts_moved() {
    #[cfg(not(any(test, test_support)))]
    nudge(&FEED);
    #[cfg(any(test, test_support))]
    MOVED.with(|moved| moved.set(moved.get() + 1));
}

/// How many times the test's own thread told the feed that the accounts moved: a test cannot see the shared feed be nudged, so it counts the telling (`moved_tests`).
#[cfg(any(test, test_support))]
thread_local! {
    pub static MOVED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Makes the next look at `feed` read at once.
fn nudge(feed: &Mutex<Feed>) {
    lock(feed).last = None;
}

/// `poll` with no logins known, as the tests of the feed before logins were named take it.
#[cfg(any(test, test_support))]
fn poll_in(feed: &Mutex<Feed>, front: bool, read: impl FnOnce() -> Shown) -> Option<Shown> {
    poll_for(feed, front, &Logins::none(), read)
}

/// `poll_at` by the clock of the machine, for the tests of the feed whose readings are all in the past of it.
#[cfg(any(test, test_support))]
fn poll_for(feed: &Mutex<Feed>, front: bool, logins: &Logins, read: impl FnOnce() -> Shown) -> Option<Shown> {
    poll_at(feed, front, logins, now(), read)
}

/// `poll` on a feed that is handed in, with the answer to whether the window is in front, the logins that are in use, the time `now` that the readings are put in order by (`fresh`: the time of the read) and the read
/// itself: a test has a feed, a clock and a read of its own. Before the read, the feed is settled to the logins (`Feed::settle`), and what an agent whose login moved was asked, and said, is let go of in the
/// same way (`forget_asked`), so that the read finds nothing of the login that was left.
fn poll_at(feed: &Mutex<Feed>, front: bool, logins: &Logins, now: i64, read: impl FnOnce() -> Shown) -> Option<Shown> {
    let moved = {
        let mut feed = lock(feed);
        if !due(front, feed.reading, feed.last, Instant::now()) {
            return None;
        }
        feed.reading = true;
        feed.last = Some(Instant::now());
        feed.settle(logins)
    };
    // The mark that a read is under way is taken back when the read is left, by its end or by a panic in it (b4927): `due` never says yes while it is set, so a mark that stayed ended the reading
    // of the limits until the program was started afresh.
    struct Free<'a>(&'a Mutex<Feed>);
    impl Drop for Free<'_> {
        fn drop(&mut self) {
            lock(self.0).reading = false;
        }
    }
    let found = {
        let _free = Free(feed);
        for name in moved {
            forget_asked(name);
        }
        read()
    };
    // What the window asked of an agent lives in the feed and in nothing else (`last` keeps it for the next run): a read that finds nothing of an agent, or what is older, leaves what the feed had of it, which
    // is old by its own age. What is older is told by the clock `now` (`fresh`): a reading that says a time that no clock could have told yet, because the clock stepped back since, is older than a read that came
    // after the step. A window that has reset since is not shown whatever the feed holds (`said_by`). Claude Code's file is what it says and is read whole each time.
    let mut held = lock(feed);
    let claude = found.claude.clone();
    let found = Shown { claude, ..newest(std::mem::take(&mut held.shown), found, now) };
    held.shown = found.clone();
    Some(found)
}

/// What the agent of this name has said of its limits, as `Said`, when it has told.
pub fn said_for(name: &str) -> Option<Said> {
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    if let Some(said) = told_in_test_for(name) {
        return Some(said);
    }
    let shown = shown();
    let told = shown.of(name)?;
    said_by(told, clock().0, offset_at)
}

/// As `said_for`, for the Thread that runs on `account` (`feed_is_of`): what the agent told of the account in use where the Thread is on it, and nothing where it is on another (not known, and not a
/// reading of zero). What a test says that the agent told (`told_in_test`) is the account in use's, as what the feed holds is.
pub fn said_on(name: &str, account: Option<&str>) -> Option<Said> {
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    if let Some(said) = told_in_test_for(name) {
        return feed_is_of(name, account).then_some(said);
    }
    said_by(&shown_on(name, account)?, clock().0, offset_at)
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
thread_local! {
    /// What a test says that agents have told, in the place of what was read (`told_in_test`), one entry for each agent. It is the thread of the test's, so that
    /// no test is shown what another made up, and the shared feed (which the card and the rail read from) is never written by a test.
    static TOLD_IN_TEST: std::cell::RefCell<Vec<(Product, Said)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What `told_in_test` hands back: while it is held, `said_for` says what the test said for that agent; when it is dropped, it is as before for that agent.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub struct TestTold(Product);

#[cfg(all(any(test, test_support), feature = "offscreen"))]
impl Drop for TestTold {
    fn drop(&mut self) {
        TOLD_IN_TEST.with(|told| told.borrow_mut().retain(|(known, _)| *known != self.0));
    }
}

/// For a window that draws what an agent has told, looked at with and without it: `said_for(name)` says `said` for the agent of this
/// name (and nothing for another, unless the test told for that one too) until what this returns is dropped.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn told_in_test(name: &str, said: Said) -> TestTold {
    let product = Product::named(name).expect("a name that the card and the rail know an agent by");
    TOLD_IN_TEST.with(|told| {
        let mut told = told.borrow_mut();
        told.retain(|(known, _)| *known != product);
        told.push((product, said));
    });
    TestTold(product)
}

#[cfg(all(any(test, test_support), feature = "offscreen"))]
fn told_in_test_for(name: &str) -> Option<Said> {
    let product = Product::named(name)?;
    TOLD_IN_TEST.with(|told| told.borrow().iter().find(|(known, _)| *known == product).map(|(_, said)| said.clone()))
}

/// What the card of an agent on the rail says of its own windows, in one line: `5h 42% · week 15%`, and that it is old
/// when it is. `None` when the agent has not told, which is no line at all.
pub fn line_for(name: &str) -> Option<String> {
    Some(said_for(name)?.brief())
}

/// Whether a read of the limits is due, and has not been started.
pub fn wanted() -> bool {
    let feed = feed();
    due(in_front(), feed.reading, feed.last, Instant::now())
}

// ---- how it is said -----------------------------------------------------------------------

/// How a window is going against its time: under what it would be if it were used evenly, about on it, or over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Under,
    On,
    Over,
}

/// The used share of a window of `span` seconds against the share of its time that has passed.
pub fn pace(window: Window, span: i64, now: i64) -> Pace {
    let left = (window.resets_at - now).clamp(0, span.max(1));
    let passed = 100.0 * (span.max(1) - left) as f32 / span.max(1) as f32;
    if window.used > passed + SLACK {
        Pace::Over
    } else if window.used + SLACK < passed {
        Pace::Under
    } else {
        Pace::On
    }
}

/// How long until it resets: `2h 10m`, `35m`, `3d 4h`, `1h`; `now` when it is time. Less than a minute is a minute.
pub fn reset_in(window: Window, now: i64) -> String {
    let left = window.resets_at - now;
    if left <= 0 {
        return "now".to_string();
    }
    // To the minute: seconds in a countdown are wrong by the time it is read.
    crate::elapsed::span_fine((left as u64 / 60).max(1) * 60)
}

/// When it resets on the clock of the user, which is `offset` seconds ahead of UTC: `17:00` today, the day and the time
/// another day (`Thu 09:00`).
#[cfg(any(test, test_support))]
pub fn reset_clock(at: i64, now: i64, offset: i64) -> String {
    reset_clock_by(at, now, |_| offset)
}

/// As `reset_clock`, where the offset of the user's clock is asked for at each of the two moments (`offset_at`): a reset that comes after the clock changes (summer time) is said on the clock
/// of its own day, and not an hour off on the one of today (b4927).
pub fn reset_clock_by(at: i64, now: i64, offset_at: impl Fn(i64) -> i64) -> String {
    let (at_clock, now_clock) = (at + offset_at(at), now + offset_at(now));
    let (day, today) = (at_clock.div_euclid(86_400), now_clock.div_euclid(86_400));
    let of_day = at_clock.rem_euclid(86_400);
    let clock = format!("{:02}:{:02}", of_day / 3600, of_day % 3600 / 60);
    if day == today {
        return clock;
    }
    // The rail draws this beside words that are in the language of the window, so the day is too (as `Zone::show` and the Subscriptions page say it).
    let days = [tr!("Sun"), tr!("Mon"), tr!("Tue"), tr!("Wed"), tr!("Thu"), tr!("Fri"), tr!("Sat")];
    format!("{} {clock}", days[(day + 4).rem_euclid(7) as usize])
}

/// One window, as it is said.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// How much is used, as a whole number (a figure with a fraction is cut: 23.9 is 23).
    pub percent: u32,
    /// How much of the bar is full, from 0 to 1.
    pub fill: f32,
    pub pace: Pace,
    /// How long until it resets, and when on the clock.
    pub resets_in: String,
    pub at: String,
}

impl Part {
    /// The figure that a bar says: how much is used, or how much is left where the person asked the bars to say that (`showing_left`). The rules that go by how much is used (the levels, the
    /// strip's order, the line that says a limit is near) read `percent` and never this.
    pub fn shown_percent(&self) -> u32 {
        if showing_left() { left_of(self) } else { self.percent }
    }

    /// How much of the bar is full, as `shown_percent` says it: the share that is used, or the share that is left.
    pub fn shown_fill(&self) -> f32 {
        if showing_left() { (1.0 - self.fill).clamp(0.0, 1.0) } else { self.fill }
    }
}

/// What a line of limits says, for the sessions' panel and the rail.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// Each named group's own windows. The compact line still ranks only the summary below.
    pub pools: Vec<(String, Said)>,
    pub five: Option<Part>,
    pub week: Option<Part>,
    /// The month's, where the plan has one (it stands in the week's place on Codex Free and Go).
    pub month: Option<Part>,
    /// The next reset on the clock: the 5 hours' when there is one, else the week's, else the month's.
    pub resets: Option<String>,
    /// When it is long since it was told: `as of 12m ago`.
    pub old: Option<String>,
}

/// What an agent's limits say at `now`, on a clock that is `offset` seconds ahead of UTC. A window that has reset is
/// not said; nothing when both have.
pub fn said(limits: &Limits, now: i64, offset: i64) -> Option<Said> {
    said_by(limits, now, |_| offset)
}

/// As `said`, where the offset of the user's clock is asked for at each moment it is needed (`reset_clock_by`).
pub fn said_by(limits: &Limits, now: i64, offset_at: impl Fn(i64) -> i64) -> Option<Said> {
    Some(said_live(limits.live(now)?, now, offset_at))
}

fn said_live(limits: Limits, now: i64, offset_at: impl Fn(i64) -> i64) -> Said {
    let part = |period: Period, window: Option<Window>| {
        window.map(|window| Part {
            percent: window.used.floor() as u32,
            fill: window.used / 100.0,
            pace: pace(window, period.span(), now),
            resets_in: reset_in(window, now),
            at: reset_clock_by(window.resets_at, now, &offset_at),
        })
    };
    let windows = |five, week, month| {
        let (five, week, month) = (part(Period::Five, five), part(Period::Week, week), part(Period::Month, month));
        let resets = five.as_ref().or(week.as_ref()).or(month.as_ref()).map(|part| part.at.clone());
        Said { five, week, month, resets, old: None, pools: Vec::new() }
    };
    let mut said = windows(limits.five_hour, limits.week, limits.month);
    said.old = (limits.seen_at > 0 && now - limits.seen_at > STALE).then(|| format!("{AS_OF}{}", crate::elapsed::ago((now - limits.seen_at).max(0) as u64)));
    said.pools = limits.pools.into_iter().map(|pool| (pool.name, windows(pool.five_hour, pool.week, pool.month))).collect();
    said
}

/// How the words of a plan's age begin (`as of 12m ago`, `Said::old`): a place that has the numbers beside them says the age alone (`Said::age`).
const AS_OF: &str = "as of ";

impl Said {
    /// How long ago it was told, alone and where that is long ago: `12m ago`, the words of `old` without the `as of` that they begin with, for a place that stands them after a figure of their own.
    pub fn age(&self) -> Option<&str> {
        self.old.as_deref().map(|old| old.strip_prefix(AS_OF).unwrap_or(old))
    }

    /// The windows, each as a few words, with a word where one is going faster than its time (where there are no
    /// colours to say it in): `5h 42%`, `week 15%`.
    fn windows(&self) -> Vec<String> {
        let part = |label: &str, part: &Option<Part>| {
            part.as_ref().map(|part| {
                let over = if part.pace == Pace::Over { " (over pace)" } else { "" };
                // Said in a word only where it is not what is used: the line is for scripts and the rail's tips, and what it always said stays as it was.
                if showing_left() { format!("{label} {}% left{over}", part.shown_percent()) } else { format!("{label} {}%{over}", part.percent) }
            })
        };
        [part("5h", &self.five), part("week", &self.week), part("month", &self.month)].into_iter().flatten().collect()
    }

    /// The windows alone, and that they are old when they are: `5h 42% · week 15%`.
    pub fn brief(&self) -> String {
        let mut words = self.windows();
        words.extend(self.old.clone());
        words.join(" \u{b7} ")
    }
}

// ---- how much is left ---------------------------------------------------------------------

/// One window that was told, with the period it is of. The figure, its bar, its pace and its reset (`part`) stay with the window they are of, so that a place that draws one window of a plan
/// (the foot of the list, the line under the field, a ring) can say which one it is: `8%` of the week and `8%` of the 5 hours are not the same thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share<'a> {
    pub period: Period,
    pub part: &'a Part,
}

impl Said {
    /// What was told of this period, where it was told and has not reset.
    pub fn part(&self, period: Period) -> Option<&Part> {
        match period {
            Period::Five => self.five.as_ref(),
            Period::Week => self.week.as_ref(),
            Period::Month => self.month.as_ref(),
        }
    }

    /// The windows that were told, each with its period, in the order of the card: the 5 hours, the week, the month. A period that was not told is not there, and a window that was told and used
    /// nothing is (a figure of 0 is a figure).
    pub fn shares(&self) -> Vec<Share<'_>> {
        Period::ALL.into_iter().filter_map(|period| self.part(period).map(|part| Share { period, part })).collect()
    }

    /// The windows that were told, the one that is nearest to being used up first. It goes by what is USED, as the card says it (a whole percent), and never by what the bars say: the window that stops
    /// the work first is the same whether a person has the bars say used or left (`showing_left`). Windows that say the same figure keep the order of the card, so the 5 hours stand before the
    /// week and the week before the month, and the choice between two of them does not move with the clock until one of the figures does.
    pub fn ranked(&self) -> Vec<Share<'_>> {
        let mut shares = self.shares();
        shares.sort_by(|first, second| second.part.percent.cmp(&first.part.percent));
        shares
    }

    /// The window that is nearest to being used up, with its period: the one that stops the work first, and the one that the foot of the list, the line under the field, the chip and the tip say of
    /// the plan. The one rule for it (`ranked`); nothing when no window was told.
    pub fn pressing(&self) -> Option<Share<'_>> {
        self.ranked().into_iter().next()
    }
}

/// The window that is nearer to being used up: the one with the greater figure on the card, and the 5 hours when the two say the same (`Said::pressing`, with the period left out).
/// It is the one that stops the work first, so it is the one that "how much is left" is said of.
pub fn tightest(said: &Said) -> Option<&Part> {
    said.pressing().map(|share| share.part)
}

/// How much of a window is left, as a whole percent: a hundred less what the card says is used (`Part::percent` cuts a figure that has a
/// fraction), so that `5h 44%` there and `56% left` here are the one window said twice. Rounding what is left by itself would make a plan with
/// 44.6 used, which the card says is 44, say 55 left, and the two would not make a hundred.
fn left_of(part: &Part) -> u32 {
    100u32.saturating_sub(part.percent)
}

// ---- what the bars say: used, or left ---------------------------------------------------------

/// Whether every bar of a plan's limits says how much is LEFT and not how much is used (`limits_left`, b2780): one answer for every place that draws a window of a plan (the card of the plan,
/// the line under the field, the rail's card and its tip). It is set from the file when the window opens and when the file changes. In a test the answer is the thread's own, so that one
/// test's switch is never another's.
#[cfg(not(any(test, test_support)))]
static LEFT: AtomicBool = AtomicBool::new(false);

#[cfg(any(test, test_support))]
thread_local! {
    static LEFT_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the bars say what is left (see `LEFT`).
pub fn showing_left() -> bool {
    #[cfg(any(test, test_support))]
    {
        LEFT_IN_TEST.with(std::cell::Cell::get)
    }
    #[cfg(not(any(test, test_support)))]
    {
        LEFT.load(Ordering::Relaxed)
    }
}

/// What the file says now.
pub fn set_showing_left(on: bool) {
    #[cfg(any(test, test_support))]
    LEFT_IN_TEST.with(|left| left.set(on));
    #[cfg(not(any(test, test_support)))]
    LEFT.store(on, Ordering::Relaxed);
}

/// How much of the plan is left, for a list that picks an agent and for a chip beside the model: of the two windows the one that has less
/// left, `55% left`, and when it was told a while ago, in the words that the card and the rail use for that, `55% left, as of 12m ago`.
/// Nothing when no window is told.
pub fn left_words(said: &Said) -> Option<String> {
    let left = left_of(tightest(said)?);
    Some(match &said.old {
        Some(old) => format!("{left}% left, {old}"),
        None => format!("{left}% left"),
    })
}

/// What resting the pointer on `left_words` says: each window with what is left of it and when it resets, in the words of `reset_in` and
/// `reset_clock` (`5-hour: 92% left, resets in 31m (13:29). Weekly: 55% left, resets Tue 08:59`), and last that it is old when it is.
/// Nothing when no window is told.
pub fn left_tip(said: &Said) -> Option<String> {
    let five = said.five.as_ref().map(|part| format!("5-hour: {}% left, resets in {} ({})", left_of(part), part.resets_in, part.at));
    let week = said.week.as_ref().map(|part| format!("Weekly: {}% left, resets {}", left_of(part), part.at));
    let month = said.month.as_ref().map(|part| format!("Monthly: {}% left, resets {}", left_of(part), part.at));
    let windows: Vec<String> = [five, week, month].into_iter().flatten().collect();
    if windows.is_empty() {
        return None;
    }
    let mut tip = windows.join(". ");
    if let Some(old) = &said.old {
        let mut letters = old.chars();
        let first = letters.next().map(|letter| letter.to_uppercase().collect::<String>()).unwrap_or_default();
        tip.push_str(&format!(". {first}{}", letters.as_str()));
    }
    Some(tip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    const NOW: i64 = 1_790_000_000;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-limits-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn window(used: f32, resets_in: i64) -> Window {
        Window { used, resets_at: NOW + resets_in }
    }

    // ---- Claude Code

    #[test]
    fn claude_tells_both_windows_with_a_fraction_and_the_times_in_epoch_seconds() {
        let told = parse_claude_statusline(
            r#"{"session_id":"s","model":{"id":"x"},"workspace":{"current_dir":"/w"},
                "rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1738425600},
                               "seven_day":{"used_percentage":41.2,"resets_at":1738857600}}}"#,
        )
        .unwrap();
        assert_eq!(told.five_hour, Some(Window { used: 23.5, resets_at: 1_738_425_600 }));
        assert_eq!(told.week, Some(Window { used: 41.2, resets_at: 1_738_857_600 }));
        assert_eq!(told.plan, None);
    }

    #[test]
    fn claude_may_leave_a_window_out_and_whole_numbers_are_numbers() {
        let only_week = parse_claude_statusline(r#"{"rate_limits":{"seven_day":{"used_percentage":7,"resets_at":1738857600}}}"#).unwrap();
        assert_eq!(only_week.five_hour, None);
        assert_eq!(only_week.week, Some(Window { used: 7.0, resets_at: 1_738_857_600 }));
        let only_five = parse_claude_statusline(r#"{"rate_limits":{"five_hour":{"used_percentage":100,"resets_at":1738425600}}}"#).unwrap();
        assert!(only_five.week.is_none() && only_five.five_hour.is_some());
    }

    #[test]
    fn claude_says_nothing_for_who_is_not_a_subscriber_and_nothing_is_made_up_of_garbage() {
        for text in [
            "",
            "not json",
            "[]",
            "null",
            r#"{"session_id":"s"}"#,
            r#"{"rate_limits":null}"#,
            r#"{"rate_limits":{}}"#,
            r#"{"rate_limits":[1]}"#,
            r#"{"rate_limits":{"five_hour":{}}}"#,
            r#"{"rate_limits":{"five_hour":{"used_percentage":"a lot","resets_at":1}}}"#,
            r#"{"rate_limits":{"five_hour":{"used_percentage":5}}}"#,
            r#"{"rate_limits":{"five_hour":{"used_percentage":5,"resets_at":-4}}}"#,
            r#"{"rate_limits":{"five_hour":{"used_percentage":null,"resets_at":1738425600}}}"#,
        ] {
            assert_eq!(parse_claude_statusline(text), None, "{text}");
        }
        // One window that is whole is enough, and the other being bad does not spoil it.
        let one = parse_claude_statusline(
            r#"{"rate_limits":{"five_hour":{"used_percentage":"x","resets_at":1},"seven_day":{"used_percentage":3,"resets_at":1738857600}}}"#,
        )
        .unwrap();
        assert!(one.five_hour.is_none() && one.week.is_some());
    }

    #[test]
    fn a_figure_out_of_range_is_what_the_agent_meant_at_the_end_of_it_and_a_time_in_milliseconds_is_taken_for_one() {
        let told = parse_claude_statusline(
            r#"{"rate_limits":{"five_hour":{"used_percentage":140,"resets_at":1738425600000},"seven_day":{"used_percentage":-3,"resets_at":1738857600}}}"#,
        )
        .unwrap();
        assert_eq!(told.five_hour, Some(Window { used: 100.0, resets_at: 1_738_425_600 }));
        assert_eq!(told.week.unwrap().used, 0.0);
    }

    #[test]
    fn a_window_that_has_reset_is_not_what_is_used_now() {
        let limits = Limits { pools: Vec::new(), five_hour: Some(window(80.0, -1)), week: Some(window(20.0, 3600)), month: None, seen_at: NOW, plan: None };
        let live = limits.live(NOW).unwrap();
        assert_eq!((live.five_hour, live.week), (None, Some(window(20.0, 3600))));
        assert_eq!(Limits { week: None, ..limits.clone() }.live(NOW), None, "both over: nothing");
        // At the very time of the reset it is over.
        assert_eq!(Limits { five_hour: Some(window(1.0, 0)), ..Limits::default() }.live(NOW), None);
    }

    // ---- Codex

    fn token_count(rates: &str, at: &str) -> String {
        format!(r#"{{"timestamp":"{at}","ordinal":7,"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"total_tokens":5}}}},"rate_limits":{rates}}}}}"#)
    }

    // 2026-10-12T10:00:00Z
    const TEN: i64 = 1_791_799_200;

    #[test]
    fn codex_tells_the_hours_as_primary_and_the_week_as_secondary_with_a_reset_time() {
        let line = token_count(
            r#"{"limit_id":"codex","limit_name":null,"primary":{"used_percent":42.5,"window_minutes":300,"resets_at":1791810000},
                "secondary":{"used_percent":15,"window_minutes":10080,"resets_at":1792400000},"credits":null,"plan_type":"pro"}"#,
            "2026-10-12T10:00:00.250Z",
        );
        let told = parse_codex_token_count(&line).unwrap();
        assert_eq!(told.five_hour, Some(Window { used: 42.5, resets_at: 1_791_810_000 }));
        assert_eq!(told.week, Some(Window { used: 15.0, resets_at: 1_792_400_000 }));
        assert_eq!(told.seen_at, TEN);
        assert_eq!(told.plan.as_deref(), Some("pro"));
    }

    #[test]
    fn codex_may_tell_how_long_until_the_reset_instead_and_that_is_from_the_time_of_the_event() {
        let line = token_count(
            r#"{"primary":{"used_percent":10,"window_minutes":300,"resets_in_seconds":7500},"secondary":{"used_percent":3,"resets_in_seconds":100000}}"#,
            "2026-10-12T10:00:00Z",
        );
        let told = parse_codex_token_count(&line).unwrap();
        assert_eq!(told.five_hour.unwrap().resets_at, TEN + 7500);
        assert_eq!(told.week.unwrap().resets_at, TEN + 100_000, "no length: by its place");
        // With no time of its own such an event cannot be put anywhere: the window is not told.
        let undated = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":10,"resets_in_seconds":60}}}}"#;
        assert_eq!(parse_codex_token_count(undated), None);
        // The time it was written to the file is what stands in for it.
        assert_eq!(codex_event(undated, TEN).unwrap().five_hour.unwrap().resets_at, TEN + 60);
    }

    #[test]
    fn a_window_is_told_by_its_length_before_its_place() {
        // An account with the week only: it comes as the first.
        let line = token_count(r#"{"primary":{"used_percent":60,"window_minutes":10080,"resets_at":1792400000},"secondary":null}"#, "2026-10-12T10:00:00Z");
        let told = parse_codex_token_count(&line).unwrap();
        assert_eq!(told.five_hour, None);
        assert_eq!(told.week, Some(Window { used: 60.0, resets_at: 1_792_400_000 }));
    }

    #[test]
    fn a_window_of_a_month_is_the_months_and_never_the_weeks() {
        // Codex on Free and Go: the one window it tells is 43,200 minutes. It stood in the week's place until the month had a place of its own.
        let line = token_count(r#"{"primary":{"used_percent":8,"window_minutes":43200,"resets_at":1793527200},"secondary":null,"plan_type":"free"}"#, "2026-10-12T10:00:00Z");
        let told = parse_codex_token_count(&line).unwrap();
        assert_eq!((told.five_hour, told.week), (None, None));
        assert_eq!(told.month, Some(Window { used: 8.0, resets_at: 1_793_527_200 }));
        assert_eq!(told.plan.as_deref(), Some("free"));
        // From three weeks up it is a month, from five days a week; the week's own length is untouched, and the lengths in between are told by their place.
        for (minutes, place_two, expected) in [(10_080, false, Period::Week), (20_159, false, Period::Week), (20_160, false, Period::Month), (43_200, true, Period::Month), (7_200, false, Period::Week), (300, true, Period::Five)] {
            assert_eq!(slot_of(Some(minutes as f64), usize::from(place_two)), expected, "{minutes} minutes");
        }
        assert_eq!(slot_of(Some(1440.0), 0), Period::Five, "a day with no neighbour is told by its place: the first");
        assert_eq!(slot_of(Some(1440.0), 1), Period::Week, "and the second is the longer");
        assert_eq!(slot_of(None, 0), Period::Five);
        // Said, it is counted against thirty days and has its own place after the week (a minute after it was told, twenty days before its reset: a third of the month is gone, and 8% used is under the pace).
        let said = super::said(&told, TEN + 60, 0).expect("a month that has not reset");
        assert!(said.five.is_none() && said.week.is_none() && said.month.is_some());
        assert_eq!(said.month.as_ref().map(|part| part.percent), Some(8));
        assert_eq!(said.brief(), "month 8%");
        assert_eq!(left_words(&said).as_deref(), Some("92% left"));
        assert!(left_tip(&said).unwrap().starts_with("Monthly: 92% left, resets "));
        assert!(said.resets.is_some(), "the next reset is the month's where it is the only window");
        // A month that has reset is not said.
        assert_eq!(super::said(&told, 1_793_527_201, 0), None);
    }

    #[test]
    fn what_the_app_server_says_of_the_limits_is_read_as_the_files_are_and_told_when_it_was_asked() {
        let answer: Value = serde_json::from_str(
            r#"{"rateLimits":{"limitId":"codex","limitName":null,"primary":{"usedPercent":42,"windowDurationMins":300,"resetsAt":1791810000},
                "secondary":{"usedPercent":15.5,"windowDurationMins":10080,"resetsAt":1792400000},"credits":null,"planType":"pro"},"rateLimitsByLimitId":null}"#,
        )
        .unwrap();
        let told = parse_codex_rate_limits_read(&answer, TEN).unwrap();
        assert_eq!(told.five_hour, Some(Window { used: 42.0, resets_at: 1_791_810_000 }));
        assert_eq!(told.week, Some(Window { used: 15.5, resets_at: 1_792_400_000 }));
        assert_eq!((told.seen_at, told.plan.as_deref()), (TEN, Some("pro")));
        // Both a month and a five hours, and an account with no window at all.
        let both: Value = serde_json::from_str(r#"{"rateLimits":{"primary":{"usedPercent":1,"windowDurationMins":300,"resetsAt":1791810000},"secondary":{"usedPercent":2,"windowDurationMins":43200,"resetsAt":1794400000}}}"#).unwrap();
        let told = parse_codex_rate_limits_read(&both, TEN).unwrap();
        assert_eq!((told.five_hour.is_some(), told.week.is_some(), told.month.is_some()), (true, false, true));
        let none: Value = serde_json::from_str(r#"{"rateLimits":{"primary":null,"secondary":null}}"#).unwrap();
        assert_eq!(parse_codex_rate_limits_read(&none, TEN), None);
        assert_eq!(parse_codex_rate_limits_read(&Value::Null, TEN), None);
        // A shape that is not what is expected is no data and no panic.
        for odd in [r#"[]"#, r#""text""#, r#"{"rateLimits":5}"#, r#"{"rateLimits":{"primary":{"usedPercent":"x","resetsAt":5}}}"#] {
            assert_eq!(parse_codex_rate_limits_read(&serde_json::from_str(odd).unwrap(), TEN), None, "{odd}");
        }
    }

    #[test]
    fn what_codex_said_when_asked_and_what_its_files_say_are_two_readings_and_the_later_is_codexs() {
        // The clock that `newer` puts the times by (`fresh`) stands a minute after the latest of them, so that every one is in reach of it and they are put in order as they say (the same facts as before the clock came in).
        let now = TEN + 60;
        let reading = |used: f32, seen_at: i64| Limits { five_hour: Some(Window { used, resets_at: TEN + 3000 }), seen_at, ..Limits::default() };
        assert_eq!(newer(Some(reading(10.0, TEN)), Some(reading(20.0, TEN + 5)), now).and_then(|told| told.five_hour).map(|window| window.used), Some(20.0), "the later wins");
        assert_eq!(newer(Some(reading(10.0, TEN + 9)), Some(reading(20.0, TEN + 5)), now).and_then(|told| told.five_hour).map(|window| window.used), Some(10.0), "even when the files are the later");
        assert_eq!(newer(Some(reading(10.0, TEN)), Some(reading(20.0, TEN)), now).and_then(|told| told.five_hour).map(|window| window.used), Some(20.0), "at one time, the one that was asked for");
        assert_eq!(newer(Some(reading(10.0, TEN)), None, now).map(|told| told.seen_at), Some(TEN));
        assert_eq!(newer(None, Some(reading(20.0, TEN)), now).map(|told| told.seen_at), Some(TEN));
        assert_eq!(newer(None, None, now), None);
    }

    #[test]
    fn the_merge_keeps_each_window_alone_and_a_month_with_the_rest() {
        let old = Limits { month: Some(Window { used: 30.0, resets_at: NOW + 1_000_000 }), five_hour: Some(window(10.0, 3600)), seen_at: NOW, ..Limits::default() };
        let new = Limits { month: Some(Window { used: 25.0, resets_at: NOW + 1_000_000 }), seen_at: NOW + 5, ..Limits::default() };
        let merged = merge(&old, new, NOW);
        assert_eq!(merged.month.map(|window| window.used), Some(30.0), "the same month keeps the most that was seen of it");
        assert_eq!(merged.five_hour.map(|window| window.used), Some(10.0), "and the window that the new one did not tell is kept");
    }

    #[test]
    fn codex_with_no_limit_says_null_and_that_is_no_data() {
        for rates in [
            "null",
            "{}",
            r#"{"primary":null,"secondary":null,"plan_type":"free"}"#,
            r#"{"primary":{"used_percent":"x","resets_at":5}}"#,
            r#"{"primary":{"resets_at":1791810000}}"#,
        ] {
            assert_eq!(parse_codex_token_count(&token_count(rates, "2026-10-12T10:00:00Z")), None, "{rates}");
        }
        for line in [
            "",
            "garbage",
            r#"{"type":"event_msg","payload":{"type":"agent_message","rate_limits":{"primary":{"used_percent":1,"resets_at":1791810000}}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#,
            r#"{"payload":null}"#,
        ] {
            assert_eq!(parse_codex_token_count(line), None, "{line}");
        }
    }

    #[test]
    fn the_time_of_an_event_is_read_as_the_rfc_3339_it_is() {
        assert_eq!(rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(rfc3339("2026-10-12T10:00:00Z"), Some(TEN));
        assert_eq!(rfc3339("2026-10-12T10:00:00.999999Z"), Some(TEN));
        assert_eq!(rfc3339("2026-10-12T13:00:00+03:00"), Some(TEN));
        assert_eq!(rfc3339("2026-10-12T05:30:00-04:30"), Some(TEN));
        assert_eq!(rfc3339("2024-02-29T00:00:00Z"), Some(1_709_164_800), "a leap day");
        assert_eq!(rfc3339("2026-13-01T00:00:00Z"), None);
        assert_eq!(rfc3339("x"), None);
        assert_eq!(rfc3339(""), None);
    }

    /// A rollout file of Codex, written `modified` (`YYYYMMDDhhmm`, UTC): the minute is all the test needs, and only the order of the times of the files matters to it.
    fn rollout(dir: &Path, day: &str, name: &str, lines: &[String], modified: &str) -> PathBuf {
        let folder = dir.join("sessions/2026/10").join(day);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        let part = |from: usize, to: usize| modified[from..to].parse::<i64>().unwrap();
        let seconds = crate::zone::days_from_civil(part(0, 4), part(4, 6), part(6, 8)) * 86_400 + part(8, 10) * 3_600 + part(10, 12) * 60;
        crate::os_fs::set_modified(&path, std::time::UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap())).unwrap();
        path
    }

    fn rates(five: f32, week: f32, resets: i64) -> String {
        format!(
            r#"{{"primary":{{"used_percent":{five},"window_minutes":300,"resets_at":{resets}}},"secondary":{{"used_percent":{week},"window_minutes":10080,"resets_at":{}}}}}"#,
            resets + 500_000
        )
    }

    #[test]
    fn the_newest_rollout_that_has_a_limit_wins_and_its_last_event_is_the_one() {
        let dir = folder("newest");
        let soon = NOW + 7200;
        let null = token_count(r#"{"primary":null,"secondary":null}"#, "2026-10-12T09:00:00Z");
        rollout(
            &dir,
            "11",
            "rollout-2026-10-11T08-00-00-aaa.jsonl",
            &[token_count(&rates(10.0, 5.0, soon), "2026-10-11T08:30:00Z")],
            "202610110830",
        );
        rollout(
            &dir,
            "12",
            "rollout-2026-10-12T09-00-00-bbb.jsonl",
            &[
                token_count(&rates(20.0, 6.0, soon), "2026-10-12T09:10:00Z"),
                "not json at all".to_string(),
                token_count(&rates(33.0, 8.0, soon), "2026-10-12T09:50:00Z"),
                // A later event with no limit does not take what was said away: it is not an event that says any.
                null.clone(),
            ],
            "202610120955",
        );
        let told = newest_codex(&dir.join("sessions"), NOW).unwrap();
        assert_eq!(told.five_hour.unwrap().used, 33.0, "the last event of the newest file that has one");
        assert_eq!(told.week.unwrap().used, 8.0);
        assert_eq!(told.seen_at, rfc3339("2026-10-12T09:50:00Z").unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn newest_codex_caches_unchanged_tails_and_reads_again_when_a_file_grows_or_arrives() {
        let dir = folder("newest-tail-cache");
        let sessions = dir.join("sessions");
        let soon = TEN + 7200;
        for idx in 1..=5 {
            rollout(
                &dir,
                "12",
                &format!("rollout-2026-10-12T09-0{idx}-00-r{idx}.jsonl"),
                &[token_count(&rates(10.0 * idx as f32, idx as f32, soon), &format!("2026-10-12T09:0{idx}:00Z"))],
                &format!("20261012090{idx}"),
            );
        }
        let newest_path = sessions.join("2026/10/12/rollout-2026-10-12T09-05-00-r5.jsonl");
        let seen_five = rfc3339("2026-10-12T09:05:00Z").unwrap();

        // First poll reads the 5 newest rollout tails once.
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let first = newest_codex(&sessions, seen_five + 60).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 5);
        assert_eq!(first.five_hour.unwrap().used, 50.0);
        assert_eq!(first.seen_at, seen_five);
        assert!(said(&first, seen_five + 60, 0).unwrap().old.is_none());

        // Second poll with nothing changed on disk reads 0 tails, while `STALE` still triggers as `now` advances.
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let second = newest_codex(&sessions, seen_five + STALE + 120).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 0);
        assert_eq!(second, first);
        assert!(said(&second, seen_five + STALE + 120, 0).unwrap().old.is_some());

        // Appending a new event to the newest rollout changes its length: only that 1 file tail is re-read.
        {
            let mut file = OpenOptions::new().append(true).open(&newest_path).unwrap();
            writeln!(file, "{}", token_count(&rates(64.0, 9.0, soon), "2026-10-12T09:08:00Z")).unwrap();
        }
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let third = newest_codex(&sessions, seen_five + 300).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 1);
        assert_eq!(third.five_hour.unwrap().used, 64.0);

        // Adding a newer rollout file reads only the newly added file while the previous 4 in top-5 stay cached.
        rollout(
            &dir,
            "12",
            "rollout-2026-10-12T09-15-00-r6.jsonl",
            &[token_count(&rates(78.0, 12.0, soon), "2026-10-12T09:15:00Z")],
            "202610120915",
        );
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let fourth = newest_codex(&sessions, seen_five + 900).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 1);
        assert_eq!(fourth.five_hour.unwrap().used, 78.0);

        // A tail is cached by its time and its length together: a file that grew and has the time that it had is read again, and so is one that is as long as it was and has another time.
        let newest_path = sessions.join("2026/10/12/rollout-2026-10-12T09-15-00-r6.jsonl");
        let stamp = fs::metadata(&newest_path).unwrap().modified().unwrap();
        {
            let mut file = OpenOptions::new().append(true).open(&newest_path).unwrap();
            writeln!(file, "{}", token_count(&rates(81.0, 13.0, soon), "2026-10-12T09:16:00Z")).unwrap();
        }
        crate::os_fs::set_modified(&newest_path, stamp).unwrap();
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let fifth = newest_codex(&sessions, seen_five + 1000).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 1, "a file that grew is read again though its time is what it was");
        assert_eq!(fifth.five_hour.unwrap().used, 81.0);
        let rewritten = fs::read_to_string(&newest_path).unwrap().replace("\"used_percent\":81,", "\"used_percent\":82,");
        fs::write(&newest_path, rewritten).unwrap();
        crate::os_fs::set_modified(&newest_path, stamp + Duration::from_secs(60)).unwrap();
        CODEX_TAIL_READS.with(|reads| reads.set(0));
        let sixth = newest_codex(&sessions, seen_five + 1100).unwrap();
        assert_eq!(CODEX_TAIL_READS.with(std::cell::Cell::get), 1, "a file that is as long as it was is read again when its time is not the one it had");
        assert_eq!(sixth.five_hour.unwrap().used, 82.0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_with_a_cut_first_line_and_one_that_is_not_text_are_no_trouble_and_old_limits_are_dropped() {
        let dir = folder("rough");
        let soon = NOW + 3600;
        let sessions = dir.join("sessions");
        // Bigger than what is read, so that the first line that is read is cut: it is the filler, not an event.
        let filler = format!(r#"{{"type":"response_item","payload":{{"text":"{}"}}}}"#, "x".repeat(300_000));
        let cut = rollout(
            &dir,
            "12",
            "rollout-2026-10-12T08-00-00-cut.jsonl",
            &[token_count(&rates(11.0, 2.0, soon), "2026-10-12T07:00:00Z"), filler.clone(), filler.clone(), token_count(&rates(55.0, 9.0, soon), "2026-10-12T08:55:00Z")],
            "202610120900",
        );
        assert!(fs::metadata(&cut).unwrap().len() > TAIL, "the file is longer than the tail that is read");
        // The event that is out of reach is not what is told: the one at the end is.
        assert_eq!(newest_codex(&sessions, NOW).unwrap().five_hour.unwrap().used, 55.0);
        // A file that is binary, and newer.
        let binary = sessions.join("2026/10/12/rollout-2026-10-12T09-00-00-bin.jsonl");
        fs::write(&binary, [0u8, 159, 146, 150, b'\n', 255, 254, 0, b'r', b'a', b't', b'e', b'_', b'l', b'i', b'm', b'i', b't', b's']).unwrap();
        assert_eq!(newest_codex(&sessions, NOW).unwrap().five_hour.unwrap().used, 55.0, "the binary file says nothing");
        // A file that is empty, and a folder that has the name of a rollout.
        fs::write(sessions.join("2026/10/12/rollout-2026-10-12T09-30-00-empty.jsonl"), "").unwrap();
        fs::create_dir_all(sessions.join("2026/10/12/rollout-2026-10-12T09-40-00-dir.jsonl")).unwrap();
        assert!(newest_codex(&sessions, NOW).is_some());
        // Everything it said is in the past: none is told.
        assert_eq!(newest_codex(&sessions, NOW + 100_000_000), None);
        // Nothing there at all.
        assert_eq!(newest_codex(&dir.join("nowhere"), NOW), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn of_the_newest_files_the_event_that_was_told_last_wins_whichever_file_it_is_in() {
        let dir = folder("order");
        let soon = NOW + 3600;
        // The later file was written to last, but its limits are older than those of the file before it.
        rollout(&dir, "12", "rollout-2026-10-12T08-00-00-a.jsonl", &[token_count(&rates(70.0, 20.0, soon), "2026-10-12T09:40:00Z")], "202610120941");
        rollout(&dir, "12", "rollout-2026-10-12T09-00-00-b.jsonl", &[token_count(&rates(10.0, 1.0, soon), "2026-10-12T09:00:00Z")], "202610120945");
        assert_eq!(newest_codex(&dir.join("sessions"), NOW).unwrap().five_hour.unwrap().used, 70.0);
        let _ = fs::remove_dir_all(&dir);
    }

    // ---- what is kept of what Claude Code told

    fn told(five: f32, week: f32, seen_at: i64) -> Limits {
        Limits { pools: Vec::new(), five_hour: Some(window(five, 3600)), week: Some(window(week, 100_000)), month: None, seen_at, plan: None }
    }

    #[test]
    fn what_is_kept_reads_back_as_it_was_told_with_when() {
        let kept = told(23.5, 41.0, NOW);
        let back = parse_claude_statusline(&saved_text(&kept, None)).unwrap();
        assert_eq!(back, kept);
        let only = Limits { five_hour: None, ..kept };
        assert_eq!(parse_claude_statusline(&saved_text(&only, None)).unwrap(), only);
    }

    #[test]
    fn a_session_that_was_idle_does_not_take_back_what_another_has_told_since() {
        // Used only goes up in a window: the same window keeps the greater figure.
        let newer = told(40.0, 50.0, NOW);
        let stale = Limits { seen_at: NOW + 5, ..told(30.0, 45.0, NOW) };
        let merged = merge(&newer, stale.clone(), NOW);
        assert_eq!((merged.five_hour.unwrap().used, merged.week.unwrap().used), (40.0, 50.0));
        assert_eq!(merged.seen_at, NOW + 5);
        // A window that resets later is a newer one, whatever it says.
        let fresh = Limits { five_hour: Some(window(2.0, FIVE_HOURS)), ..told(0.0, 50.0, NOW + 9) };
        assert_eq!(merge(&newer, fresh, NOW).five_hour, Some(window(2.0, FIVE_HOURS)));
        // And one that resets sooner is an older one.
        let old = Limits { five_hour: Some(window(99.0, 60)), ..told(0.0, 50.0, NOW + 9) };
        assert_eq!(merge(&newer, old, NOW).five_hour, Some(window(40.0, 3600)));
        // A window that told nothing this time is kept while it is in the future, and not after.
        let week_only = Limits { five_hour: None, ..told(0.0, 60.0, NOW + 9) };
        assert_eq!(merge(&newer, week_only.clone(), NOW).five_hour, Some(window(40.0, 3600)));
        assert_eq!(merge(&newer, week_only, NOW + 4000).five_hour, None);
    }

    // ---- `cursio statusline`

    const TOLD: &str = r#"{"session_id":"s","workspace":{"current_dir":"/w"},"rate_limits":{"five_hour":{"used_percentage":23.9,"resets_at":1790003600},"seven_day":{"used_percentage":41.2,"resets_at":1790400000}}}"#;

    #[test]
    fn with_no_status_line_of_the_users_it_prints_one_short_line_and_keeps_what_it_was_told() {
        let dir = folder("line");
        let printed = statusline(TOLD.as_bytes(), &dir, None, NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), "5h 23% \u{b7} 7d 41%");
        let kept = read_saved(&dir.join(CLAUDE_FILE)).unwrap();
        assert_eq!(kept.seen_at, NOW);
        assert_eq!(kept.five_hour, Some(Window { used: 23.9, resets_at: 1_790_003_600 }));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(fs::metadata(dir.join(CLAUDE_FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // Nothing is left beside it.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // A message with no limits prints nothing, and leaves what is known alone.
        assert!(statusline(br#"{"session_id":"s"}"#, &dir, None, NOW + 60).is_empty());
        assert_eq!(read_saved(&dir.join(CLAUDE_FILE)).unwrap().seen_at, NOW);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn whatever_goes_wrong_it_prints_nothing_and_raises_nothing() {
        let dir = folder("wrong");
        assert!(statusline(b"", &dir, None, NOW).is_empty());
        assert!(statusline(b"\xff\xfe not json", &dir, None, NOW).is_empty());
        assert!(statusline(b"{\"rate_limits\": 4}", &dir, None, NOW).is_empty());
        assert!(!dir.join(CLAUDE_FILE).exists(), "nothing was told, so nothing is kept");
        // A place that cannot be written: the line is still printed.
        let file = dir.join("a-file");
        fs::write(&file, "x").unwrap();
        let printed = statusline(TOLD.as_bytes(), &file.join("under"), None, NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), "5h 23% \u{b7} 7d 41%");
        // A user's status line that is not a command is not run, nor is one that is Cursio's own (it would be a loop).
        fs::write(dir.join(ORIGINAL_FILE), r#"{"type":"static","command":"echo no"}"#).unwrap();
        assert_eq!(String::from_utf8(statusline(TOLD.as_bytes(), &dir, None, NOW)).unwrap(), "5h 23% \u{b7} 7d 41%");
        fs::write(dir.join(ORIGINAL_FILE), r#"{"type":"command","command":"'/Applications/Cursio.app/Contents/MacOS/cursio' statusline"}"#).unwrap();
        assert_eq!(String::from_utf8(statusline(TOLD.as_bytes(), &dir, None, NOW)).unwrap(), "5h 23% \u{b7} 7d 41%");
        fs::write(dir.join(ORIGINAL_FILE), "{ not json").unwrap();
        assert_eq!(String::from_utf8(statusline(TOLD.as_bytes(), &dir, None, NOW)).unwrap(), "5h 23% \u{b7} 7d 41%");
        let _ = fs::remove_dir_all(&dir);
    }

    /// A Claude Code that a person runs in a Terminal pane on a profile of the store has `CLAUDE_CONFIG_DIR` set to the profile's folder, and its status line is run with it (b3797): what it tells
    /// reaches that folder as well as the shared one, which is where the page of the accounts reads the bars of an account from. Before, the command wrote the shared folder alone, and the
    /// account of a Terminal pane had no bars until a Thread ran on it. The report is a stand-in's (the words Claude Code writes on the standard input of the command), never a real run.
    #[test]
    fn a_status_line_run_on_a_profile_of_the_store_gives_that_account_its_bars() {
        let store = folder("account-store");
        let work = crate::accounts::add_in(&store, Product::Claude, "work", NOW).unwrap();
        crate::accounts::add_in(&store, Product::Claude, "spare", NOW).unwrap();
        let usage = store.join("usage");
        // The variable as a person's shell has it, with a separator at the end: the same folder.
        let account = account_of(&store, Some(format!("{}{}", work.dir.display(), std::path::MAIN_SEPARATOR).into()));
        assert_eq!(account.as_deref(), Some(work.dir.as_path()), "the folder of a profile is the account");
        let printed = statusline(TOLD.as_bytes(), &usage, account.as_deref(), NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), "5h 23% \u{b7} 7d 41%", "what is printed does not change");
        let bars = |name: &str| {
            let listed = crate::accounts::list_in(&store, Some(Product::Claude), NOW);
            listed.iter().find(|item| item.profile == name).map(|item| (item.five_hour_pct, item.seven_day_pct))
        };
        assert_eq!(bars("work"), Some((Some(24), Some(41))), "the account that the status line ran on has its bars");
        assert_eq!(bars("spare"), Some((None, None)), "another account has none that it was not told");
        assert!(read_saved(&usage.join(CLAUDE_FILE)).is_some(), "the shared folder has it still");
        // A folder that is no profile of the store is no account, and none is written into it: the person's own, one that the store has not, none at all, nothing said.
        let own = folder("account-own");
        for given in [Some(own.clone().into_os_string()), Some(store.join("claude").join("gone").into_os_string()), Some(std::ffi::OsString::new()), None] {
            assert_eq!(account_of(&store, given.clone()), None, "{given:?} is no account of the store");
        }
        statusline(TOLD.as_bytes(), &usage, account_of(&store, Some(own.clone().into_os_string())).as_deref(), NOW);
        assert_eq!(fs::read_dir(&own).unwrap().count(), 0, "nothing is written into a folder that is the person's own");
        let _ = fs::remove_dir_all(&store);
        let _ = fs::remove_dir_all(&own);
    }

    /// What Windows PowerShell 5.1 pipes to a program (`$report | cursio statusline`, the way a person tries the line by hand) begins with the three bytes of the mark of a
    /// UTF-8 file when its console is UTF-8 (seen on this pass: `EF BB BF` before the first brace). A report that begins so is no JSON: nothing was printed and nothing kept.
    /// The hook takes the mark off (`hooks::read_report`, `os_fs::without_mark`); a Unix keeps every byte, as it does there.
    #[cfg(windows)]
    #[test]
    fn a_report_with_the_mark_of_a_utf_8_file_in_front_is_read_as_the_report_it_is() {
        let dir = folder("marked");
        let mut piped = b"\xEF\xBB\xBF".to_vec();
        piped.extend_from_slice(TOLD.as_bytes());
        let printed = statusline(&piped, &dir, None, NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), "5h 23% \u{b7} 7d 41%", "a report with the mark in front says its limits");
        let kept = read_saved(&dir.join(CLAUDE_FILE)).expect("what it said is kept");
        assert_eq!((kept.five_hour, kept.week), (Some(Window { used: 23.9, resets_at: 1_790_003_600 }), Some(Window { used: 41.2, resets_at: 1_790_400_000 })));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_status_line_the_user_had_is_run_with_the_same_input_and_what_it_prints_is_passed_on_as_it_was() {
        let dir = folder("original");
        let script = dir.join("mine.sh");
        // It prints what it was given, round it, with no newline at the end, and some colour.
        // (`sh` runs it, and it is not executed itself: a file that was written a moment ago can still be "busy" to an
        // exec when another test's child process holds a copy of it.)
        fs::write(&script, "input=$(cat)\nprintf '\\033[1mmine\\033[0m <%s> %s' \"$input\" \"$1\"\n").unwrap();
        let original = json!({ "type": "command", "command": format!("sh {} arg", script.display()), "padding": 2 });
        fs::write(dir.join(ORIGINAL_FILE), original.to_string()).unwrap();
        let printed = statusline(TOLD.as_bytes(), &dir, None, NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), format!("\u{1b}[1mmine\u{1b}[0m <{TOLD}> arg"));
        // What it was told was kept all the same.
        assert!(read_saved(&dir.join(CLAUDE_FILE)).is_some());
        // Its failing is its own: what it printed before is what is passed on, and nothing is raised.
        fs::write(&script, "printf 'partial'\nexit 3\n").unwrap();
        assert_eq!(statusline(TOLD.as_bytes(), &dir, None, NOW), b"partial");
        // A command that prints before it has read what it was given does not stop us writing to it (a big input).
        let big = format!(r#"{{"pad":"{}","rate_limits":{{"five_hour":{{"used_percentage":1,"resets_at":1790003600}}}}}}"#, "y".repeat(300_000));
        fs::write(&script, "printf 'quick'\n").unwrap();
        assert_eq!(statusline(big.as_bytes(), &dir, None, NOW), b"quick");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same on a Windows, with a line that cmd, PowerShell and Git Bash read alike (one program and its words in double quotes): what the status line of the user is
    /// given on its standard input and prints reaches the bar as it was, one that fails is its own business, and one that never reads a big input does not stop the writing of it.
    #[cfg(windows)]
    #[test]
    fn the_status_line_the_user_had_is_run_on_windows_with_the_same_input_and_what_it_prints_is_passed_on_as_it_was() {
        let dir = folder("original-windows");
        let command = |script: &str| json!({ "type": "command", "command": format!("powershell.exe -NoProfile -NonInteractive -Command \"{script}\""), "padding": 2 });
        fs::write(dir.join(ORIGINAL_FILE), command("[Console]::Out.Write('<' + [Console]::In.ReadToEnd() + '> arg')").to_string()).unwrap();
        let printed = statusline(TOLD.as_bytes(), &dir, None, NOW);
        assert_eq!(String::from_utf8(printed).unwrap(), format!("<{TOLD}> arg"));
        assert!(read_saved(&dir.join(CLAUDE_FILE)).is_some(), "what it was told was kept all the same");
        fs::write(dir.join(ORIGINAL_FILE), command("[Console]::Out.Write('partial'); exit 3").to_string()).unwrap();
        assert_eq!(statusline(TOLD.as_bytes(), &dir, None, NOW), b"partial");
        let big = format!(r#"{{"pad":"{}","rate_limits":{{"five_hour":{{"used_percentage":1,"resets_at":1790003600}}}}}}"#, "y".repeat(300_000));
        fs::write(dir.join(ORIGINAL_FILE), command("[Console]::Out.Write('quick')").to_string()).unwrap();
        assert_eq!(statusline(big.as_bytes(), &dir, None, NOW), b"quick");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_is_quick_with_no_status_line_of_the_users() {
        let dir = folder("quick");
        // The best of a few: a machine with other builds running is not what is measured.
        let best = (0..8)
            .map(|_| {
                let begun = Instant::now();
                let printed = statusline(TOLD.as_bytes(), &dir, None, NOW);
                assert!(!printed.is_empty());
                begun.elapsed()
            })
            .min()
            .unwrap();
        assert!(best < Duration::from_millis(30), "{best:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_status_line_is_cursios_when_it_runs_a_program_named_so_with_statusline() {
        for ours in [
            "/Applications/Cursio.app/Contents/MacOS/cursio statusline",
            "'/Users/me/code/cursio/target/release/cursio' statusline",
            "\"/opt/with space/cursio\" statusline",
            "cursio statusline",
            "  /usr/local/bin/cursio statusline  ",
        ] {
            assert!(is_ours(ours), "{ours}");
        }
        for not in [
            "~/.claude/statusline.sh",
            "cursio hook claude",
            "cursio statusline --other",
            "npx -y ccstatusline@latest",
            "/usr/bin/other statusline",
            "",
            "statusline",
            "' statusline",
        ] {
            assert!(!is_ours(not), "{not}");
        }
    }

    #[test]
    fn a_status_line_is_cursios_also_when_its_program_is_the_file_of_a_build_that_an_update_kept() {
        // A Computer that Cursio updated runs `~/.cursio/bin/cursio-<build>` (`remote_update::file_of`), and writes its path. The name is
        // compared as it was for `cursio`, without regard to case.
        for ours in [
            "/home/me/.cursio/bin/cursio-9d8b40f12 statusline",
            "'/home/me/.cursio/bin/cursio-9d8b40f12+0f0f0f0' statusline",
            "\"/opt/with space/cursio-9d8b40f12\" statusline",
            "cursio-9d8b40f12 statusline",
            "/Applications/Cursio.app/Contents/MacOS/Cursio statusline",
            "/home/me/.cursio/bin/Cursio-9D8B40F12 statusline",
        ] {
            assert!(is_ours(ours), "{ours}");
        }
        // The name is the file of a build, and not any name that starts with `cursio-`: a program of the person's own is not Cursio's, and
        // cargo's test binary (`cursio-<16 digits>`) must not be written as a status line that Claude Code runs.
        for not in [
            "/home/me/bin/cursio-notes statusline",
            "/work/target/release/deps/cursio-585a734bdabb9712 statusline",
            "/usr/bin/cursiox statusline",
            "cursio-9d8b40f12 statusline --other",
            "cursio-9d8b40f12 hook claude",
            "cursio-9d8b40f12.part statusline",
        ] {
            assert!(!is_ours(not), "{not}");
        }
    }

    #[test]
    fn a_status_line_is_cursios_by_the_link_of_a_mac_computer_without_regard_to_case_as_it_is_by_the_file_of_a_build() {
        // The link is known by where an update puts it, through the one rule of every place that has a path (`remote_update::is_cursio_path`),
        // and this place lowers the whole path before it asks. The first two lines were known before the one rule; the third is what it adds:
        // a volume that does not tell the cases apart reads the link written in capitals as the same file (the tail of the path used to be
        // compared as written, and only the name of a file was lowered).
        for ours in [
            "/Users/Me/.cursio/bin/current statusline",
            "'/Users/My Name/.cursio/bin/current' statusline",
            "/Users/me/.Cursio/Bin/Current statusline",
        ] {
            assert!(is_ours(ours), "{ours}");
        }
        // A program that is only called `current` is no one's but its owner's, in any case.
        for not in [
            "/usr/local/bin/Current statusline",
            "Current statusline",
            "/Users/Me/.cursio/bin/Current/x statusline",
            "/Users/Me/.cursio/bin2/current statusline",
        ] {
            assert!(!is_ours(not), "{not}");
        }
    }

    // ---- how it is said

    #[test]
    fn pace_is_the_used_share_against_the_share_of_the_time_that_has_passed() {
        // Half of the five hours are gone.
        let half = FIVE_HOURS / 2;
        assert_eq!(pace(window(50.0, half), FIVE_HOURS, NOW), Pace::On);
        assert_eq!(pace(window(54.0, half), FIVE_HOURS, NOW), Pace::On, "a little ahead is on it");
        assert_eq!(pace(window(46.0, half), FIVE_HOURS, NOW), Pace::On);
        assert_eq!(pace(window(60.0, half), FIVE_HOURS, NOW), Pace::Over);
        assert_eq!(pace(window(30.0, half), FIVE_HOURS, NOW), Pace::Under);
        // Just begun: any real use is ahead of the time. Nearly over: only a full window is on it.
        assert_eq!(pace(window(20.0, FIVE_HOURS), FIVE_HOURS, NOW), Pace::Over);
        assert_eq!(pace(window(0.0, FIVE_HOURS), FIVE_HOURS, NOW), Pace::On);
        assert_eq!(pace(window(60.0, 60), FIVE_HOURS, NOW), Pace::Under);
        assert_eq!(pace(window(100.0, 60), FIVE_HOURS, NOW), Pace::On);
        // The week has its own length; a reset that is further than the window is long is the start of it.
        assert_eq!(pace(window(40.0, WEEK / 2), WEEK, NOW), Pace::Under);
        assert_eq!(pace(window(10.0, 2 * WEEK), WEEK, NOW), Pace::Over);
        // A window that is over has had all its time.
        assert_eq!(pace(window(80.0, -5), FIVE_HOURS, NOW), Pace::Under);
        assert_eq!(pace(window(98.0, -5), FIVE_HOURS, NOW), Pace::On);
    }

    #[test]
    fn the_time_to_a_reset_is_said_in_the_two_biggest_units() {
        let to = |seconds: i64| reset_in(window(0.0, seconds), NOW);
        assert_eq!(to(7800), "2h 10m");
        assert_eq!(to(3600), "1h");
        assert_eq!(to(2100), "35m");
        assert_eq!(to(59), "1m");
        assert_eq!(to(1), "1m");
        assert_eq!(to(0), "now");
        assert_eq!(to(-50), "now");
        assert_eq!(to(3 * 86_400 + 4 * 3600 + 59), "3d 4h");
        assert_eq!(to(86_400), "1d");
    }

    #[test]
    fn a_reset_is_on_the_clock_of_the_user() {
        // 2026-10-12 is a Monday; 10:00 UTC is 13:00 in +03:00.
        let three = 3 * 3600;
        assert_eq!(reset_clock(TEN + 7 * 3600, TEN, three), "20:00");
        assert_eq!(reset_clock(TEN, TEN, three), "13:00");
        // After midnight there, it is another day: named.
        assert_eq!(reset_clock(TEN + 12 * 3600, TEN, three), "Tue 01:00");
        assert_eq!(reset_clock(TEN + 3 * 86_400, TEN, 0), "Thu 10:00");
        assert_eq!(reset_clock(TEN + 6 * 86_400, TEN, 0), "Sun 10:00");
        // West of UTC the day begins later.
        assert_eq!(reset_clock(TEN, TEN, -5 * 3600), "05:00");
        assert_eq!(reset_clock(0, 0, 0), "00:00");
        assert_eq!(reset_clock(86_400, 0, 0), "Fri 00:00", "1970-01-02 was a Friday");
    }

    #[test]
    fn a_line_says_the_windows_when_they_reset_and_that_it_is_old() {
        let at = |seconds: i64| TEN + seconds;
        let limits = Limits {
            pools: Vec::new(),
            five_hour: Some(Window { used: 42.9, resets_at: at(7200) }),
            week: Some(Window { used: 15.0, resets_at: at(3 * 86_400) }),
            month: None,
            seen_at: TEN - 120,
            plan: None,
        };
        let said = said(&limits, TEN, 0).unwrap();
        assert_eq!(said.five.as_ref().unwrap().percent, 42, "cut, not rounded");
        assert_eq!(said.five.as_ref().unwrap().resets_in, "2h");
        assert_eq!(said.week.as_ref().unwrap().pace, Pace::Under);
        assert_eq!(said.resets.as_deref(), Some("12:00"));
        assert_eq!(said.old, None, "two minutes is not old");
        assert_eq!(said.brief(), "5h 42% \u{b7} week 15%");
        // Long since it was told: said so, last.
        let old = super::said(&Limits { seen_at: TEN - 12 * 60, ..limits.clone() }, TEN, 0).unwrap();
        assert_eq!(old.brief(), "5h 42% \u{b7} week 15% \u{b7} as of 12m ago");
        // Going faster than the time is said in a word where there are no colours to say it in.
        let fast = super::said(&Limits { five_hour: Some(Window { used: 90.0, resets_at: at(FIVE_HOURS - 60) }), ..limits.clone() }, TEN, 0).unwrap();
        assert!(fast.brief().starts_with("5h 90% (over pace) \u{b7} week 15%"), "{}", fast.brief());
        // With only the week, it is the week's reset that is said; with a window gone, only the other.
        let week = super::said(&Limits { five_hour: None, ..limits.clone() }, TEN, 0).unwrap();
        assert_eq!(week.brief(), "week 15%");
        assert_eq!(week.resets.as_deref(), Some("Thu 10:00"));
        let gone = super::said(&Limits { five_hour: Some(Window { used: 99.0, resets_at: TEN - 1 }), ..limits.clone() }, TEN, 0).unwrap();
        assert!(gone.five.is_none() && gone.week.is_some());
        assert_eq!(super::said(&Limits { week: None, five_hour: gone.five.map(|_| window(1.0, 1)), ..limits }, TEN, 0), None);
    }

    #[test]
    fn the_limits_of_an_agent_are_found_by_the_name_the_card_and_the_rail_call_it() {
        // Mended to the new fact: Cursor Agent has a field of its own (`cursor`), asked of its program as Antigravity's is.
        let shown = Shown { claude: Some(told(1.0, 2.0, NOW)), codex: Some(told(3.0, 4.0, NOW)), antigravity: None, cursor: Some(told(5.0, 6.0, NOW)), grok: None, omp: None };
        assert_eq!(shown.of("Claude Code").unwrap().five_hour.unwrap().used, 1.0);
        assert_eq!(shown.of("claude").unwrap().week.unwrap().used, 2.0);
        assert_eq!(shown.of("Codex").unwrap().five_hour.unwrap().used, 3.0);
        assert_eq!(shown.of("Cursor Agent").unwrap().five_hour.unwrap().used, 5.0);
        assert_eq!(shown.of("cursor-agent").unwrap().week.unwrap().used, 6.0);
        assert!(shown.of("omp").is_none() && shown.of("Gemini CLI").is_none() && shown.of("Grok Build").is_none());
    }

    #[test]
    fn the_limits_are_read_when_cursio_is_in_front_not_while_one_is_being_read_and_once_a_minute() {
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        assert!(due(true, false, None, now), "never read: now");
        assert!(!due(false, false, None, now), "not in front: never");
        assert!(!due(true, true, None, now), "one is being read");
        assert!(!due(true, false, Some(now), now));
        assert!(!due(true, false, Some(now), now + minute - Duration::from_millis(1)));
        assert!(due(true, false, Some(now), now + minute));
        assert!(!due(false, false, Some(now), now + 10 * minute), "however long ago, not while away");
        // A clock that went back is not a wait without end.
        assert!(!due(true, false, Some(now + minute), now));
    }

    // ---- how much is left

    /// What a line of limits says at `TEN` (a Monday, 10:00 UTC, on a clock with no offset) when the 5 hours have `five` used and reset in
    /// so many seconds, the week the same, and it was told `ago` seconds before.
    fn left_at_ten(five: Option<(f32, i64)>, week: Option<(f32, i64)>, ago: i64) -> Said {
        let window = |(used, resets_in): (f32, i64)| Window { used, resets_at: TEN + resets_in };
        let limits = Limits { pools: Vec::new(), five_hour: five.map(window), week: week.map(window), month: None, seen_at: TEN - ago, plan: None };
        said(&limits, TEN, 0).expect("a window that has not reset")
    }

    #[test]
    fn what_is_left_is_said_of_the_window_that_runs_out_first() {
        // 40 used of the 5 hours is 60 left and 45 used of the week is 55 left: the week is the one that runs out first.
        assert_eq!(left_words(&left_at_ten(Some((40.0, 3600)), Some((45.0, 86_400)), 0)).as_deref(), Some("55% left"));
        // The other way round, and with one of them nearly gone.
        assert_eq!(left_words(&left_at_ten(Some((92.0, 3600)), Some((10.0, 86_400)), 0)).as_deref(), Some("8% left"));
        assert_eq!(left_words(&left_at_ten(Some((10.0, 3600)), Some((92.0, 86_400)), 0)).as_deref(), Some("8% left"));
        // Both the same: one answer.
        assert_eq!(left_words(&left_at_ten(Some((50.0, 3600)), Some((50.0, 86_400)), 0)).as_deref(), Some("50% left"));
    }

    #[test]
    fn the_five_hours_speak_for_two_windows_that_are_used_alike() {
        let tie = left_at_ten(Some((50.0, 3600)), Some((50.4, 86_400)), 0);
        assert_eq!(tightest(&tie).map(|part| part.resets_in.as_str()), Some("1h"), "50 and 50 on the card: the 5 hours");
        let week = left_at_ten(Some((50.0, 3600)), Some((51.0, 86_400)), 0);
        assert_eq!(tightest(&week).map(|part| part.resets_in.as_str()), Some("1d"), "51 is more than 50: the week");
        assert_eq!(tightest(&Said { pools: Vec::new(), five: None, week: None, month: None, resets: None, old: None }), None);
    }

    #[test]
    fn one_window_alone_is_what_is_left_and_no_window_is_nothing() {
        assert_eq!(left_words(&left_at_ten(None, Some((15.0, 86_400)), 0)).as_deref(), Some("85% left"));
        assert_eq!(left_words(&left_at_ten(Some((42.9, 3600)), None, 0)).as_deref(), Some("58% left"), "the card says 42 of it is used");
        let none = Said { pools: Vec::new(), five: None, week: None, month: None, resets: None, old: None };
        assert_eq!((left_words(&none), left_tip(&none)), (None, None));
        // Nothing is old where nothing was told.
        let old = Said { old: Some("as of 12m ago".to_string()), ..none };
        assert_eq!((left_words(&old), left_tip(&old)), (None, None));
    }

    #[test]
    fn a_window_that_has_reset_does_not_say_what_is_left() {
        // The 5 hours were used to 99 and are over (a new window, of which nothing is known): the week is all there is, and it has 60 left.
        let limits = Limits {
            pools: Vec::new(),
            five_hour: Some(Window { used: 99.0, resets_at: TEN - 1 }),
            week: Some(Window { used: 40.0, resets_at: TEN + 86_400 }),
            month: None,
            seen_at: TEN,
            plan: None,
        };
        let said = said(&limits, TEN, 0).unwrap();
        assert_eq!(left_words(&said).as_deref(), Some("60% left"), "not the 1 that the window that is over had left");
        assert_eq!(left_tip(&said).as_deref(), Some("Weekly: 60% left, resets Tue 10:00"));
    }

    #[test]
    fn what_is_left_is_a_hundred_less_what_the_card_says_is_used_so_that_the_two_make_a_hundred() {
        // The card cuts a figure that has a fraction (44.6 and 44.4 are both 44 there), so a plan with 55.4 left and one with 55.6 left both
        // say 56 here: rounded by itself, what is left would be 55 and 56, and `5h 44%` would sit beside `55% left`.
        for (used, left) in [(44.6, 56), (44.4, 56), (44.0, 56), (45.0, 55), (0.0, 100), (0.4, 100), (99.9, 1), (100.0, 0)] {
            let said = left_at_ten(Some((used, 3600)), None, 0);
            assert_eq!(left_words(&said), Some(format!("{left}% left")), "{used} used");
            assert_eq!(said.five.as_ref().unwrap().percent + left, 100, "{used} used: what the card says and what is left");
        }
    }

    #[test]
    fn a_figure_that_was_told_a_while_ago_says_as_of_when_in_the_words_of_the_card() {
        assert_eq!(left_words(&left_at_ten(Some((45.0, 3600)), None, 120)).as_deref(), Some("55% left"), "two minutes is not old");
        assert_eq!(left_words(&left_at_ten(Some((45.0, 3600)), None, 12 * 60)).as_deref(), Some("55% left, as of 12m ago"));
        assert_eq!(left_words(&left_at_ten(Some((45.0, 3600)), None, 3 * 3600)).as_deref(), Some("55% left, as of 3h ago"));
    }

    #[test]
    fn the_tip_says_each_window_with_what_is_left_of_it_and_when_it_resets() {
        // 92 left of the 5 hours, which reset in 31 minutes, and 55 of the week, which resets on Thursday.
        let both = left_at_ten(Some((8.0, 31 * 60)), Some((45.0, 3 * 86_400)), 0);
        assert_eq!(left_tip(&both).as_deref(), Some("5-hour: 92% left, resets in 31m (10:31). Weekly: 55% left, resets Thu 10:00"));
        // One window: only it.
        assert_eq!(left_tip(&left_at_ten(None, Some((45.0, 3 * 86_400)), 0)).as_deref(), Some("Weekly: 55% left, resets Thu 10:00"));
        assert_eq!(left_tip(&left_at_ten(Some((8.0, 31 * 60)), None, 0)).as_deref(), Some("5-hour: 92% left, resets in 31m (10:31)"));
        // When it was told a while ago it says so, last, as the card and the rail do.
        let old = left_at_ten(Some((8.0, 31 * 60)), Some((45.0, 3 * 86_400)), 12 * 60);
        assert_eq!(
            left_tip(&old).as_deref(),
            Some("5-hour: 92% left, resets in 31m (10:31). Weekly: 55% left, resets Thu 10:00. As of 12m ago")
        );
    }

    #[test]
    fn the_deterministic_clock_fixes_now_and_the_zone_while_the_real_clock_reads_the_machine() {
        let (steady_now, steady_offset) = clock_for(true);
        assert_eq!((steady_now, steady_offset), (46_727, 0));
        let scene = Limits {
            pools: Vec::new(),
            five_hour: Some(Window { used: 81.0, resets_at: steady_now + 3600 }),
            week: Some(Window { used: 40.0, resets_at: steady_now + 259_200 }),
            month: None,
            seen_at: steady_now,
            plan: None,
        };
        let steady_said = said(&scene, steady_now, steady_offset).unwrap();
        assert_eq!(left_words(&steady_said).as_deref(), Some("19% left"));
        assert_eq!(
            left_tip(&steady_said).as_deref(),
            Some("5-hour: 19% left, resets in 1h (13:58). Weekly: 60% left, resets Sun 12:58")
        );

        let before = unix(SystemTime::now());
        let (real_now, real_offset) = clock_for(false);
        let (default_now, default_offset) = clock();
        let called_now = now();
        let after = unix(SystemTime::now());
        assert!((before..=after).contains(&real_now));
        assert!((before..=after).contains(&default_now));
        assert!((before..=after).contains(&called_now));
        let expected_offset = crate::sessions::utc_offset(UNIX_EPOCH + Duration::from_secs(real_now as u64));
        assert_eq!(real_offset, expected_offset);
        assert_eq!(default_offset, expected_offset);

        // With the deterministic hook off, a reading at `TEN` in +03:00 keeps the words it always had.
        let at_ten = Limits {
            pools: Vec::new(),
            five_hour: Some(Window { used: 81.0, resets_at: TEN + 3600 }),
            week: Some(Window { used: 40.0, resets_at: TEN + 259_200 }),
            month: None,
            seen_at: TEN,
            plan: None,
        };
        let said_at_ten = said(&at_ten, TEN, 3 * 3600).unwrap();
        assert_eq!(
            left_tip(&said_at_ten).as_deref(),
            Some("5-hour: 19% left, resets in 1h (14:00). Weekly: 60% left, resets Thu 13:00")
        );
    }

    #[test]
    fn two_renders_of_the_tip_agree_while_the_machine_clock_moves_on() {
        // A picture taken at one moment and another a second later (two runs of a scene, on two machines) read the fixed clock, and say the
        // same words; the clock of the machine, which they do not read, did move between them.
        let tip = |(now, offset): (i64, i64)| {
            let told = Limits {
                pools: Vec::new(),
                five_hour: Some(Window { used: 81.0, resets_at: now + 3600 }),
                week: Some(Window { used: 40.0, resets_at: now + 259_200 }),
                month: None,
                seen_at: now,
                plan: None,
            };
            left_tip(&said(&told, now, offset).unwrap())
        };
        let machine_before = clock_for(false).0;
        let first = tip(clock_for(true));
        std::thread::sleep(Duration::from_millis(1100));
        let second = tip(clock_for(true));
        assert!(clock_for(false).0 > machine_before, "the machine's own clock moved between the two renders");
        assert_eq!(first, second);
        assert_eq!(first.as_deref(), Some("5-hour: 19% left, resets in 1h (13:58). Weekly: 60% left, resets Sun 12:58"));
    }
}

// The earlier line of a limit: which windows of a plan are near their end, and which were told (`workspace/limit_near.rs` puts the line in the Thread).
pub mod near;
// Which of two readings of an agent's limits was told later, where the clock that stamped them may have stepped: what the feed and the kept file both ask (`fresh.rs`).
mod fresh;
// What the agents that are asked told in the last run, kept so that the first look of the next has their lines (`last.rs`).
mod last;
// Whose a reading of the limits is: the login that an agent is on, which the feed, the kept readings and the questions put to the agents all go by (`login.rs`).
mod login;
// Which copy of an agent's program a question about its plan is put to, and whether its answer is still for the copy that is selected (`source.rs`).
mod source;
// Antigravity's quotas, which a person asks its CLI for (`antigravity_ask.rs`).
mod antigravity_ask;
mod codex_ask;
// The usage limit of the unified Cursor Agent's plan, which a person asks its program for (`cursor_ask.rs`).
mod cursor_ask;
// The limits of the plans of Grok and omp, which a person asks their own programs for, and which the window asks by itself (`usage_ask.rs`, read by `usage_json.rs`).
mod usage_ask;
mod usage_json;
// Who can tell a plan, how each comes to tell it, how a place says how one stands, and when the window asks by itself (`at_hand.rs`).
pub mod at_hand;
// The agents whose own screen says what they used, and the commands that say it (b4767): the Subscriptions page names them; the window alone draws that card.
pub mod own_usage;
// The window's cards ask and say; the headless server has no card.
pub use codex_ask::Ask;
// Where asking Codex stands, for a window test of the Thread's limit line (`chat_ui/window_tests/left_card.rs`); a card asks by the agent's name (`ask_state_for`).
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use codex_ask::ask_state;
// What a window test of the Thread's limit line answers with (`chat_ui/window_tests/left_card.rs`).
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use codex_ask::{Failure, answer_in_test};
// The same for the card of Antigravity's quotas, and for a page that has Antigravity on the computer.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use antigravity_ask::{Failure as AntigravityFailure, answer_in_test as answer_antigravity_in_test, present_in_test as antigravity_present_in_test};
// And for the card of the unified Cursor Agent's usage limit: its reading and its failures are Antigravity's, its words and its program are its own.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use antigravity_ask::Failure as CursorFailure;
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use cursor_ask::{answer_in_test as answer_cursor_in_test, present_in_test as cursor_present_in_test};
// And for the card of Grok's or omp's limits, which the window asks for by itself and a person asks again for: their reading and their failures are Antigravity's too.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use usage_ask::{Which as UsageWhich, answer_in_test as answer_usage_in_test, present_in_test as usage_present_in_test};

/// Whether the agent of this name can be asked for its limits again: Codex (its server answers), Antigravity (its CLI answers a slash command) and Cursor Agent (its program has a command that prints the usage limit
/// of the plan: where the program here is the unified one, `can_ask_here`). Claude Code has nothing to ask: its status line tells it, and a sign there would only make a person wait for what he already has.
/// OpenCode tells none (its own screen has the figure; its CLI help of 2.4.4 lists `stats` for what was used and no command for the limit of the plan, and its ACP carries none), and omp's way is later.
pub fn can_ask(name: &str) -> bool {
    codex_ask::can_ask(name) || antigravity_ask::can_ask(name) || cursor_ask::can_ask(name) || usage_ask::can_ask(name)
}

/// Whether the agent of this name can be asked and the program that asks it is on this computer: only then has its card on the Subscriptions page anything to press (Codex needs no program of its own
/// here: its card is there when its session files have told). Cursor Agent's is the unified program only: the older one has no command to ask.
pub fn can_ask_here(name: &str) -> bool {
    (antigravity_ask::can_ask(name) && antigravity_ask::installed()) || (cursor_ask::can_ask(name) && cursor_ask::installed()) || usage_ask::installed(name)
}

/// Starts asking the agent of this name, in a thread of its own so that the window goes on. False when it cannot be asked or a question of its own is already out.
pub fn ask_now(name: &str) -> bool {
    let started = codex_ask::ask_now(name) || antigravity_ask::ask_now(name) || cursor_ask::ask_now(name) || usage_ask::ask_now(name);
    if started {
        // The window's own asking waits for a press as it waits for its own question (`at_hand::FLOOR`).
        at_hand::pressed(name);
    }
    started
}

/// What the window starts when it asks by itself (`at_hand::by_itself`): Codex and Antigravity, whose programs answer a read, and Grok and omp where their programs are here and not asked in the last ten minutes
/// (`usage_ask::ask_if_due`, which never starts Grok's service). Cursor Agent keeps the press (`at_hand::TELLERS`).
/// A test asks nothing by itself (`at_hand::by_itself`), so this is not built for one.
#[cfg(not(any(test, test_support)))]
pub fn ask_by_itself_now(name: &str) -> bool {
    codex_ask::ask_now(name) || antigravity_ask::ask_now(name) || usage_ask::ask_if_due(name)
}

/// Where asking the agent of this name stands: each of the three that can be asked has its own question, and the card of one says nothing of the other's.
pub fn ask_state_for(name: &str) -> Ask {
    if antigravity_ask::can_ask(name) {
        antigravity_ask::ask_state()
    } else if cursor_ask::can_ask(name) {
        cursor_ask::ask_state()
    } else if usage_ask::can_ask(name) {
        usage_ask::ask_state_for(name)
    } else {
        codex_ask::ask_state()
    }
}

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod sync_tests;

#[cfg(test)]
mod adapter_tests;

/// A reset time that no calendar holds is no window (the audit `night_hostile_sessions`, second pass).
#[cfg(test)]
mod hostile_times_tests;

/// The switch that turns every bar from what is used to what is left (`limits_left`, b2780).
#[cfg(test)]
mod left_tests;

/// A reset that lies past the clock's change to or from summer time is said on the clock of its own day (b4927).
#[cfg(test)]
mod dst_tests;

/// The day of a reset is in the language of the window.
#[cfg(test)]
mod reset_words_tests;

/// A read of the limits that panics leaves the feed free (b4927).
#[cfg(test)]
mod poll_tests;

/// What the last run kept stands at the first look and gives way to what is read and answered.
#[cfg(test)]
mod last_tests;

// Which bash the status line of the person goes to on Windows, how a line written for bash is told from one that is not, and what the doctor needs of both.
#[cfg(test)]
mod status_line_bash_tests;
// The status line of the person where its program is a shim of npm and the shell of the pane is PowerShell (a line that is run by the real one).
#[cfg(all(test, windows))]
mod status_line_shim_tests;

/// Which window of a plan presses most, and the period that goes with its figure.
#[cfg(test)]
mod period_tests;

/// A window that used nothing is a figure of 0, and one that was not told, was told wrong or is over is none and never a zero.
#[cfg(test)]
mod zero_tests;

/// The period of a window, by what Codex and Antigravity say of it: the week alone, the window that says no length, the two groups that used nothing.
#[cfg(test)]
mod provider_period_tests;

/// The file that the chip reads holds one account's reading, and two accounts' windows are never put together in it.
#[cfg(test)]
mod account_tests;

/// A reading of Codex is an account's only by the folder it was read in; an account that told none is unknown, and a figure that is over is not a zero.
#[cfg(test)]
mod codex_account_tests;

/// How old a reading is, and what a clock that is behind, ahead or set back says of the windows.
#[cfg(test)]
mod clock_tests;

/// A read that comes back late or with an older answer does not move the window that presses.
#[cfg(test)]
mod race_tests;

/// A reading of the limits is of the login that told it: a switch of the account lets go of the old one's, whatever its plan, and the first look of a run takes what its own login kept.
#[cfg(test)]
mod login_tests;

/// What is asked of an agent is asked of the account in use, and an answer that comes after the account moved is let go of.
#[cfg(test)]
mod ask_login_tests;

/// What is shown stays as it was told where a question fails, and a window is over at the second of its reset and not before.
#[cfg(test)]
mod steady_tests;

/// A Thread of one account is shown what the feed holds of that account and of no other: not the numbers, and not the reset, of the account that is in use when it is another's.
#[cfg(test)]
mod thread_account_tests;

/// Whatever moves the account in use tells the feed, an order that moves none leaves the login, and after a rotation at a limit the feed shows nothing of the account that was left.
#[cfg(test)]
mod moved_tests;

/// Two windows, or two threads, that keep the same files: the newest reading of an agent stays whichever writes last, and a switch of the account, a clock that steps, a write that stops or a file that is
/// taken away in the middle leave neither a wrong figure nor a half-written file.
#[cfg(test)]
mod writers_tests;

/// A reading that is dated a little ahead of the clock is one reading on the page, in the ring and on the card: the same source, amount, zero and end, beside an older reading of the same account, and a reading
/// that has run out does not keep what is live out of its place, nor one account's reading out of the place of another's.
#[cfg(test)]
mod ahead_surfaces_tests;

/// The moment that a window of a plan runs out is found from what is held, for every agent and every window, at the second that `said_by` leaves the window out and not before or after.
#[cfg(test)]
mod reset_between_tests;

/// A clock that stepped back leaves readings dated in the future, and the feed does not keep them in the place of what the clock tells next: at a poll, in an answer, in a read that comes late, at the first look,
/// across a switch of the account and in what the files of Codex and of Claude Code say.
#[cfg(any(test, test_support))]
mod rollback_tests;

/// The bars of the Accounts page and the ring of a Thread say the same of one reading: the same periods, a zero as a zero, and one rule for which of two times is the later, after a clock that stepped back, for
/// the week and the month, and when one of two accounts is told a new reading.
#[cfg(test)]
mod bars_and_ring_tests;

/// With two copies of one agent on the computer, a question about the plan goes to the selected copy and an answer of a copy that is not selected any more is let go of: a late answer or refusal of the first
/// is not said of the second, and the second's own refusal and answer, when it is asked again, are.
#[cfg(test)]
mod source_tests;
