//! A Thread whose agent said its limit was reached and when it resets: remembered until then, and told of once, when the limit has reset,
//! with `Continue` (the word `continue`, said as the person's own Send would say it) and `Open`.
//!
//! Only what is CERTAIN is kept. A Thread is waited for when its last turn ended in a failure that the agent worded as a limit
//! (`accounts::is_rate_limit_error`) AND something says when it resets: the agent's own words (`resets in 2h`, `try again in 3 days 4
//! hours`, a time stamp it gave, whole, or a clock WITH its zone: `resets 6:20pm (Asia/Calcutta)`, `resets tomorrow 9am (Europe/Moscow)`,
//! `resets Nov 14, 5am (Asia/Calcutta)`), or, where those have no time, the window of the agent's limits that it itself reported full
//! (`limits::Limits`: used 100, with its reset). A clock time without a zone (`resets 3pm`), in a zone that this computer does not know, with
//! no am or pm, an `about`, a stop that no words call a limit: no reset is guessed, and the Thread is left out.
//!
//! The wait is a table with a bound, kept in the layout file (`config::LimitWait`), so that it survives a restart of the window; a reset that
//! passed while the window was closed is not told at the start (the person is back and sees the Thread). Time is never read here: every
//! question takes the time as an argument, and the window's tick (`look_for_quiet`) hands it in, as the live line is handed its time.

use super::*;
use crate::accounts;
use crate::chat::{ChatLog, How, Item};
use crate::config::LimitWait;
use crate::limits::{self, Limits};
use crate::notify::{self, Kind};
use crate::zone::{self, Wall, Zone};
use std::cell::RefCell;

/// The word that `Continue` says to the Thread.
pub(crate) const CONTINUE: &str = "continue";

/// How many Threads are waited for at once. A person has a handful of Threads; the table is not to grow with every limit that a long
/// night of work runs into, and the one that was noted longest ago goes first.
pub(crate) const MOST_KEPT: usize = 32;

/// How far away a reset may be to be believed: a week's window and a day over. A time that is later than this is a number that was read
/// wrongly, and a wait of that length is not a limit's reset.
pub(crate) const FARTHEST: i64 = 8 * 86_400;

/// The same for a window of a month that the agent reported full (Codex on Free and Go tells one, `limits::Limits::month`): a month and two days over. A reset that the agent's
/// WORDS give is held to `FARTHEST` still, and the table of waits (`Waits::note`) takes what a month can hold, since it does not know which window a time came from.
pub(crate) const FARTHEST_MONTH: i64 = 32 * 86_400;

// ---- what is certain of a stop ---------------------------------------------------------------------------------------------

/// The seconds that a word for a span of time stands for.
fn unit_seconds(word: &str) -> Option<i64> {
    match word {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
        "d" | "day" | "days" => Some(86_400),
        "w" | "wk" | "wks" | "week" | "weeks" => Some(7 * 86_400),
        _ => None,
    }
}

/// How long a span is that `text` begins with, whole: `2h`, `20s`, `1 hour and 5 minutes`, `3 days 4 hours 5 minutes`. Every number must have
/// its unit and the sum is what is said; what follows the last unit (a full stop, a bracket, another word) is not read. None when the text
/// does not begin with a number (`about 2 hours`, `a few minutes`), or when a number has no unit that is known (`5 requests`): such a span is
/// not exact, and nothing is guessed from a part of it.
fn span(text: &str) -> Option<i64> {
    let mut rest = text.trim_start();
    let mut total: i64 = 0;
    let mut groups = 0;
    loop {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            break;
        }
        let amount: i64 = rest[..digits].parse().ok()?;
        rest = rest[digits..].trim_start_matches([' ', '\u{a0}']);
        let letters = rest.chars().take_while(char::is_ascii_alphabetic).count();
        let unit = unit_seconds(&rest[..letters].to_ascii_lowercase())?;
        total = total.checked_add(amount.checked_mul(unit)?)?;
        groups += 1;
        rest = rest[letters..].trim_start_matches([' ', '\u{a0}', ',']);
        if let Some(after) = rest.strip_prefix("and ") {
            rest = after.trim_start();
        }
    }
    (groups > 0 && total > 0).then_some(total)
}

/// What an agent says of when its limit resets, in words that leave no doubt: a span after `try again in` and its kind, a Unix time stamp
/// after `limit reached|` (Claude Code's own old form) or in `resets_at`, the seconds that `resets_in_seconds` and `retry_after` give, or,
/// last, a clock with the zone it is read in (`clock_reset`). Unix seconds, and not checked against the clock (`reset_of` does that).
fn said_reset(words: &str, now: i64) -> Option<i64> {
    let lower = words.to_ascii_lowercase();
    for marker in ["try again in ", "resets in ", "reset in ", "retry in ", "available in ", "retry after "] {
        let mut from = 0;
        while let Some(found) = lower[from..].find(marker) {
            let at = from + found;
            // A word that only ends in the marker (`unreset in`) is another word.
            let whole = at == 0 || !lower.as_bytes()[at - 1].is_ascii_alphanumeric();
            from = at + marker.len();
            if let Some(secs) = whole.then(|| span(&lower[from..])).flatten() {
                return now.checked_add(secs);
            }
        }
    }
    let number_after = |key: &str| -> Option<i64> {
        let tail = &lower[lower.find(key)? + key.len()..];
        let tail = tail.trim_start_matches([' ', ':', '=', '"']);
        let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    };
    let stamp = |at: i64| -> Option<i64> {
        // Seconds (ten digits) or milliseconds (thirteen): what is neither is a number of something else.
        match at {
            1_000_000_000..=99_999_999_999 => Some(at),
            100_000_000_000..=99_999_999_999_999 => Some(at / 1000),
            _ => None,
        }
    };
    for key in ["limit reached|", "\"resets_at\"", "\"reset_at\"", "\"resetsat\"", "resets_at=", "reset_at="] {
        if let Some(at) = number_after(key).and_then(stamp) {
            return Some(at);
        }
    }
    for key in ["\"resets_in_seconds\"", "\"retry_after\"", "\"retry-after\""] {
        if let Some(secs) = number_after(key).filter(|secs| *secs > 0) {
            return now.checked_add(secs);
        }
    }
    clock_reset(words, &lower, now)
}

// ---- a clock, and the zone that it is read in --------------------------------------------------------------------------------

thread_local! {
    /// The zones that the words of limits named, so that a frame that draws a dozen rows does not read a time zone file for each of them
    /// (`limit_mark::words` asks at every frame). A name that is no zone is kept too, or a line with a made-up name would be looked for on
    /// the disk at every frame. A window is one thread, so there is one list for each.
    static ZONES: RefCell<Vec<(String, Option<Rc<Zone>>)>> = const { RefCell::new(Vec::new()) };
}

/// How many zones are kept: the one or two that a person's agents word their limits in, and some more for lines that name others.
const MOST_ZONES: usize = 16;

/// How many zone names one text may make this look up: a person's limit says one clock, and a text of thousands of them is not one.
const MOST_LOOKUPS: usize = 4;

/// The zone called `name` (as the zone files of this computer have it), or none when this computer has no zone of that name.
fn zone_named(name: &str) -> Option<Rc<Zone>> {
    ZONES.with(|zones| {
        let mut zones = zones.borrow_mut();
        if let Some((_, zone)) = zones.iter().find(|(asked, _)| asked == name) {
            return zone.clone();
        }
        let zone = Zone::named(name).ok().map(Rc::new);
        if zones.len() == MOST_ZONES {
            zones.remove(0);
        }
        zones.push((name.to_string(), zone.clone()));
        zone
    })
}

