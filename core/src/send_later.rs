//! One message that waits for a moment the person chose and is then said to the Thread it was written in, once: the rules of that, with no window and no disk in them.
//!
//! It is neither the queue nor an Automation. The queue holds words for an agent that is at work and says them the moment it is free; an Automation (`schedule`) starts a run again and again on a
//! calendar. This is ONE message of the person's for ONE Thread at ONE time, and the person's words and the Thread's identity are all that it keeps. It lives in a book of its own, outside the
//! queue, so that nothing the person writes in the meantime waits behind it, and the window looks at it from its tick (`ChatView::later_look`).
//!
//! What is promised, and where each part is held:
//!
//! - The moment is chosen as a date and a time on a clock (`choose`: the zone is the computer's and the answer is shown in it, with what the clock does that night where it skips or repeats the
//!   hour), or as the reset of a window of the plan of the account that the Thread runs on, only where the agent has told when it resets (`Basis::Reset`, `Fault::NoReset`: a reset is never made up).
//! - What is kept is the exact recipient (`Who`), the model, the rights it had (`Rights`), the files with what tells each from another at its path (`KeptFile`) and the moment. Never a secret,
//!   a token, the environment or what a file holds.
//! - At the moment the window asks again (`verdict`): the Thread is the one it was written in, the model and the rights are what they were, the files are as they were, nothing stops the words
//!   (`send_policy::may_say_again`), and the plan has room (the account's own reading: `limit_stops`). Anything that changed HOLDS the message for the person; nothing is mended by itself.
//! - A message that is found late is held, never said: a computer that slept, a window that was shut or frozen over the moment, a moment that passed before the first look of a run (`on_time`).
//! - It is said at most once. A look that finds a message due marks it as being said BEFORE it is handed over (`Book::look`), so a second look, a second window (`later_kept::claim`) or a press
//!   of Cancel that comes after finds it taken; a window that ends in between leaves it as one that may have been said (`Held::Unknown`), which is never said again by itself. After the hand-over
//!   the message is the Thread's ordinary one and its fate is the Thread's own book (`send_policy`, `chat_ui::unsent`).
//! - A window that still holds a copy of a message that another window cancelled, took back to change or said finds the file without it at the moment and lets the copy go, never saying it
//!   (`Book::overtaken`).
//!
//! Where words are needed (a refusal, a hold) this file has only the kinds; the window says them.

use crate::limits::{Limits, Period};
use crate::scrollsave::SavedChip;
use crate::send_policy::{self, Facts, FileProblem, KeptFile, Moved, Refusal, Who};
use crate::zone::{DAY, Unix, Wall, Zone};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant, SystemTime};

/// How long, in seconds, the window may go without a look across the moment of a message before the message is held instead of said: a computer that slept, a window that did not run. The
/// window looks about every second, and a busy computer or a window that is not in front stalls for less than this; the lateness of a message that is said is never more than this either. A sleep
/// that is shorter than this does not show in the look, which cannot tell it from a stall: the clocks of the window tell it (`Wakes`), and the window says so to the book (`Book::woke`).
pub const MOST_QUIET: i64 = 90;

/// How far ahead a message may be set, in seconds: two weeks. What is further is a mistake in typing, or a plan that belongs to an Automation.
pub const MOST_AHEAD: i64 = 14 * DAY;

/// How far ahead a message must be when it is set, in seconds: a moment that is as good as now is the plain send.
pub const LEAST_AHEAD: i64 = 10;

/// How long after the time that an agent gives for the reset of a window the message waits, in seconds: an agent counts to the minute, and the plan has room a moment after.
pub const AFTER_RESET: i64 = 60;

/// How far the reset that an agent tells at the moment may be from the one the message was set for and still be the same reset, in seconds.
pub const RESET_SLACK: i64 = 120;

/// How far ahead a reset may be to be believed: a week's window and a day over, as the limit line holds it. A window of a month has two days over.
const FARTHEST: i64 = 8 * DAY;
const FARTHEST_MONTH: i64 = 32 * DAY;

// ---- what is kept -----------------------------------------------------------------------------------------------------------

/// The window of the plan that a reset is of. A name of this file's own, so that what the file holds does not change with the plan's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Which {
    Five,
    Week,
    Month,
}

impl Which {
    pub fn period(self) -> Period {
        match self {
            Which::Five => Period::Five,
            Which::Week => Period::Week,
            Which::Month => Period::Month,
        }
    }