/// The day that a clock says it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    /// Not said: the first time that the clock says it, which is today's if that is still ahead.
    Next,
    /// The day after the zone's today, whether or not the clock has passed today.
    Tomorrow,
    /// A date (`Nov 14`), in the first year that has it ahead.
    Date { month: i64, day: i64 },
}

const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// The month that a word names, 1 to 12: its first three letters, `sept`, or the whole name.
fn month_of(word: &str) -> Option<i64> {
    let at = MONTHS
        .iter()
        .position(|name| word == *name || (word.len() == 3 && name.starts_with(word)) || (word == "sept" && *name == "september"))?;
    Some(at as i64 + 1)
}

/// What a clock says as seconds into the day, and what follows it: `6:20pm` is 66,000, `9am` is 32,400. The hour is 1 to 12, the minutes (if
/// any) are two digits to 59, and am or pm is there and ends a word (`5amazing` says nothing); `12am` is midnight and `12pm` is noon. A
/// 24-hour clock says nothing: with no am or pm nothing says that it is not a number of something else.
fn clock_of(text: &str) -> Option<(i64, &str)> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let hour_digits = digits(text);
    if !(1..=2).contains(&hour_digits) {
        return None;
    }
    let hour: i64 = text[..hour_digits].parse().ok()?;
    let mut rest = &text[hour_digits..];
    let mut minute = 0;
    if let Some(after) = rest.strip_prefix(':') {
        if digits(after) != 2 {
            return None;
        }
        minute = after[..2].parse().ok()?;
        rest = &after[2..];
    }
    let (morning, after) = match rest.strip_prefix("am") {
        Some(after) => (true, after),
        None => (false, rest.strip_prefix("pm")?),
    };
    if after.starts_with(|c: char| c.is_ascii_alphanumeric()) || !(1..=12).contains(&hour) || minute > 59 {
        return None;
    }
    Some(((hour % 12 + if morning { 0 } else { 12 }) * 3600 + minute * 60, after))
}

/// The text without the spaces at its front and an `at` after them: `at 3pm` and ` 3pm` are `3pm`.
fn after_at(text: &str) -> &str {
    let text = text.trim_start_matches(' ');
    text.strip_prefix("at ").map_or(text, |after| after.trim_start_matches(' '))
}

/// What follows `resets`, up to the bracket of the zone: the day (`tomorrow`, `Nov 14,`, or none), the clock, and what comes after the clock.
fn day_and_clock(text: &str) -> Option<(On, i64, &str)> {
    let mut rest = after_at(text);
    let mut on = On::Next;
    if let Some(after) = rest.strip_prefix("tomorrow").filter(|after| after.starts_with(' ')) {
        on = On::Tomorrow;
        rest = after_at(after);
    } else if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        let month = month_of(&rest[..letters])?;
        let after = rest[letters..].trim_start_matches(' ');
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if !(1..=2).contains(&digits) {
            return None;
        }
        let day: i64 = after[..digits].parse().ok()?;
        if !(1..=31).contains(&day) {
            return None;
        }
        on = On::Date { month, day };
        rest = after_at(after[digits..].trim_start_matches(','));
    }
    let (seconds, after) = clock_of(rest)?;
    Some((on, seconds, after))
}

/// The instant at which the wall clock of `zone` says `seconds` into the day `day` (a day number as the clock counts them), if that is after
/// `now`. A clock that is said twice in a night (the hour that a clock repeats) is the first of the two that is still ahead; one that is
/// never said (the hour that a clock skips) is the instant that the clock jumps over it, as a schedule reads it.
fn moment_of(zone: &Zone, day: i64, seconds: i64, now: i64) -> Option<i64> {
    match zone.resolve(day.checked_mul(zone::DAY)?.checked_add(seconds)?) {
        Wall::One(at) | Wall::Skipped(at) => (at > now).then_some(at),
        Wall::Twice(first, second) => [first, second].into_iter().find(|at| *at > now),
    }
}

/// The first moment after `now` that the wall clock of `zone` says `seconds` into the day that `on` names.
fn reset_at(zone: &Zone, on: On, seconds: i64, now: i64) -> Option<i64> {
    let today = now.checked_add(zone.offset_at(now))?.div_euclid(zone::DAY);
    match on {
        On::Next => [today, today.checked_add(1)?].into_iter().find_map(|day| moment_of(zone, day, seconds, now)),
        On::Tomorrow => moment_of(zone, today.checked_add(1)?, seconds, now),
        On::Date { month, day } => {
            let (year, _, _) = zone::civil_from_days(today);
            // A day that the month does not have that year (`Feb 29`, `Nov 31`) is no day of that year.
            [year, year.checked_add(1)?]
                .into_iter()
                .filter(|year| day <= zone::days_in_month(*year, month))
                .find_map(|year| moment_of(zone, zone::days_from_civil(year, month, day), seconds, now))
        }
    }
}

/// When a reset comes that is worded as a clock and the zone it is read in: `resets 6:20pm (Asia/Calcutta)`, `resets tomorrow 9am
/// (Europe/Moscow)`, `resets Nov 14, 5am (Asia/Calcutta)`, with or without an `at`. A clock alone says no place and no day, so with no
/// zone, a zone that this computer has not got, no am or pm, or a clock or a date that is not one, it says nothing (`None`): the same words
/// as before, left out as guesses. `lower` is `words` in lower case; the name of the zone is read from `words`, as the zone files tell
/// `Asia/Calcutta` from `asia/calcutta` on a computer whose disk does.
fn clock_reset(words: &str, lower: &str, now: i64) -> Option<i64> {
    let marker = "resets ";
    let mut from = 0;
    let mut lookups = 0;
    while let Some(found) = lower[from..].find(marker) {
        let at = from + found;
        // A word that only ends in the marker (`unresets 3pm`) is another word.
        let whole = at == 0 || !lower.as_bytes()[at - 1].is_ascii_alphanumeric();
        from = at + marker.len();
        let Some((on, seconds, after)) = whole.then(|| day_and_clock(&lower[from..])).flatten() else { continue };
        // The zone stands in brackets right after the clock; a name is no longer than a zone file's, so a bracket far off is no zone's.
        let Some(inside) = after.trim_start_matches(' ').strip_prefix('(') else { continue };
        let Some(close) = inside.bytes().take(65).position(|byte| byte == b')') else { continue };
        lookups += 1;
        if lookups > MOST_LOOKUPS {
            return None;
        }
        let name = &words[words.len() - inside.len()..][..close];
        if let Some(at) = zone_named(name).and_then(|zone| reset_at(&zone, on, seconds, now)) {
            return Some(at);
        }
    }
    None
}

/// When the window of the agent's limits that it reported full resets, and how far off a reset of that window may be believed: the later one, if more than one is full. None
/// when none is, or when what the agent said was over before `now` (it is a new window, of which nothing is known).
fn full_window_resets(told: &Limits, now: i64) -> Option<(i64, i64)> {
    let live = told.live(now)?;
    [(live.five_hour, FARTHEST), (live.week, FARTHEST), (live.month, FARTHEST_MONTH)]
        .into_iter()
        .filter_map(|(window, farthest)| Some((window.filter(|window| window.used >= 100.0)?.resets_at, farthest)))
        .max()
}

/// When the limit that a turn ended in resets, if that is certain: the failure is worded as a limit, and the agent said when (`said_reset`),
/// or, where its words have no time, reported the window that is full (`told`, what `limits` last read of it). A time that is not in the
/// future, or is further off than a week's window and a day (`FARTHEST`; a month's window and two days, `FARTHEST_MONTH`, for the month that
/// the agent reported full), is no reset to wait for.
pub(crate) fn reset_of(words: &str, told: Option<&Limits>, now: i64) -> Option<i64> {
    if !accounts::is_rate_limit_error(words) {
        return None;
    }
    let (at, farthest) = match said_reset(words, now) {
        Some(at) => (at, FARTHEST),
        None => full_window_resets(told?, now)?,
    };
    (at > now && at <= now.saturating_add(farthest)).then_some(at)
}