    pub fn of(period: Period) -> Which {
        match period {
            Period::Five => Which::Five,
            Period::Week => Which::Week,
            Period::Month => Which::Month,
        }
    }
}

/// How the moment was chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Basis {
    /// A date and a time on the clock of a zone (its name, as the computer called it then).
    Clock { zone: String },
    /// The reset of a window of the plan of the account that the Thread ran on, as the agent told it (`at`); the message waits `AFTER_RESET` seconds after it.
    Reset { which: Which, account: String, at: Unix },
}

/// What the Thread could do without asking when the message was set: the mode it was in and how much that lets it do. Both are words of the code, never a secret.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rights {
    pub mode: String,
    pub level: String,
}

impl Rights {
    // An outstanding or failed read is not evidence that access stayed the same, even across two failed reads.
    const UNCONFIRMED: &str = "unconfirmed";

    pub fn unconfirmed() -> Self {
        Self { mode: String::new(), level: Self::UNCONFIRMED.into() }
    }
}

/// Where in the world a changed Thread has moved to: the same six things that `send_policy::Who` tells one Thread from another by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Computer,
    Folder,
    Agent,
    Account,
    Conversation,
}

impl From<Moved> for Place {
    fn from(moved: Moved) -> Place {
        match moved {
            Moved::Computer => Place::Computer,
            Moved::Folder => Place::Folder,
            Moved::Agent => Place::Agent,
            Moved::Account => Place::Account,
            Moved::Conversation => Place::Conversation,
        }
    }
}

/// Why a message is held for the person instead of being said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Held {
    /// The moment passed while nothing looked, or it was found late.
    Overdue,
    /// The Thread is another one than the message was written in.
    Moved { place: Place },
    /// The model is not the one it was written for.
    Model,
    /// The mode, or what it lets the agent do without asking, is not what it was.
    Rights,
    /// A file that went with it is gone or is another one.
    File { path: String, gone: bool },
    /// The plan of the account is full: it has no room before `until` (none where the agent does not say).
    Limit { until: Option<Unix> },
    /// The reset that it was set for is not the one the agent tells now (`now`), or is not told any more.
    Reset { now: Option<Unix> },
    /// The agent is not running.
    NotUp,
    /// A question of the agent's waits for the person.
    Asking,
    /// The spent budget of the Task stops what is said.
    Budget,
    /// The line did not take it, so it never left.
    NotTaken,
    /// The window ended while it was being handed over: it may have been said, and it is not said again by itself.
    Unknown,
}

impl Held {
    /// Whether the words may have been said already: it is warned of, and the person reads it before it is said again.
    pub fn may_have_gone(&self) -> bool {
        matches!(self, Held::Unknown)
    }
}

impl From<&Refusal> for Held {
    fn from(refusal: &Refusal) -> Held {
        match refusal {
            Refusal::Moved(moved) => Held::Moved { place: (*moved).into() },
            Refusal::File(FileProblem::Missing(path)) => Held::File { path: path.clone(), gone: true },
            Refusal::File(FileProblem::Changed(path)) => Held::File { path: path.clone(), gone: false },
            Refusal::Asking => Held::Asking,
            Refusal::Budget => Held::Budget,
            Refusal::NotUp => Held::NotUp,
        }
    }
}

/// Where a message stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum State {
    /// It waits for its moment.
    Waiting,
    /// It was taken at `at` to be handed to the line: nothing else takes it, edits it or cancels it.
    Sending { at: Unix },
    /// It waits for the person, and says why.
    Held { why: Held, at: Unix },
}

/// One message that waits for its moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Later {
    /// The message's name (`send_policy::new_id`): never made of its words.
    pub id: String,
    /// When it is said, in seconds since 1970.
    pub due: Unix,
    pub basis: Basis,
    /// The words as the field held them.
    pub words: String,
    /// Where the chips stood in the words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chips: Vec<SavedChip>,
    /// The files that go with it, as they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<KeptFile>,
    /// The Thread it was written in.
    pub who: Who,
    /// The id of the model it was written for; empty where the agent has none to choose.
    #[serde(default)]
    pub model: String,
    pub rights: Rights,
    /// When it was set.
    pub made: Unix,
    pub state: State,
}

impl Later {
    /// Whether it waits for its moment: it can be edited, cancelled and looked at.
    pub fn is_waiting(&self) -> bool {
        self.state == State::Waiting
    }