// ---- what a Thread stands at -----------------------------------------------------------------------------------------------

/// The failure that the Thread stands at: the row of the footer that ended its last turn, and the words of it, when that turn failed and the
/// agent has nothing to do, nothing is asked of the person and nothing waits (`ChatLog::retry`, what the Retry button stands on). A turn that
/// was only stopped, or ended well, is none.
pub(crate) fn failure_of(log: &ChatLog) -> Option<(usize, &str)> {
    let retry = log.retry()?;
    match log.items.get(retry.row)? {
        Item::Footer { how: How::Failed, words, .. } => Some((retry.row, words.as_str())),
        _ => None,
    }
}

/// Whether a Thread that was waited for is still where its limit left it: with a row, the footer of that very stop is still the end of its
/// last turn (nothing was said after it); with none (the wait was kept by a window that has been closed since, and has no row of this run to
/// compare), the end of the last turn is still a failure worded as a limit. A Thread that was loaded again from the agent's own history has
/// no footers, so nothing says that it stands at a limit and it is left alone.
pub(crate) fn stands_at(log: &ChatLog, row: Option<usize>) -> bool {
    match (row, failure_of(log)) {
        (Some(row), Some((at, _))) => at == row,
        (None, Some((_, words))) => accounts::is_rate_limit_error(words),
        _ => false,
    }
}

/// What a Thread's log says of a stop for a limit that has not been looked at.
pub(crate) struct Stop {
    /// The row of the footer of the turn that failed.
    pub row: usize,
    /// The conversation's own id.
    pub thread: String,
    /// What the turn ended with.
    pub words: String,
    /// The agent's name, as the Sessions panel calls it (`limits::Shown::of` knows an agent by it).
    pub who: String,
}

/// The stop that the Thread stands at, when it has an id to be known by and its last turn failed.
pub(crate) fn stop_of(log: &ChatLog) -> Option<Stop> {
    let thread = log.session.clone().filter(|session| !session.is_empty())?;
    let (row, words) = failure_of(log)?;
    Some(Stop { row, thread, words: words.to_string(), who: log.who.clone() })
}

// ---- the table -----------------------------------------------------------------------------------------------------------------

/// A Thread whose limit has reset and that stood at its stop when it did: one of those that `Continue all` is for (`continue_all.rs`), for as long
/// as it stands there still. It is kept apart from the table because the table lets a Thread go when it is told of, and this is what is told of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Came {
    /// The conversation's own id.
    pub thread: String,
    /// The agent, as the Sessions panel names it: two Threads are stopped by the same limit only if one agent runs both.
    pub who: String,
    /// When the limit reset.
    pub resets_at: i64,
    /// The row of the footer of the stop as it was read; none for a wait that a window that was closed kept.
    pub row: Option<usize>,
    /// The place of the stop in the order the stops were read: the Thread that stopped first has the smallest.
    pub stopped: u64,
}

/// The Threads that are waited for, and what the window has already looked at.
#[derive(Default)]
pub(crate) struct Waits {
    /// The Threads, in the order they were noted; at most `MOST_KEPT`, one for each.
    table: Vec<LimitWait>,
    /// For each pane, how much its Thread had told when it was last looked at: one that has told nothing new is not read again.
    looked: HashMap<PaneId, u64>,
    /// For each pane, the row of the stop that was last read, taken or not: the same stop is never taken twice, though the Thread tells
    /// other things while it stands there.
    seen: HashMap<PaneId, usize>,
    /// The panes whose Thread is up and was found to have told nothing new between two looks. What a Thread holds before that is what it was
    /// told again when the window came to it (see `note_limit_stops`), and no stop in it is news.
    settled: HashSet<PaneId>,
    /// What the Threads that are to go on by themselves at their reset were like when their stop was read (`limit_go_on.rs`). In memory only: a
    /// window that was closed has none, so nothing it kept goes on without the person.
    pub(super) go_on: super::limit_go_on::Goings,
    /// The Threads whose limit has reset and that stood at their stop then, at most `MOST_KEPT`, one for each (`continue_all.rs`). In memory only.
    came: Vec<Came>,
    /// The Threads that a run of `Continue all` has still to tell: a second press, or the palette's command, leaves them to that run.
    pub(super) going: HashSet<String>,
    /// For each Thread that is waited for, the place of its stop in the order the stops were noted, and the last place given.
    noted: HashMap<String, u64>,
    order: u64,
}

#[cfg(test)]
impl Waits {
    /// The panes this keeps something for: the walk of the window's model looks that none is a pane that is gone.
    #[cfg(unix)]
    pub(super) fn panes_kept(&self) -> Vec<(&'static str, Vec<PaneId>)> {
        vec![
            ("limit_waits.looked", self.looked.keys().copied().collect()),
            ("limit_waits.seen", self.seen.keys().copied().collect()),
            ("limit_waits.settled", self.settled.iter().copied().collect()),
        ]
    }

    /// How many Threads are waited for.
    pub(super) fn waited_for(&self) -> usize {
        self.table.len()
    }
}

/// What one look read of a Thread's log.
struct Look {
    pane: PaneId,
    /// How much it had told (`ChatLog::told`).
    told: u64,
    rows: usize,
    /// The agent is up and not over.
    up: bool,
    /// The stop its last turn ended in, when it ended in a failure.
    stop: Option<Stop>,
}

impl Waits {
    /// What the layout file kept, read at `now`: a reset that has come while the window was closed is not waited for (and so never told at
    /// the start), one that is further than `FARTHEST_MONTH` is not believed, a Thread is there once, and no more than `MOST_KEPT` stay.
    pub(crate) fn load(saved: &[LimitWait], now: i64) -> Waits {
        let mut waits = Waits::default();
        for wait in saved {
            waits.note(LimitWait { row: None, ..wait.clone() }, now);
        }
        waits
    }

    /// Forgets what was looked at: the next look reads every Thread over, and no stop that a Thread holds then is news.
    fn unsettle(&mut self) {
        self.looked.clear();
        self.seen.clear();
        self.settled.clear();
    }

    /// What the layout file keeps.
    pub(crate) fn saved(&self) -> Vec<LimitWait> {
        self.table.clone()
    }

    /// The Threads that are waited for, in the order they were noted.
    pub(super) fn waiting(&self) -> &[LimitWait] {
        &self.table
    }

    /// A Thread stopped for its limit, and it resets at `wait.resets_at`. Whether the table took it: not one with no id, nor one that resets
    /// before `now` or past `FARTHEST_MONTH`, nor a stop that is already there (same Thread, same row). A Thread has one stop at a time: a new one
    /// takes the place of the one before. When the table is full the one that was noted longest ago goes.
    pub(crate) fn note(&mut self, wait: LimitWait, now: i64) -> bool {
        if wait.thread.is_empty() || wait.resets_at <= now || wait.resets_at > now.saturating_add(FARTHEST_MONTH) {
            return false;
        }
        // The same stop read a second time (the Thread was told again from its beginning): what was counted when it happened is the better
        // time, a later reading is only later.
        if wait.row.is_some() && self.table.iter().any(|held| held.thread == wait.thread && held.row == wait.row) {
            return false;
        }
        self.table.retain(|held| held.thread != wait.thread);
        if self.table.len() >= MOST_KEPT {
            let gone = self.table.remove(0);
            self.noted.remove(&gone.thread);
        }
        self.order += 1;
        self.noted.insert(wait.thread.clone(), self.order);
        self.table.push(wait);
        true
    }