    /// Why it is held, where it is.
    pub fn held(&self) -> Option<&Held> {
        match &self.state {
            State::Held { why, .. } => Some(why),
            _ => None,
        }
    }

    /// Whether it is being handed to the line now.
    pub fn is_sending(&self) -> bool {
        matches!(self.state, State::Sending { .. })
    }
}

// ---- choosing the moment ----------------------------------------------------------------------------------------------------

/// What the zone's clock does at the moment that was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// The clock says it twice that night (it goes back): the first is taken, and the second is when it says it again.
    Twice { second: Unix },
    /// The clock never says it (it goes forward): the instant it jumps over it is taken.
    Skipped,
}

/// A moment that was chosen: when, how, and what the clock does there if it is out of the ordinary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub due: Unix,
    pub basis: Basis,
    pub note: Option<Note>,
}

/// Why the words are no moment to set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nothing was said.
    Empty,
    /// The words are no date, time, span or reset that is known.
    Unreadable,
    /// The moment is now or has gone by.
    NotAhead,
    /// The moment is further off than `MOST_AHEAD`.
    TooFar,
    /// A reset was asked for and the agent has not told when a window of this account's plan resets (or it is not one that tells).
    NoReset,
    /// The Thread already has a message that waits.
    AlreadyOne,
}

/// The window of the plan whose reset a message may wait for: the one that stops the agent now (the full one that resets last), else the nearest that is told. None where no window is told.
/// A reset that is not ahead, or is further off than a window can be, is not told (`Limits::live` leaves out what has reset).
pub fn reset_offer(told: &Limits, now: Unix) -> Option<(Which, Unix)> {
    let live = told.live(now)?;
    let reach = |period: Period| if period == Period::Month { FARTHEST_MONTH } else { FARTHEST };
    let told: Vec<(Which, Unix, bool)> = Period::ALL
        .into_iter()
        .filter_map(|period| {
            let window = live.window(period)?;
            (window.resets_at > now && window.resets_at <= now.saturating_add(reach(period))).then_some((Which::of(period), window.resets_at, window.used >= 100.0))
        })
        .collect();
    let stopping = told.iter().filter(|(_, _, full)| *full).max_by_key(|(_, at, _)| *at);
    let nearest = told.iter().min_by_key(|(_, at, _)| *at);
    stopping.or(nearest).map(|(which, at, _)| (*which, *at))
}

/// The units of a span and the seconds each stands for, with the Russian spellings of them: the longer spelling of a unit stands before the shorter one that begins it (`min` before `m`).
const UNITS: [(&str, i64); 11] = [
    ("min", 60),
    ("hr", 3600),
    ("m", 60),
    ("h", 3600),
    ("d", DAY),
    ("\u{43c}\u{438}\u{43d}", 60),
    ("\u{447}\u{430}\u{441}", 3600),
    ("\u{43c}", 60),
    ("\u{447}", 3600),
    ("\u{434}\u{43d}", DAY),
    ("\u{434}", DAY),
];

/// The seconds that a span of words stands for: `30m`, `2h`, `1d`, `1h30m`, with `min` and `hr` as well, or the same in several words (`1h 30m`), and the units in Russian. None where any part is not a
/// number with its unit.
fn span_of(words: &[&str]) -> Option<i64> {
    let mut total = 0_i64;
    let mut parts = 0;
    for word in words {
        let mut rest = word.to_lowercase();
        while !rest.is_empty() {
            let digits = rest.find(|c: char| !c.is_ascii_digit())?;
            if digits == 0 || digits > 6 {
                return None;
            }
            let count: i64 = rest[..digits].parse().ok()?;
            let after = &rest[digits..];
            let (unit, seconds) = UNITS.iter().find(|(unit, _)| after.starts_with(unit))?;
            total = total.checked_add(count.checked_mul(*seconds)?)?;
            parts += 1;
            rest = after[unit.len()..].to_string();
        }
    }
    (parts > 0).then_some(total)
}

/// `18:40`, `9:05`: the hour and the minute of a time of day. The minute has two digits.
fn clock_of(word: &str) -> Option<(i64, i64)> {
    let (hour, minute) = word.split_once(':')?;
    let digits = |part: &str, most: usize| (1..=most).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(hour, 2) || minute.len() != 2 || !digits(minute, 2) {
        return None;
    }
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
}

/// `2026-12-18`: the day, counted from 1970-01-01. The month and the day have one or two digits and the calendar must have the day.
fn date_of(word: &str) -> Option<i64> {
    let parts: Vec<&str> = word.split('-').collect();
    let &[year, month, day] = parts.as_slice() else { return None };
    let digits = |part: &str, most: usize| (1..=most).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
    if year.len() != 4 || !digits(year, 4) || !digits(month, 2) || !digits(day, 2) {
        return None;
    }
    let (year, month, day): (i64, i64, i64) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    if year < 1970 || !(1..=12).contains(&month) || day < 1 || day > crate::zone::days_in_month(year, month) {
        return None;
    }
    Some(crate::zone::days_from_civil(year, month, day))
}

/// The instant of a wall-clock moment in the zone, and what the clock does there.
fn instant_of(zone: &Zone, wall: i64) -> (Unix, Option<Note>) {
    match zone.resolve(wall) {
        Wall::One(at) => (at, None),
        Wall::Twice(first, second) => (first, Some(Note::Twice { second })),
        Wall::Skipped(at) => (at, Some(Note::Skipped)),
    }
}

/// The moment that the words say, as of `now`, on the clock of `zone`. The forms, in any case: `18:40` (the next time the clock says it), `today 18:40`, `tomorrow 09:00`, `2026-12-18 09:00`,
/// `in 30m`, `in 1h 30m` (also `in 2d`), and `reset` or `reset week` (the reset of a window of the plan that `reset_offer` finds in `plan`, which is the reading of the account that the Thread runs on
/// and `account` the name of it). The Russian words for today, tomorrow, in and reset are read as the English ones. A moment must be `LEAST_AHEAD` seconds ahead at least and `MOST_AHEAD` at most.
pub fn choose(words: &str, now: Unix, zone: &Zone, plan: Option<&Limits>, account: &str) -> Result<Chosen, Fault> {
    let lowered = words.trim().to_lowercase();
    let parts: Vec<&str> = lowered.split_whitespace().collect();
    let Some((first, rest)) = parts.split_first() else { return Err(Fault::Empty) };
    let clock = Basis::Clock { zone: zone.name().to_string() };
    let today = zone.local_of(now).div_euclid(DAY);
    let on_day = |day: i64, hour: i64, minute: i64| instant_of(zone, day * DAY + hour * 3600 + minute * 60);
    let (due, note, basis) = match *first {
        "reset" | "\u{441}\u{431}\u{440}\u{43e}\u{441}" => {
            // What is asked is read before the plan is: words that name no window are no moment, whether or not the agent told its limits.
            let asked = match rest {
                [] => None,
                [one] => Some(match *one {
                    "5h" | "five" | "5" => Which::Five,
                    "week" | "weekly" | "7d" => Which::Week,
                    "month" | "30d" => Which::Month,
                    _ => return Err(Fault::Unreadable),
                }),
                _ => return Err(Fault::Unreadable),
            };
            let told = plan.and_then(|told| told.live(now)).ok_or(Fault::NoReset)?;
            let (which, at) = match asked {
                None => reset_offer(&told, now).ok_or(Fault::NoReset)?,
                Some(which) => {
                    let window = told.window(which.period()).filter(|window| window.resets_at > now).ok_or(Fault::NoReset)?;
                    (which, window.resets_at)
                }
            };
            (at.saturating_add(AFTER_RESET), None, Basis::Reset { which, account: account.to_string(), at })
        }
        "in" | "\u{447}\u{435}\u{440}\u{435}\u{437}" => (now.saturating_add(span_of(rest).ok_or(Fault::Unreadable)?), None, clock),
        "today" | "\u{441}\u{435}\u{433}\u{43e}\u{434}\u{43d}\u{44f}" | "tomorrow" | "\u{437}\u{430}\u{432}\u{442}\u{440}\u{430}" => {
            let [time] = rest else { return Err(Fault::Unreadable) };
            let (hour, minute) = clock_of(time).ok_or(Fault::Unreadable)?;
            let ahead = i64::from(matches!(*first, "tomorrow" | "\u{437}\u{430}\u{432}\u{442}\u{440}\u{430}"));
            let (at, note) = on_day(today + ahead, hour, minute);
            (at, note, clock)
        }
        word if date_of(word).is_some() => {
            let [time] = rest else { return Err(Fault::Unreadable) };
            let (hour, minute) = clock_of(time).ok_or(Fault::Unreadable)?;
            let (at, note) = on_day(date_of(word).ok_or(Fault::Unreadable)?, hour, minute);
            (at, note, clock)
        }
        word if clock_of(word).is_some() && rest.is_empty() => {
            let (hour, minute) = clock_of(word).ok_or(Fault::Unreadable)?;
            // The next time the clock says it: today's where that is still ahead, else tomorrow's.
            let (at, note) = on_day(today, hour, minute);
            let (at, note) = if at >= now + LEAST_AHEAD { (at, note) } else { on_day(today + 1, hour, minute) };
            (at, note, clock)
        }
        _ => return Err(Fault::Unreadable),
    };
    if due < now + LEAST_AHEAD {
        return Err(Fault::NotAhead);
    }
    if due > now + MOST_AHEAD {
        return Err(Fault::TooFar);
    }
    Ok(Chosen { due, basis, note })
}