    /// The place of this Thread's stop in the order the stops were noted, and it is let go of: the Thread has come (its limit has reset) and is kept as
    /// a `Came` from now. A Thread that was never noted is last.
    pub(super) fn take_order(&mut self, thread: &str) -> u64 {
        self.noted.remove(thread).unwrap_or(u64::MAX)
    }

    /// A Thread whose limit has reset and that stands at its stop. It takes the place of the same Thread's earlier one; one that reset more than a day
    /// before `now` goes, and so does the oldest when `MOST_KEPT` are kept.
    pub(super) fn came(&mut self, came: Came, now: i64) {
        self.came.retain(|held| held.thread != came.thread && held.resets_at.saturating_add(86_400) > now);
        if self.came.len() >= MOST_KEPT {
            self.came.remove(0);
        }
        self.came.push(came);
    }

    /// The Threads that came, in the order they came.
    pub(super) fn came_list(&self) -> &[Came] {
        &self.came
    }

    /// The Threads whose limit has reset by `now`, soonest first; they are not waited for any more, so each is told of once.
    pub(crate) fn due(&mut self, now: i64) -> Vec<LimitWait> {
        let (mut due, kept): (Vec<LimitWait>, Vec<LimitWait>) = std::mem::take(&mut self.table).into_iter().partition(|wait| wait.resets_at <= now);
        self.table = kept;
        due.sort_by_key(|wait| wait.resets_at);
        due
    }

    /// When the soonest reset is, if any is waited for.
    #[cfg(test)]
    pub(crate) fn next(&self) -> Option<i64> {
        self.table.iter().map(|wait| wait.resets_at).min()
    }

    /// A Thread that is no longer waited for (it was closed, or it went on by itself).
    #[cfg(test)]
    pub(crate) fn forget(&mut self, thread: &str) -> bool {
        let before = self.table.len();
        self.table.retain(|held| held.thread != thread);
        self.table.len() != before
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.table.len()
    }
}

// ---- the window ---------------------------------------------------------------------------------------------------------------

impl Workspace {
    /// Looks at the Threads and at the time, once a tick of the window (`look_for_quiet`).
    pub(super) fn look_at_limits(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.look_at_limits_at(limits::now(), window, cx);
    }

    /// What `look_at_limits` does at the time `now`: the Threads that stopped for a limit since the last look are noted (when the person wants
    /// to be told: both switches of the page, `Banners` and `Tell me when a limit resets`), and each Thread whose limit has reset is told of,
    /// once, and let go.
    pub(crate) fn look_at_limits_at(&mut self, now: i64, window: &Window, cx: &mut Context<Self>) {
        let on = self.config.notifications.enabled && self.config.notifications.limit_reset;
        // Going on by itself (`limit_go_on.rs`) needs the stops noted too, with or without the banner.
        let go_on = self.config.limit_go_on;
        let mut changed = false;
        if on || go_on {
            changed |= self.note_limit_stops(now, cx);
        } else {
            // Nothing is read while the person does not want it, so what a Thread holds when they do is not news.
            self.limit_waits.unsettle();
        }
        if go_on {
            self.plan_go_ons(cx);
        } else {
            self.limit_waits.go_on.clear_plans();
        }
        let due = self.limit_waits.due(now);
        changed |= !due.is_empty();
        let mut told = Vec::new();
        for wait in due {
            // A Thread that went on by itself needs no banner for the same reset; one that was held (or could not be told) falls back to it.
            if go_on && self.go_on_by_itself(&wait, now, cx) {
                continue;
            }
            // It stands at its stop with its limit reset: `Continue all` counts it, with the banner or without (`continue_all.rs`). Every Thread that
            // came at this look is counted before the first banner is told, so that each of them says how many stand stopped with it.
            self.note_came(&wait, now, cx);
            told.push(wait);
        }
        if on {
            for wait in told {
                self.limit_came(wait, window, cx);
            }
        }
        if changed {
            self.touch(cx);
        }
    }

    /// Reads the Threads that told something new since they were last read, and notes each that stands at a stop for a limit whose reset is
    /// certain. Whether the table changed. A relative time (`try again in 2h`) is counted from now, which is the moment the stop was read: no
    /// later than a tick after it happened, so a reset is never taken to be sooner than it is, and a stop that was read once is never read again
    /// (a row at or before the last that was read is the same stop, or an older one).
    ///
    /// A stop is news only to a Thread that has SETTLED: it is up, and between two looks it told nothing. A window that is opened later, or
    /// finds a computer again, is told all of a Thread again, and the stops that are in it are of a time that nothing here knows (a time
    /// counted from now would be later than the limit's own, and the banner late); until the Thread settles (and while its agent is not up,
    /// which is when it is told again), what it holds is only read as the place that later stops are counted from. A Thread that the window
    /// kept as waited for from before is in the table already (`Waits::load`).
    fn note_limit_stops(&mut self, now: i64, cx: &mut Context<Self>) -> bool {
        let mut looks: Vec<Look> = Vec::new();
        let mut quiet: Vec<PaneId> = Vec::new();
        for (&id, pane) in &self.panes {
            let terminal = pane.terminal.read(cx);
            let Some(log) = terminal.chat() else { continue };
            let up = log.ready && !log.over;
            if self.limit_waits.looked.get(&id) == Some(&log.told) {
                if up {
                    quiet.push(id);
                }
                continue;
            }
            looks.push(Look { pane: id, told: log.told, rows: log.items.len(), up, stop: stop_of(log) });
        }
        let present: HashSet<PaneId> = self.panes.keys().copied().collect();
        self.limit_waits.looked.retain(|id, _| present.contains(id));
        self.limit_waits.seen.retain(|id, _| present.contains(id));
        self.limit_waits.settled.retain(|id| present.contains(id));
        self.limit_waits.settled.extend(quiet);
        // The panes are a map, so what two Threads that stopped between the same two looks were read in is the pane numbers', not chance: the order in which
        // the stops are noted is the one that `Continue all` goes through (`continue_all.rs`).
        looks.sort_by_key(|look| look.pane);
        let mut changed = false;
        for Look { pane: id, told, rows, up, stop } in looks {
            self.limit_waits.looked.insert(id, told);
            if !up {
                self.limit_waits.settled.remove(&id);
            }
            // A Thread that has fewer rows than the last stop that was read was made again from nothing: what it says is new.
            if self.limit_waits.seen.get(&id).is_some_and(|row| *row >= rows) {
                self.limit_waits.seen.remove(&id);
            }
            let Some(stop) = stop else { continue };
            if !self.limit_waits.settled.contains(&id) {
                self.limit_waits.seen.insert(id, stop.row);
                continue;
            }
            if self.limit_waits.seen.get(&id).is_some_and(|row| stop.row <= *row) {
                continue;
            }
            self.limit_waits.seen.insert(id, stop.row);
            let told_of = limits::shown().of(&stop.who).cloned();
            let Some(resets_at) = reset_of(&stop.words, told_of.as_ref(), now) else { continue };
            let name = self.pane_name(id, cx);
            changed |= self.limit_waits.note(LimitWait { thread: stop.thread, name, resets_at, row: Some(stop.row) }, now);
        }
        changed
    }

    /// The pane that holds the conversation `thread`, when any does.
    pub(super) fn pane_of_thread(&self, thread: &str, cx: &gpui_kit::App) -> Option<PaneId> {
        let mut found: Vec<PaneId> = self
            .panes
            .iter()
            .filter(|(_, pane)| pane.terminal.read(cx).chat().is_some_and(|log| log.session.as_deref() == Some(thread)))
            .map(|(&id, _)| id)
            .collect();
        found.sort_unstable();
        found.first().copied()
    }