// ---- asking again at the moment ---------------------------------------------------------------------------------------------

/// What the Thread is at a look, as the window reads it.
pub struct Look<'a> {
    pub now: Unix,
    pub who: &'a Who,
    pub model: &'a str,
    pub rights: &'a Rights,
    pub facts: Facts,
    /// The run still names the original account, but another one would take its next turn.
    pub account_moved: bool,
    /// What the agent last told of the plan of the account that the Thread runs on: none where it tells nothing of the plan, or where the Thread is on another account than the one it told of.
    pub plan: Option<&'a Limits>,
}

/// What a look finds of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Its moment has not come.
    Wait,
    /// Say it now.
    Say,
    /// Hold it for the person, and say why.
    Hold(Held),
}

/// Whether a look at `now` finds a message due at `due` on time: the window looked before the moment and has not gone quiet since for longer than `MOST_QUIET`, so what is said is never later
/// than that. The first look of a run (`before` is none) finds nothing on time that is already due: whatever happened before the window opened is not for it to say.
pub fn on_time(due: Unix, now: Unix, before: Option<Unix>) -> bool {
    let Some(before) = before else { return false };
    before < due && now.saturating_sub(before) <= MOST_QUIET
}

/// The room that the plan has now, for a message that was set for a moment of the clock: the time when the agent says the window that is full resets (the latest of them), or none where
/// nothing is full or nothing is told.
fn full_until(plan: Option<&Limits>, now: Unix) -> Option<Unix> {
    let live = plan?.live(now)?;
    Period::ALL.into_iter().filter_map(|period| live.window(period).filter(|window| window.used >= 100.0).map(|window| window.resets_at)).max()
}

/// What stops a message because of the plan. Any window of the plan that is full and has not reset stops it, whatever the message was set for: the words would be answered by the limit. A message that
/// was set for a reset is stopped, and says so, where the window it waited for is still full: for another reset than the one it was set for (`Held::Reset`: the agent moved it), or for the same
/// one (`Held::Limit`: it has not come). It is stopped too where the agent tells nothing of the plan any more, so that the reset it relied on cannot be seen (`Held::Reset { now: None }`): a window
/// that is over is dropped from what the agent tells (`Limits::live`) and is no word against the reset, but a plan that is not told at all is not one to rely on.
pub fn limit_stops(basis: &Basis, plan: Option<&Limits>, now: Unix) -> Option<Held> {
    if let Basis::Reset { which, at, .. } = basis {
        let Some(told) = plan else { return Some(Held::Reset { now: None }) };
        if let Some(window) = told.window(which.period()).filter(|window| window.resets_at > now && window.used >= 100.0) {
            let moved = (window.resets_at - at).abs() > RESET_SLACK;
            return Some(if moved { Held::Reset { now: Some(window.resets_at) } } else { Held::Limit { until: Some(window.resets_at) } });
        }
    }
    full_until(plan, now).map(|until| Held::Limit { until: Some(until) })
}

/// What a look at `now` finds of `later`: its moment has not come; or it is due and nothing has changed, so it is said; or it is held for the person, and why. The first thing asked is whether it
/// is on time (`on_time`), then who the Thread is (`send_policy::may_say_again` asks it, and the words stand, the question, the budget, the agent's being up and the files), then the model and
/// the rights, and last the plan. `before` is when the window looked last (none for the first look of a run).
pub fn verdict(later: &Later, look: &Look<'_>, before: Option<Unix>, stat: impl Fn(&str) -> Option<(u64, u64)>) -> Verdict {
    if !later.is_waiting() || look.now < later.due {
        return Verdict::Wait;
    }
    if !on_time(later.due, look.now, before) {
        return Verdict::Hold(Held::Overdue);
    }
    if let Err(refusal) = send_policy::may_say_again(&later.who, look.who, look.facts, &later.files, stat) {
        return Verdict::Hold(Held::from(&refusal));
    }
    if later.model != look.model {
        return Verdict::Hold(Held::Model);
    }
    if &later.rights != look.rights || look.rights.level == Rights::UNCONFIRMED {
        return Verdict::Hold(Held::Rights);
    }
    match limit_stops(&later.basis, look.plan, look.now) {
        Some(held) => Verdict::Hold(held),
        None if look.account_moved => Verdict::Hold(Held::Moved { place: Place::Account }),
        None => Verdict::Say,
    }
}

// ---- the book ---------------------------------------------------------------------------------------------------------------

/// A Thread's message that waits, if it has one: ONE at a time, so that what is shown over the field, and what Cancel and Edit mean, is never in doubt.
#[derive(Debug, Default)]
pub struct Book {
    item: Option<Later>,
    /// How often the book changed: what the file was last written at is compared with it.
    rev: u64,
    /// When the window looked last (none until it has looked once in this run).
    before: Option<Unix>,
}

impl Book {
    pub fn item(&self) -> Option<&Later> {
        self.item.as_ref()
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Whether the book has anything at all.
    pub fn is_empty(&self) -> bool {
        self.item.is_none()
    }

    /// Sets a message that waits. A Thread has one only: the person edits or cancels it first.
    pub fn set(&mut self, later: Later) -> Result<(), Fault> {
        if self.item.is_some() {
            return Err(Fault::AlreadyOne);
        }
        self.item = Some(later);
        self.before = None;
        self.rev += 1;
        Ok(())
    }

    /// What a file of an earlier run left is taken in, once: a message that was being handed over when the window ended may have been said, so it is held as one that may have gone and is never
    /// said again by itself. One that waited keeps waiting; its moment is looked at as any other (a moment that passed while no window ran is overdue at the first look).
    pub fn adopt(&mut self, found: Vec<Later>) {
        if self.item.is_some() {
            return;
        }
        let Some(mut later) = found.into_iter().min_by_key(|later| later.made) else { return };
        if let State::Sending { at } = later.state {
            later.state = State::Held { why: Held::Unknown, at };
        }
        self.item = Some(later);
        self.rev += 1;
    }

    /// Cancels the message `id`, where it waits or is held. Where it was taken to be handed over it is too late: it goes, and Cancel does not say that it did not.
    pub fn cancel(&mut self, id: &str) -> Result<Later, TooLate> {
        self.take(id)
    }

    /// Takes the message `id` out of the book, to be changed or let go of, where it waits or is held.
    pub fn take(&mut self, id: &str) -> Result<Later, TooLate> {
        match &self.item {
            Some(later) if later.id == id && later.is_sending() => Err(TooLate::Sending),
            Some(later) if later.id == id => {
                self.rev += 1;
                self.item.take().ok_or(TooLate::Gone)
            }
            _ => Err(TooLate::Gone),
        }
    }

    /// A look at `now` that finds nothing to do (the moment has not come): it is only remembered, for the next one to tell whether the window went quiet across the moment.
    pub fn saw(&mut self, now: Unix) {
        self.before = Some(now);
    }

    /// The computer slept, or came back after its link was lost, since the look before this one (`Wakes`): that look does not tell that the window was awake across a moment that comes now, however
    /// short the sleep was, so a message whose moment is first looked at after it is held as late and never said. A sleep that ended before the moment is no matter: the look that follows it is
    /// remembered as any other (`saw`) and the ones after it are on time.
    pub fn woke(&mut self) {
        self.before = None;
    }

    /// A look at `now`: a message whose moment has come is taken to be said (and marked as being said, so that no look after this one and no press after it takes it again), held for the person
    /// where something changed or it is late, or left to wait. What is returned is the message to hand to the line, and the caller writes the file BEFORE it does. Each look is remembered, for the
    /// next one to tell whether the window went quiet across a moment.
    pub fn look(&mut self, look: &Look<'_>, stat: impl Fn(&str) -> Option<(u64, u64)>) -> Option<Later> {
        let before = self.before.replace(look.now);
        let later = self.item.as_ref()?;
        match verdict(later, look, before, stat) {
            Verdict::Wait => None,
            Verdict::Hold(why) => {
                if let Some(later) = self.item.as_mut() {
                    later.state = State::Held { why, at: look.now };
                    self.rev += 1;
                }
                None
            }
            Verdict::Say => {
                let later = self.item.as_mut()?;
                later.state = State::Sending { at: look.now };
                self.rev += 1;
                Some(later.clone())
            }
        }
    }

    /// The message that was held is taken by the person's own press to say it now: `Sending`, and the message to hand over. The caller has asked `send_policy::may_say_again` at the press, which is what
    /// refuses words that would go to a Thread, a file or a state they were not written for; a message that may have gone is taken too, as the card says so before it is pressed.
    pub fn say_now(&mut self, id: &str, now: Unix) -> Option<Later> {
        let later = self.item.as_mut().filter(|later| later.id == id)?;
        match &later.state {
            State::Held { .. } => {
                later.state = State::Sending { at: now };
                self.rev += 1;
                Some(later.clone())
            }
            _ => None,
        }
    }

    /// The message was handed to the line and the line took it: it is the Thread's own message now.
    pub fn said(&mut self, id: &str) -> bool {
        if self.item.as_ref().is_some_and(|later| later.id == id && later.is_sending()) {
            self.item = None;
            self.rev += 1;
            return true;
        }
        false
    }

    /// Another window made the claim of the message first: it was handed to the line there, or is being, and is held here for the person, who finds out which.
    pub fn taken_elsewhere(&mut self, id: &str, now: Unix) {
        if let Some(later) = self.item.as_mut().filter(|later| later.id == id) {
            later.state = State::Held { why: Held::Unknown, at: now };
            self.rev += 1;
        }
    }

    /// The message that waits was cancelled, taken back to be changed or said in another window, which wrote the file: this copy is out of date and goes without a word, as nothing was handed over
    /// from it. Whether there was one.
    pub fn overtaken(&mut self) -> bool {
        if self.item.take().is_none() {
            return false;
        }
        self.rev += 1;
        true
    }

    /// The line did not take the message that was handed to it: it never left, and it is held for the person.
    pub fn refused(&mut self, id: &str, now: Unix) {
        if let Some(later) = self.item.as_mut().filter(|later| later.id == id && later.is_sending()) {
            later.state = State::Held { why: Held::NotTaken, at: now };
            self.rev += 1;
        }
    }
}

/// Why a message cannot be taken out of the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooLate {
    /// It was taken to be handed to the line a moment before: it is going, or has gone.
    Sending,
    /// There is no such message (it went, or was let go of by another press).
    Gone,
}