    /// A Thread's limit has reset. If the person is away and the Thread still stands where the limit left it, the system is told, once. Nothing
    /// is said for a pane that is gone, a Terminal (it has no engine to ask), a person who is in front of the window (they see the Thread; every
    /// banner is told only while the window is away), or a Thread that has gone on since.
    fn limit_came(&mut self, wait: LimitWait, window: &Window, cx: &mut Context<Self>) {
        let Some(id) = self.pane_of_thread(&wait.thread, cx) else { return };
        // A muted tab is told of nothing, a reset included (`tab_mute.rs`).
        if notify::window_active(window) || self.pane_muted(id) {
            return;
        }
        let Some(pane) = self.panes.get(&id) else { return };
        let standing = pane.chat.is_some() && pane.terminal.read(cx).chat().is_some_and(|log| stands_at(log, wait.row));
        if !standing {
            return;
        }
        let name = match self.pane_name(id, cx) {
            name if name.trim().is_empty() => wait.name.clone(),
            name => name,
        };
        let title = format!("Limit reset: {name}");
        let title = match &self.machine {
            Some(machine) => format!("{machine} \u{b7} {title}"),
            None => title,
        };
        let note = Note {
            machine: self.machine.clone(),
            pane: id,
            kind: Kind::Reset,
            title,
            body: "It stopped at its limit and can go on".to_string(),
        };
        let all = self.stopped_with(&wait.thread, cx).len();
        cx.emit(WorkspaceEvent::LimitReset { note, thread: wait.thread, all });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Event, How};
    use crate::limits::Window as Used;

    const NOW: i64 = 1_790_000_000;

    fn wait(thread: &str, resets_at: i64) -> LimitWait {
        LimitWait { thread: thread.to_string(), name: format!("name of {thread}"), resets_at, row: None }
    }

    fn told(five_hour: Option<(f32, i64)>, week: Option<(f32, i64)>) -> Limits {
        let window = |pair: Option<(f32, i64)>| pair.map(|(used, resets_at)| Used { used, resets_at });
        Limits { five_hour: window(five_hour), week: window(week), month: None, seen_at: NOW, plan: None }
    }