// ---- the computer that was away ---------------------------------------------------------------------------------------------

/// How far, between two looks, the wall clock may go on beyond the clock that stops in sleep before the computer is taken to have slept: a clock that the network set a little is no sleep.
const SLEPT: Duration = Duration::from_secs(5);

/// What a window knows of its computer being away between two looks: both clocks and the number of the last return (`returns`: a wake that the system told, or a link that came back after it was lost) at
/// the look before. A look that finds a message due cannot tell a window that was held up for a while (busy, or not in front) from one whose computer slept for as long, so the clocks tell it: the wall
/// clock goes on in a sleep and the other does not. It is asked at EVERY look, a due one or not, so that what it says is about the time between two looks and never about the one before.
#[derive(Debug, Default)]
pub struct Wakes {
    last: Option<(SystemTime, Instant, u64)>,
}

impl Wakes {
    /// A look: `wall` is the wall clock, `kept` the clock that stops in sleep, and `returns` the number of the last return that the Thread's own Computer heard (`returns::back_for`). Whether the computer slept, or came back, since the look before:
    /// the wall clock went on by more than `SLEPT` beyond the other, or a return was told in between. The first look has none before it and says no.
    pub fn look(&mut self, wall: SystemTime, kept: Instant, returns: u64) -> bool {
        let Some((was_wall, was_kept, was_returns)) = self.last.replace((wall, kept, returns)) else { return false };
        let went_on = wall.duration_since(was_wall).unwrap_or_default();
        returns != was_returns || went_on.saturating_sub(kept.saturating_duration_since(was_kept)) > SLEPT
    }
}

#[cfg(test)]
#[path = "send_later_tests.rs"]
mod tests;