    /// A Thread that is up, was asked something, and whose turn ended as `how` with `words`.
    fn log(how: How, words: &str) -> ChatLog {
        let mut log = ChatLog::default();
        for event in [
            Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) },
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Done { how, words: words.into(), secs: 3 },
        ] {
            log.apply(event);
        }
        log
    }

    // ---- what is said of a reset

    #[test]
    fn a_span_is_read_whole_or_not_at_all() {
        assert_eq!(span("2h"), Some(7200));
        assert_eq!(span("20s."), Some(20));
        assert_eq!(span("1 hour and 5 minutes"), Some(3900));
        assert_eq!(span("3 days 4 hours 5 minutes."), Some(3 * 86_400 + 4 * 3600 + 300));
        assert_eq!(span("1h 5m (Europe/Moscow)"), Some(3900));
        assert_eq!(span("2 weeks"), Some(14 * 86_400));
        // An estimate, a number of something else, a part that cannot be read: nothing is taken from it.
        for not in ["about 2 hours", "a few minutes", "5 requests", "3 hours 4 requests", "", "0s", "h", "99999999999999999999 hours"] {
            assert_eq!(span(not), None, "{not:?}");
        }
    }

    #[test]
    fn the_words_of_the_agents_that_say_when_are_read_and_the_ones_that_only_guess_are_not() {
        let said = |words: &str| said_reset(words, NOW);
        assert_eq!(said("You've hit your usage limit. Try again in 3 days 4 hours 5 minutes."), Some(NOW + 3 * 86_400 + 4 * 3600 + 300));
        assert_eq!(said("rate_limit_error: 5-hour limit reached · resets in 2h (try again in 2h)"), Some(NOW + 7200));
        assert_eq!(said("Rate limit reached. Retry in 20s"), Some(NOW + 20));
        // Claude Code's own form puts the time stamp after a bar, whole.
        assert_eq!(said("Claude AI usage limit reached|1790003600"), Some(1_790_003_600));
        assert_eq!(said("Claude AI usage limit reached|1790003600123"), Some(1_790_003_600));
        assert_eq!(said(r#"{"error":{"type":"usage_limit_reached","resets_at":1790007200,"resets_in_seconds":7200}}"#), Some(1_790_007_200));
        assert_eq!(said(r#"{"retry_after": 90}"#), Some(NOW + 90));
        // A clock time with no zone says no day and no place (one with its zone is read: `a_clock_and_a_zone_say_when_it_resets`); an `about`
        // says it is not exact; nothing says nothing.
        for guess in [
            "You've hit your limit · resets 7pm",
            "Try again in about 2 hours",
            "Usage limit reached. Try again later.",
            "Claude AI usage limit reached|12",
            "unreset in 2h",
            "",
        ] {
            assert_eq!(said(guess), None, "{guess:?}");
        }
    }

    /// A moment as UTC says it.
    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        crate::zone::days_from_civil(year, month, day) * crate::zone::DAY + hour * 3600 + minute * 60
    }

    /// Whether this computer has the time zone files of these places (a Windows one has none): a test that names a place says so and stands down.
    fn has_zones(names: &[&str]) -> bool {
        let missing = names.iter().find(|name| crate::zone::Zone::named(name).is_err());
        if let Some(name) = missing {
            println!("SKIPPED: {name} is not in this computer's time zone files");
        }
        missing.is_none()
    }

    #[test]
    fn a_clock_and_a_zone_say_when_it_resets() {
        if !has_zones(&["Asia/Calcutta", "Europe/Moscow"]) {
            return;
        }
        // 2026-11-10 03:30 UTC is 09:00 in Calcutta and 06:30 in Moscow.
        let now = utc(2026, 11, 10, 3, 30);
        let said = |words: &str| said_reset(words, now);
        // The first moment after now at that clock; the day after the zone's today for `tomorrow`; the date, in the first year that is ahead.
        assert_eq!(said("5-hour limit reached · resets 6:20pm (Asia/Calcutta)"), Some(utc(2026, 11, 10, 12, 50)));
        assert_eq!(said("You've hit your limit · resets tomorrow 9am (Europe/Moscow)"), Some(utc(2026, 11, 11, 6, 0)));
        assert_eq!(said("Weekly limit reached · resets Nov 14, 5am (Asia/Calcutta)"), Some(utc(2026, 11, 13, 23, 30)));
        assert_eq!(said("5-hour limit reached · resets 3pm (Europe/Moscow)"), Some(utc(2026, 11, 10, 12, 0)));
        // A clock that has passed today is the one of tomorrow; `at` and the capitals of the words change nothing.
        assert_eq!(said("You've hit your limit · resets at 6AM (Europe/Moscow)"), Some(utc(2026, 11, 11, 3, 0)));
        // `tomorrow` is the next day of the zone, also for a clock that has not passed today (the first moment after now plus a day would be the day after).
        assert_eq!(said("You've hit your limit · resets tomorrow 6am (Europe/Moscow)"), Some(utc(2026, 11, 11, 3, 0)));
        assert_eq!(said("You've hit your limit · resets tomorrow 9:30am (Europe/Moscow)"), Some(utc(2026, 11, 11, 6, 30)));
        assert_eq!(said("You've hit your limit · resets Nov 14 at 5am (Asia/Calcutta)"), Some(utc(2026, 11, 13, 23, 30)));
        // The date goes into the next year when this year's has passed.
        assert_eq!(said_reset("limit reached · resets Jan 2, 5am (UTC)", utc(2026, 12, 30, 12, 0)), Some(utc(2027, 1, 2, 5, 0)));
        // The farthest that a week and a day can hold still bounds it.
        assert_eq!(reset_of("it failed: 5-hour limit reached · resets Nov 14, 5am (UTC)", None, now), Some(utc(2026, 11, 14, 5, 0)));
        assert_eq!(reset_of("it failed: 5-hour limit reached · resets Nov 14, 5am (UTC)", None, utc(2026, 9, 21, 12, 0)), None);
    }

    #[test]
    fn midnight_and_noon_are_12am_and_12pm_in_a_zone_that_needs_no_file() {
        let now = utc(2026, 11, 10, 3, 30);
        assert_eq!(said_reset("5-hour limit reached · resets 12am (UTC)", now), Some(utc(2026, 11, 11, 0, 0)));
        assert_eq!(said_reset("5-hour limit reached · resets 12pm (UTC)", now), Some(utc(2026, 11, 10, 12, 0)));
        assert_eq!(said_reset("5-hour limit reached · resets 12:30am (UTC)", now), Some(utc(2026, 11, 11, 0, 30)));
        assert_eq!(said_reset("5-hour limit reached · resets 11:59pm (UTC+3)", now), Some(utc(2026, 11, 10, 20, 59)));
    }

    #[test]
    fn a_clock_that_is_not_whole_or_has_no_zone_that_is_known_says_nothing() {
        let now = utc(2026, 11, 10, 3, 30);
        for guess in [
            // No zone, a zone that is not one, a zone that is not named.
            "5-hour limit reached · resets 3pm",
            "5-hour limit reached · resets 3pm ()",
            "5-hour limit reached · resets 3pm (Nowhere/Land)",
            "5-hour limit reached · resets 3pm (soon)",
            "5-hour limit reached · resets 3pm (../../etc/passwd)",
            "5-hour limit reached · resets 3pm UTC",
            // No am or pm, a clock that is not one.
            "5-hour limit reached · resets 15:00 (UTC)",
            "5-hour limit reached · resets 3 (UTC)",
            "5-hour limit reached · resets 0am (UTC)",
            "5-hour limit reached · resets 13pm (UTC)",
            "5-hour limit reached · resets 3:75pm (UTC)",
            "5-hour limit reached · resets 3:5pm (UTC)",
            "5-hour limit reached · resets 5amazing (UTC)",
            // A date that is not one.
            "5-hour limit reached · resets Nov 31, 5am (UTC)",
            "5-hour limit reached · resets Nov 0, 5am (UTC)",
            "5-hour limit reached · resets Feb 29, 5am (UTC)",
            "5-hour limit reached · resets Foo 14, 5am (UTC)",
            "5-hour limit reached · resets Nov, 5am (UTC)",
            // A word that only ends in `resets`.
            "5-hour limit unresets 3pm (UTC)",
        ] {
            assert_eq!(said_reset(guess, now), None, "{guess:?}");
        }
    }

    #[test]
    fn a_reset_in_a_span_wins_over_a_clock_in_the_same_words() {
        let now = utc(2026, 11, 10, 3, 30);
        assert_eq!(said_reset("5-hour limit reached · resets in 2h · resets 9pm (UTC)", now), Some(now + 7200));
    }

    #[test]
    fn a_clock_that_a_zone_skips_or_says_twice_is_the_instant_of_the_jump_or_the_first_time_that_is_ahead() {
        // Central Europe: the clock goes from 02:00 to 03:00 on 2027-03-28 and from 03:00 back to 02:00 on 2027-10-31, both at 01:00 UTC.
        let zone = Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        let half_past_two = 2 * 3600 + 30 * 60;
        // The night that skips 02:00 to 03:00 has no 02:30: the reset is when the clock jumps over it.
        assert_eq!(reset_at(&zone, On::Tomorrow, half_past_two, utc(2027, 3, 27, 21, 0)), Some(utc(2027, 3, 28, 1, 0)));
        // The night that says 02:30 twice (at 00:30 and at 01:30 UTC): the first of them that is still ahead, and the next day's once it is over.
        assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 0, 10)), Some(utc(2027, 10, 31, 0, 30)));
        assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 0, 45)), Some(utc(2027, 10, 31, 1, 30)));
        assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 10, 31, 1, 45)), Some(utc(2027, 11, 1, 1, 30)));
        // An ordinary hour on the day of the change is read with the offset that the clock has then, not the one it has now.
        assert_eq!(reset_at(&zone, On::Date { month: 3, day: 28 }, 9 * 3600, utc(2027, 3, 20, 12, 0)), Some(utc(2027, 3, 28, 7, 0)));
        // A clock that has jumped over the hour already is the next day's.
        assert_eq!(reset_at(&zone, On::Next, half_past_two, utc(2027, 3, 28, 1, 30)), Some(utc(2027, 3, 29, 0, 30)));
    }

    #[test]
    fn the_day_of_a_clock_is_the_day_of_its_zone_and_not_of_utc() {
        // At 22:30 UTC it is already the 16th at 04:00 in a zone 5 hours 30 minutes ahead, so its tomorrow is the 17th.
        let ahead = Zone::fixed("ahead", 5 * 3600 + 1800);
        let late = utc(2027, 1, 15, 22, 30);
        assert_eq!(reset_at(&ahead, On::Tomorrow, 9 * 3600, late), Some(utc(2027, 1, 17, 3, 30)));
        assert_eq!(reset_at(&ahead, On::Next, 9 * 3600, late), Some(utc(2027, 1, 16, 3, 30)));
        // At 02:00 UTC it is still the 15th at 18:00 in a zone 8 hours behind: today's 9am has gone, and the next is the 16th's.
        let behind = Zone::fixed("behind", -8 * 3600);
        assert_eq!(reset_at(&behind, On::Next, 9 * 3600, utc(2027, 1, 16, 2, 0)), Some(utc(2027, 1, 16, 17, 0)));
        // `tomorrow` is the zone's next day also when the clock is still ahead today.
        assert_eq!(reset_at(&behind, On::Tomorrow, 20 * 3600, utc(2027, 1, 16, 2, 0)), Some(utc(2027, 1, 17, 4, 0)));
        // The first moment AFTER now: the very second of the clock is today's already gone.
        let here = Zone::utc();
        assert_eq!(reset_at(&here, On::Next, 9 * 3600, utc(2027, 1, 15, 9, 0)), Some(utc(2027, 1, 16, 9, 0)));
    }

    #[test]
    fn a_date_goes_into_the_next_year_when_this_years_is_over_and_skips_a_year_that_has_no_such_day() {
        let zone = Zone::utc();
        let new_year = On::Date { month: 1, day: 1 };
        assert_eq!(reset_at(&zone, new_year, 0, utc(2026, 12, 31, 23, 30)), Some(utc(2027, 1, 1, 0, 0)));
        assert_eq!(reset_at(&zone, new_year, 0, utc(2027, 1, 1, 0, 0)), Some(utc(2028, 1, 1, 0, 0)));
        // The 29th of February is in the next year that has one, and a text that says it in a year that cannot is not read.
        let leap_day = On::Date { month: 2, day: 29 };
        assert_eq!(reset_at(&zone, leap_day, 5 * 3600, utc(2027, 12, 30, 12, 0)), Some(utc(2028, 2, 29, 5, 0)));
        assert_eq!(reset_at(&zone, leap_day, 5 * 3600, utc(2026, 11, 10, 12, 0)), None);
        assert_eq!(reset_at(&zone, On::Date { month: 4, day: 31 }, 0, utc(2026, 11, 10, 12, 0)), None);
    }

    #[test]
    fn the_zones_that_words_name_are_asked_for_as_they_were_written_and_a_text_of_many_asks_for_few() {
        ZONES.with(|zones| zones.borrow_mut().clear());
        let now = utc(2026, 11, 10, 3, 30);
        let kept = || ZONES.with(|zones| zones.borrow().iter().map(|(name, _)| name.clone()).collect::<Vec<_>>());
        // The name is read from the words as they were written (`Asia/Calcutta`, not `asia/calcutta`), whether or not this computer has it.
        said_reset("5-hour limit reached · resets 3pm (Asia/Calcutta)", now);
        assert_eq!(kept(), ["Asia/Calcutta"]);
        // The same words again, at every frame, ask nothing more of the disk: the zone, or that there is none, is kept.
        said_reset("5-hour limit reached · resets 3pm (Asia/Calcutta)", now);
        said_reset("5-hour limit reached · resets 4pm (Asia/Calcutta)", now);
        assert_eq!(kept(), ["Asia/Calcutta"]);
        // A text that names a thousand zones is made to ask after a few, whatever they are, and the list never grows past its bound.
        ZONES.with(|zones| zones.borrow_mut().clear());
        let many: String = (0..1000).map(|n| format!("resets 3pm (Nowhere/Land{n}) ")).collect();
        assert_eq!(said_reset(&many, now), None);
        assert_eq!(kept().len(), MOST_LOOKUPS);
        for n in 0..100 {
            said_reset(&format!("resets 3pm (Nowhere/Place{n})"), now);
        }
        assert_eq!(kept().len(), MOST_ZONES);
    }

    #[test]
    fn a_text_of_nothing_but_the_marker_and_half_a_clock_says_nothing_and_asks_for_no_zone() {
        // The marker alone, a clock with no zone, a bracket that never closes, a day with no clock, a word that only ends in the marker: each is
        // left at the first bracket or word that is wrong, so none asks the disk for a zone.
        ZONES.with(|zones| zones.borrow_mut().clear());
        let now = utc(2026, 11, 10, 3, 30);
        for unit in ["resets ", "resets 3pm ", "resets 3pm (", "resets tomorrow ", "resets Nov 14, 5am (UTC", "unresets 3pm (UTC) "] {
            let text = unit.repeat(200_000 / unit.len());
            assert_eq!(said_reset(&text, now), None, "{unit:?}");
        }
        assert!(ZONES.with(|zones| zones.borrow().is_empty()));
    }

    #[test]
    fn a_reset_is_certain_only_for_a_limit_with_a_time_in_the_future_that_a_week_can_hold() {
        let words = "it failed: You've hit your usage limit. Try again in 2 hours.";
        assert_eq!(reset_of(words, None, NOW), Some(NOW + 7200));
        // Not worded as a limit: whatever else it says, it is no stop for a limit.
        assert_eq!(reset_of("it failed: the file is not there. Try again in 2 hours.", None, NOW), None);
        assert_eq!(reset_of("it failed: ECONNRESET", None, NOW), None);
        // Words of a limit with no time are left out, and so is a time that is not believed.
        assert_eq!(reset_of("it failed: usage limit reached", None, NOW), None);
        assert_eq!(reset_of("it failed: usage limit reached|1700000000", None, NOW), None, "in the past");
        assert_eq!(reset_of("it failed: usage limit reached. Try again in 9 days", None, NOW), None, "past a week and a day");
        assert_eq!(reset_of("it failed: usage limit reached. Try again in 8 days", None, NOW), Some(NOW + 8 * 86_400));
    }

    #[test]
    fn a_month_that_is_full_has_its_own_reach_and_the_words_keep_the_weeks() {
        let words = "it failed: usage limit reached";
        let month = |used: f32, after: i64| Limits { month: Some(Used { used, resets_at: NOW + after }), ..Limits::default() };
        // A month's window that is full resets in up to a month and two days; the week's bound would have left it out.
        assert_eq!(reset_of(words, Some(&month(100.0, 20 * 86_400)), NOW), Some(NOW + 20 * 86_400));
        assert_eq!(reset_of(words, Some(&month(100.0, FARTHEST_MONTH)), NOW), Some(NOW + FARTHEST_MONTH));
        assert_eq!(reset_of(words, Some(&month(100.0, FARTHEST_MONTH + 1)), NOW), None, "past a month and two days");
        assert_eq!(reset_of(words, Some(&month(99.0, 20 * 86_400)), NOW), None, "not full");
        // A week's that is full still stops at a week and a day.
        let week = Limits { week: Some(Used { used: 100.0, resets_at: NOW + FARTHEST + 1 }), ..Limits::default() };
        assert_eq!(reset_of(words, Some(&week), NOW), None);
        // The agent's own words are held to the week's bound as before.
        assert_eq!(reset_of("it failed: usage limit reached. Try again in 20 days", Some(&month(100.0, 20 * 86_400)), NOW), None);
    }

    #[test]
    fn where_the_words_have_no_time_the_window_the_agent_reported_full_has_it() {
        let words = "it failed: 5-hour limit reached";
        // The five hours are full: they reset when the agent said.
        assert_eq!(reset_of(words, Some(&told(Some((100.0, NOW + 3000)), Some((40.0, NOW + 400_000)))), NOW), Some(NOW + 3000));
        // Both are full: the Thread can go on when both have reset.
        assert_eq!(reset_of(words, Some(&told(Some((100.0, NOW + 3000)), Some((100.0, NOW + 400_000)))), NOW), Some(NOW + 400_000));
        // Not full, or over already, or not told at all: nothing is certain.
        assert_eq!(reset_of(words, Some(&told(Some((97.0, NOW + 3000)), None)), NOW), None);
        assert_eq!(reset_of(words, Some(&told(Some((100.0, NOW - 5)), None)), NOW), None);
        assert_eq!(reset_of(words, Some(&Limits::default()), NOW), None);
        // What the words say wins over what was read a while ago.
        assert_eq!(reset_of("it failed: 5-hour limit reached. Resets in 1h", Some(&told(Some((100.0, NOW + 3000)), None)), NOW), Some(NOW + 3600));
        // A full window does not make a stop of what is no limit.
        assert_eq!(reset_of("it failed: ECONNRESET", Some(&told(Some((100.0, NOW + 3000)), None)), NOW), None);
    }

    // ---- what a Thread stands at

    #[test]
    fn a_thread_that_failed_stands_at_the_failure_and_one_that_was_stopped_or_ended_well_does_not() {
        let failed = log(How::Failed, "it failed: usage limit reached. Try again in 2h");
        let (row, words) = failure_of(&failed).expect("the last turn failed");
        assert!(words.contains("usage limit") && matches!(failed.items[row], Item::Footer { how: How::Failed, .. }));
        assert!(failure_of(&log(How::Stopped, "stopped")).is_none());
        assert!(failure_of(&log(How::Fine, "done")).is_none());
        let stop = stop_of(&failed).expect("it has an id and a failure");
        assert_eq!((stop.thread.as_str(), stop.who.as_str(), stop.row), ("s-1", "Claude Code", row));
        // A Thread that has no id cannot be told of by it.
        let mut nameless = ChatLog::default();
        for event in [
            Event::Hello { who: "A".into(), cwd: "/w".into(), ready: true, session: None },
            Event::User { text: "go".into(), queued: false, files: Vec::new() },
            Event::Done { how: How::Failed, words: "it failed: usage limit reached".into(), secs: 1 },
        ] {
            nameless.apply(event);
        }
        assert!(failure_of(&nameless).is_some() && stop_of(&nameless).is_none());
    }

    #[test]
    fn a_thread_that_has_gone_on_since_its_stop_does_not_stand_there_any_more() {
        let mut thread = log(How::Failed, "it failed: usage limit reached. Try again in 2h");
        let (row, _) = failure_of(&thread).unwrap();
        assert!(stands_at(&thread, Some(row)) && stands_at(&thread, None));
        // The person said something, and the agent is at work: the stop is not what the Thread is at.
        thread.apply(Event::User { text: "never mind".into(), queued: false, files: Vec::new() });
        thread.apply(Event::Working { doing: Some("thinking".into()), secs: 0 });
        assert!(!stands_at(&thread, Some(row)) && !stands_at(&thread, None));
        // It ended well after that: the old stop is not the end of the last turn any more, whether the stop's row is known or not.
        thread.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
        assert!(!stands_at(&thread, Some(row)) && !stands_at(&thread, None), "it has nothing to do, but that does not say it stands at a limit");
    }

    #[test]
    fn a_wait_that_was_kept_has_no_row_and_wants_the_end_of_the_last_turn_to_be_a_limit_still() {
        // A failure that no words call a limit is not what a kept wait was for; and a Thread that has no footer at all (loaded again from
        // the agent's own history) says nothing, so it is left alone.
        assert!(!stands_at(&log(How::Failed, "it failed: ECONNRESET"), None));
        assert!(!stands_at(&log(How::Stopped, "usage limit reached. Try again in 2h"), None));
        let mut loaded = ChatLog::default();
        for event in [
            Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) },
            Event::Said { text: "an earlier answer".into(), fresh: false },
        ] {
            loaded.apply(event);
        }
        assert!(!stands_at(&loaded, None) && !stands_at(&loaded, Some(0)));
    }

    #[test]
    fn a_thread_that_is_over_or_has_something_waiting_does_not_stand_at_its_stop() {
        let mut thread = log(How::Failed, "it failed: usage limit reached");
        assert!(stands_at(&thread, None), "nothing waits: it stands there");
        thread.apply(Event::User { text: "and this".into(), queued: true, files: Vec::new() });
        assert!(!stands_at(&thread, None), "a message waits its turn");
        let mut over = log(How::Failed, "it failed: usage limit reached");
        over.apply(Event::Over);
        assert!(!stands_at(&over, None), "its agent is gone");
    }

    // ---- the table

    #[test]
    fn a_thread_is_waited_for_once_and_a_new_stop_takes_the_place_of_the_old_one() {
        let mut waits = Waits::default();
        assert!(waits.note(wait("a", NOW + 100), NOW) && waits.note(wait("b", NOW + 50), NOW));
        assert_eq!((waits.len(), waits.next()), (2, Some(NOW + 50)));
        assert!(waits.note(wait("a", NOW + 900), NOW));
        assert_eq!(waits.len(), 2, "the Thread `a` is there once");
        assert_eq!(waits.saved().iter().find(|held| held.thread == "a").map(|held| held.resets_at), Some(NOW + 900));
        assert!(waits.forget("a") && !waits.forget("a"));
        assert_eq!(waits.len(), 1);
    }

    #[test]
    fn the_same_stop_read_a_second_time_keeps_the_time_it_was_noted_with() {
        let at_row = |thread: &str, row: usize, resets_at: i64| LimitWait { row: Some(row), ..wait(thread, resets_at) };
        let mut waits = Waits::default();
        assert!(waits.note(at_row("a", 9, NOW + 100), NOW));
        // The Thread was told again from its beginning and the stop is the same row: a time counted later is only later.
        assert!(!waits.note(at_row("a", 9, NOW + 400), NOW + 300));
        assert_eq!(waits.saved()[0].resets_at, NOW + 100);
        // Another row is another stop, which is what the Thread is at now.
        assert!(waits.note(at_row("a", 14, NOW + 700), NOW + 300));
        assert_eq!((waits.len(), waits.saved()[0].resets_at), (1, NOW + 700));
    }

    #[test]
    fn what_is_not_a_limit_to_wait_for_is_not_taken() {
        let mut waits = Waits::default();
        assert!(!waits.note(wait("", NOW + 100), NOW), "no id");
        assert!(!waits.note(wait("a", NOW), NOW), "it is now");
        assert!(!waits.note(wait("a", NOW - 1), NOW), "it was");
        // Mended for design39: the table takes what a month can hold (Codex's month window), so the bound it holds is `FARTHEST_MONTH`; a week's own
        // bound is kept in `reset_of`, which knows which window a time came from.
        assert!(!waits.note(wait("a", NOW + FARTHEST_MONTH + 1), NOW), "too far to be a reset");
        assert_eq!(waits.len(), 0);
        assert!(waits.note(wait("m", NOW + FARTHEST_MONTH), NOW), "a month's reset is held");
    }

    #[test]
    fn the_table_has_a_bound_and_the_one_noted_longest_ago_goes_first() {
        let mut waits = Waits::default();
        for n in 0..MOST_KEPT + 5 {
            assert!(waits.note(wait(&format!("t{n}"), NOW + 1000 + n as i64), NOW));
        }
        assert_eq!(waits.len(), MOST_KEPT);
        let kept: Vec<String> = waits.saved().into_iter().map(|held| held.thread).collect();
        assert!(!kept.contains(&"t0".to_string()) && !kept.contains(&"t4".to_string()));
        assert!(kept.contains(&"t5".to_string()) && kept.contains(&format!("t{}", MOST_KEPT + 4)));
    }

    #[test]
    fn each_thread_whose_limit_has_reset_is_given_once_soonest_first_and_the_rest_wait() {
        let mut waits = Waits::default();
        waits.note(wait("late", NOW + 300), NOW);
        waits.note(wait("soon", NOW + 100), NOW);
        waits.note(wait("sooner", NOW + 50), NOW);
        assert!(waits.due(NOW + 49).is_empty());
        let due = waits.due(NOW + 100);
        assert_eq!(due.iter().map(|held| held.thread.as_str()).collect::<Vec<_>>(), ["sooner", "soon"]);
        assert!(waits.due(NOW + 100).is_empty(), "each is told of once");
        assert_eq!(waits.next(), Some(NOW + 300));
        assert_eq!(waits.due(NOW + 100_000).len(), 1);
        assert_eq!(waits.next(), None);
    }

    #[test]
    fn a_table_that_was_kept_comes_back_without_what_passed_while_the_window_was_closed() {
        let saved = vec![wait("past", NOW + 100), wait("future", NOW + 5000), wait("again", NOW + 4000), wait("again", NOW + 6000), wait("", NOW + 7000)];
        // Opened before any of them: all that can be waited for are, a Thread once, with the later stop.
        let before = Waits::load(&saved, NOW);
        assert_eq!(before.len(), 3);
        assert_eq!(before.saved().iter().find(|held| held.thread == "again").map(|held| held.resets_at), Some(NOW + 6000));
        // Opened after the first had reset: that one is not waited for and so can never be told at the start.
        let mut after = Waits::load(&saved, NOW + 200);
        assert_eq!(after.len(), 2);
        assert!(after.due(NOW + 200).is_empty(), "nothing fires at the start for what passed while it was closed");
        // Opened after all of them: nothing.
        let mut all = Waits::load(&saved, NOW + 10_000);
        assert_eq!(all.len(), 0);
        assert!(all.due(NOW + 10_000).is_empty());
    }

    #[test]
    fn a_row_is_a_fact_of_this_run_only() {
        let kept = vec![LimitWait { row: Some(9), ..wait("a", NOW + 100) }];
        assert_eq!(Waits::load(&kept, NOW).saved()[0].row, None);
    }
}
