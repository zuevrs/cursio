//! The language of a schedule: when an Automation is started by itself.
//!
//! ```text
//! every 30m            every 2h             every 1d          (a time after the last run)
//! daily 09:00          daily 09:00,17:30
//! weekdays 18:30       weekly mon 10:00     weekly mon,thu 10:00
//! */15 9-17 * * mon-fri                                       (a cron line of five fields; @daily and the like)
//! at 2026-11-06 09:00                                         (one moment, by the clock of the schedule's zone; it runs once)
//! on file_changed "src/**/*.rs" debounce 30s                  (files changed, and quiet for 30 seconds)
//! on agent_done "review/builder"                              (the agent in a pane called review/builder is done with its turn)
//! on agent_failed "review/builder"                            (that agent stopped because something went wrong: a rescuer starts, once for each failure)
//! on github pr_opened                                         (a pull request is opened in the project's repository)
//! on github review_requested                                  (a review of a pull request is asked of you)
//! on github checks_failed                                     (the checks of one of your pull requests fail)
//! ```
//!
//! What a spec says is read once into a `Spec`, and `next_after` is the one question asked of it: given the clock, when
//! is it next. Both are plain functions, the clock and the time zone are arguments, so that a table of dates tests them
//! all: the ends of months, the 29th of February, the nights the clocks change.

use crate::gitops::PrEvent;
use crate::zone::{DAY, Unix, Wall, Zone, civil_from_days, days_from_civil, days_in_month, weekday};

/// The days of 400 years of the Gregorian calendar: after them the months, the leap years and the days of the week stand as they stood.
const CYCLE_DAYS: i64 = 146_097;

/// What is wrong with a spec, and where: a character of it, counted from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError {
    pub at: usize,
    pub message: String,
}

impl SpecError {
    /// The spec, and under it a mark where the mistake is.
    pub fn pointed(&self, spec: &str) -> String {
        format!("{spec}\n{}^ {}", " ".repeat(self.at), self.message)
    }
}

impl std::fmt::Display for SpecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "column {}: {}", self.at + 1, self.message)
    }
}

fn fail<T>(at: usize, message: impl Into<String>) -> Result<T, SpecError> {
    Err(SpecError { at, message: message.into() })
}

/// The days and times of day that a calendar schedule runs at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calendar {
    /// Hour and minute, ascending.
    times: Vec<(u8, u8)>,
    /// A bit for each month, 1 to 12.
    months: u16,
    /// A bit for each day of the month, 1 to 31.
    days: u32,
    /// A bit for each day of the week, 0 (Sunday) to 6.
    weekdays: u8,
    /// Whether the field BEGAN with a star: `*`, and `*/2` as well, for cron looks at the first character and not at
    /// what follows it. Cron's way: when either the day of the month or the day of the week did, a day must be in both
    /// fields, and when neither did, a day that is in either one runs.
    any_day: bool,
    any_weekday: bool,
}

impl Calendar {
    fn day_matches(&self, days: i64) -> bool {
        let (_, month, day) = civil_from_days(days);
        if self.months & (1 << month) == 0 {
            return false;
        }
        let of_month = self.days & (1 << day) != 0;
        let of_week = self.weekdays & (1 << weekday(days)) != 0;
        // A plain star names every day, so the other field alone decides; a star with a step names the days of the
        // step, and the day must be one of them as well as one of the other field's.
        if self.any_day || self.any_weekday { of_month && of_week } else { of_month || of_week }
    }

    /// The first time after `after`. The days are looked at as the wall clock of the zone counts them, and each time
    /// of day is where that clock puts it: a time the clock never says (the hour it skips) is the instant it jumps
    /// over it, and one it says twice is the first time. So a night in which the clocks change still has each run
    /// once, and no more.
    fn next_after(&self, after: Unix, zone: &Zone) -> Option<Unix> {
        // A day early: the wall clock may be a day behind the instant.
        let first = zone.local_of(after).div_euclid(crate::zone::DAY) - 1;
        // The calendar comes round to the same days after 400 years (`CYCLE_DAYS`, a whole number of weeks), so a date that comes at all comes within that. Eight years did not reach every date that is
        // named with a day of the week: a 1st of February that is a Friday is eleven years from the one before it, and a 29th of February that is a Sunday twenty-eight (b4607).
        for day in first..first + CYCLE_DAYS + 2 {
            if !self.day_matches(day) {
                continue;
            }
            for &(hour, minute) in &self.times {
                let wall = day * crate::zone::DAY + i64::from(hour) * 3600 + i64::from(minute) * 60;
                let at = match zone.resolve(wall) {
                    Wall::One(at) | Wall::Skipped(at) | Wall::Twice(at, _) => at,
                };
                if at > after {
                    return Some(at);
                }
            }
        }
        None
    }
}

/// What a schedule says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spec {
    /// A time (in seconds) after the last run.
    Every(i64),
    At(Calendar),
    /// One moment, as the wall clock of the schedule's zone counts it (seconds from 1970-01-01 00:00 on that clock, `zone::Zone::resolve`
    /// turns it into an instant): it runs once, and `next_after` has nothing for it when the moment has come. A moment that the clock
    /// never says (the hour that is skipped when it goes forward) is the instant the clock jumps over it, and one that it says twice (when
    /// it goes back) is the first of them.
    Once { wall: i64 },
    /// Files that match a glob change, and nothing changes for `debounce` seconds.
    FileChanged { glob: String, debounce: i64 },
    /// The agent in a pane called `NAME/SEAT`, or in a run of the Automation called `NAME`, is done with its turn: the first field is the
    /// NAME and the second the SEAT.
    AgentDone { rig: String, seat: String },
    /// The agent in a pane called `NAME/SEAT`, or in a run of the Automation called `NAME`, stopped because something went wrong (its state became `Error`): the first field is the NAME and the second the SEAT. What starts is
    /// a rescuer, once for each failure (`scheduler::Engine::follow` holds that, so that a rescuer whose worker fails again is no loop).
    AgentFailed { rig: String, seat: String },
    /// Something happens to the pull requests of the entry's project on GitHub, which is asked through the person's own `gh` about once a minute (`gitops::PrEvent`, `scheduler::github`).
    Github { event: PrEvent },
}

/// A word of a spec, and where it begins.
struct Word {
    at: usize,
    text: String,
}

fn words(spec: &str) -> Result<Vec<Word>, SpecError> {
    let chars: Vec<char> = spec.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let at = i;
        let mut text = String::new();
        if chars[i] == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                text.push(chars[i]);
                i += 1;
            }
            if i >= chars.len() {
                return fail(at, "this quote is never closed");
            }
            i += 1;
        } else {
            while i < chars.len() && !chars[i].is_whitespace() {
                text.push(chars[i]);
                i += 1;
            }
        }
        out.push(Word { at, text });
    }
    Ok(out)
}

/// `30m`, `2h`, `1d`, in seconds. Seconds (`45s`) are for waits and debounces; a schedule that runs by the second is
/// only for tests.
fn duration(word: &Word, seconds: bool) -> Result<i64, SpecError> {
    let text = word.text.to_ascii_lowercase();
    let split = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let (digits, unit) = text.split_at(split);
    let Ok(count) = digits.parse::<i64>() else {
        return fail(word.at, format!("`{}` is not a time: a number and a unit, 30m, 2h or 1d", word.text));
    };
    let each = match unit {
        "s" if seconds => 1,
        "m" | "min" => 60,
        "h" | "hr" => 3600,
        "d" => 86_400,
        "" => return fail(word.at + split, "a unit is missing: m for minutes, h for hours, d for days"),
        _ => return fail(word.at + split, format!("`{unit}` is not a unit: m for minutes, h for hours, d for days")),
    };
    if count < 1 || count > 366 * 86_400 / each {
        return fail(word.at, "that is not between one unit and a year");
    }
    Ok(count * each)
}

/// `09:00`, `9:05`.
fn clock(at: usize, text: &str) -> Result<(u8, u8), SpecError> {
    let Some((hour, minute)) = text.split_once(':') else {
        return fail(at, format!("`{text}` is not a time of day: hours and minutes, 09:00"));
    };
    let Some(hour) = hour.parse::<u8>().ok().filter(|hour| *hour < 24 && hour_ok(text)) else {
        return fail(at, format!("`{}` is not an hour (0 to 23)", &text[..text.len() - minute.len() - 1]));
    };
    let minute_at = at + text.len() - minute.len();
    match minute.parse::<u8>() {
        Ok(minute) if minute < 60 && text.ends_with(&format!("{minute:02}")) => Ok((hour, minute)),
        _ => fail(minute_at, format!("`{minute}` is not a minute (two digits, 00 to 59)")),
    }
}

fn hour_ok(text: &str) -> bool {
    text.split_once(':').is_some_and(|(hour, _)| (1..=2).contains(&hour.len()) && hour.bytes().all(|b| b.is_ascii_digit()))
}

/// Times of day, with commas between: `09:00,17:30`.
fn times(word: &Word) -> Result<Vec<(u8, u8)>, SpecError> {
    let mut out = Vec::new();
    let mut at = word.at;
    for item in word.text.split(',') {
        out.push(clock(at, item)?);
        at += item.chars().count() + 1;
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

const DAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// The name of a month, 1 to 12, with its capital: `February`. Anything else is empty.
pub fn month_name(month: i64) -> String {
    let Some(name) = usize::try_from(month - 1).ok().and_then(|at| MONTHS.get(at)) else {
        return String::new();
    };
    let mut letters = name.chars();
    letters.next().map(|first| first.to_ascii_uppercase().to_string() + letters.as_str()).unwrap_or_default()
}

/// `2026-11-06`: the year in four digits and the month and the day in one or two, as the calendar has them. Its day, counted from 1970-01-01.
/// A date the calendar does not have (the 30th of February) is told at the part that is wrong.
fn date_of(word: &Word) -> Result<i64, SpecError> {
    let not_a_date = || fail(word.at, format!("`{}` is not a date: the year, the month and the day, 2026-11-06", word.text));
    let parts: Vec<&str> = word.text.split('-').collect();
    let &[year_text, month_text, day_text] = parts.as_slice() else {
        return not_a_date();
    };
    let digits = |part: &str, most: usize| (1..=most).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit());
    if year_text.len() != 4 || !digits(year_text, 4) || !digits(month_text, 2) || !digits(day_text, 2) {
        return not_a_date();
    }
    let number = |text: &str| text.parse::<i64>().unwrap_or_default();
    let (year, month, day) = (number(year_text), number(month_text), number(day_text));
    let month_at = word.at + year_text.len() + 1;
    let day_at = month_at + month_text.len() + 1;
    if year < 1970 {
        return fail(word.at, format!("`{year_text}` is not a year: the first is 1970"));
    }
    if !(1..=12).contains(&month) {
        return fail(month_at, format!("`{month_text}` is not a month (1 to 12)"));
    }
    if day < 1 || day > days_in_month(year, month) {
        return fail(day_at, format!("{} {year} has no day {day}", month_name(month)));
    }
    Ok(days_from_civil(year, month, day))
}

/// How far ahead a moment may be: it is the same day and time on the clock, ten years on (the 29th of February of a leap year is the 28th of the
/// year that has none).
fn ten_years_on(wall: i64) -> i64 {
    let (year, month, day) = civil_from_days(wall.div_euclid(DAY));
    let later = days_from_civil(year + 10, month, day.min(days_in_month(year + 10, month)));
    later * DAY + wall.rem_euclid(DAY)
}

/// The number of a name of a day or a month, from its first three letters or all of them.
fn named(text: &str, names: &[&str], first: u32) -> Option<u32> {
    let lower = text.to_ascii_lowercase();
    names.iter().position(|name| lower == *name || (lower.len() == 3 && name.starts_with(&lower))).map(|n| n as u32 + first)
}

/// A number or a name, in its range.
fn value(text: &str, at: usize, low: u32, high: u32, names: &[&str]) -> Result<u32, SpecError> {
    let found = text.parse::<u32>().ok().or_else(|| named(text, names, low));
    match found {
        Some(found) if (low..=high).contains(&found) => Ok(found),
        Some(found) => fail(at, format!("{found} is out of its range ({low} to {high})")),
        None => fail(at, format!("`{text}` is not a number{}", if names.is_empty() { "" } else { " or a name" })),
    }
}

/// One field of a cron line, as a bit for each value it names.
fn field(at: usize, text: &str, low: u32, high: u32, names: &[&str]) -> Result<u64, SpecError> {
    let mut mask = 0u64;
    let mut item_at = at;
    for item in text.split(',') {
        let here = item_at;
        item_at += item.chars().count() + 1;
        if item.is_empty() {
            return fail(here, "a list has nothing in a place");
        }
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => (range, Some((step, here + range.chars().count() + 1))),
            None => (item, None),
        };
        let every = match step {
            None => 1,
            Some((step, step_at)) => match step.parse::<u32>() {
                Ok(step) if step >= 1 => step,
                _ => return fail(step_at, format!("`{step}` is not a step (a number from 1)")),
            },
        };
        let (from, to) = if range == "*" {
            (low, high)
        } else if let Some((a, b)) = range.split_once('-') {
            (value(a, here, low, high, names)?, value(b, here + a.chars().count() + 1, low, high, names)?)
        } else {
            let one = value(range, here, low, high, names)?;
            (one, if step.is_some() { high } else { one })
        };
        if from > to {
            return fail(here, format!("{from} is after {to}"));
        }
        let mut at = from;
        while at <= to {
            mask |= 1 << at;
            // A step of nearly 2^32 is past the last value at once; the sum of it and the value must not be what is checked after it wraps.
            at = at.saturating_add(every);
        }
    }
    Ok(mask)
}

/// A cron line: minute, hour, day of the month, month, day of the week.
fn cron(fields: [(usize, &str); 5]) -> Result<Calendar, SpecError> {
    let minutes = field(fields[0].0, fields[0].1, 0, 59, &[])?;
    let hours = field(fields[1].0, fields[1].1, 0, 23, &[])?;
    let days = field(fields[2].0, fields[2].1, 1, 31, &[])?;
    let months = field(fields[3].0, fields[3].1, 1, 12, &MONTHS)?;
    let mut weekdays = field(fields[4].0, fields[4].1, 0, 7, &DAYS)?;
    // Both 0 and 7 are Sunday.
    if weekdays & (1 << 7) != 0 {
        weekdays |= 1;
    }
    let any_day = fields[2].1.starts_with('*');
    let any_weekday = fields[4].1.starts_with('*');
    // A day of the month that no month has, with no day of the week to run on instead, is never.
    if !any_day && any_weekday {
        let reachable = (1..=12u32).filter(|month| months & (1 << month) != 0).any(|month| {
            (1..=31u32).filter(|day| days & (1 << day) != 0).any(|day| i64::from(day) <= days_in_month(2024, i64::from(month)))
        });
        if !reachable {
            return fail(fields[2].0, "no month in the schedule has such a day, so it would never run");
        }
    }
    let mut times = Vec::new();
    for hour in 0..24u8 {
        for minute in 0..60u8 {
            if hours & (1 << hour) != 0 && minutes & (1 << minute) != 0 {
                times.push((hour, minute));
            }
        }
    }
    Ok(Calendar {
        times,
        months: (months & 0x1ffe) as u16,
        days: (days & 0xffff_fffe) as u32,
        weekdays: (weekdays & 0x7f) as u8,
        any_day,
        any_weekday,
    })
}

/// A calendar that runs at some times on some days of the week, as `daily`, `weekdays` and `weekly` say it.
fn calendar(times: Vec<(u8, u8)>, weekdays: u8, any_weekday: bool) -> Calendar {
    Calendar { times, months: 0x1ffe, days: 0xffff_fffe, weekdays, any_day: true, any_weekday }
}

/// The seat that an event of an agent names (`on agent_done "NAME/SEAT"`, `on agent_failed "NAME/SEAT"`), as its NAME and its SEAT: the third word of the spec.
fn seat_of(words: &[Word], spec: &str) -> Result<(String, String), SpecError> {
    let seat = need(words, 2, spec, "the seat (\"NAME/SEAT\")")?;
    match seat.text.split_once('/') {
        Some((front, name)) if !front.is_empty() && !name.is_empty() && !name.contains('/') => Ok((front.to_string(), name.to_string())),
        _ => fail(seat.at, "a seat is written as NAME/SEAT: a pane called NAME/SEAT, or a run of the Automation NAME"),
    }
}

/// Where the next word must be, and a way to say it is missing.
fn need<'a>(words: &'a [Word], n: usize, spec: &str, what: &str) -> Result<&'a Word, SpecError> {
    words.get(n).ok_or(SpecError { at: spec.chars().count(), message: format!("{what} is missing") })
}

impl Spec {
    pub fn parse(spec: &str) -> Result<Spec, SpecError> {
        let words = words(spec)?;
        let Some(first) = words.first() else {
            return fail(0, "nothing is said: every 30m, daily 09:00, weekly mon 10:00, a cron line, or on file_changed");
        };
        let parsed = match first.text.to_ascii_lowercase().as_str() {
            "every" => {
                let time = need(&words, 1, spec, "how often (30m, 2h, 1d)")?;
                (Spec::Every(duration(time, cfg!(test))?), 2)
            }
            "daily" => {
                let when = need(&words, 1, spec, "the time of day (09:00)")?;
                (Spec::At(calendar(times(when)?, 0x7f, true)), 2)
            }
            "weekdays" => {
                let when = need(&words, 1, spec, "the time of day (18:30)")?;
                (Spec::At(calendar(times(when)?, 0b0011_1110, false)), 2)
            }
            "weekly" => {
                let days = need(&words, 1, spec, "the day of the week (mon)")?;
                let when = need(&words, 2, spec, "the time of day (10:00)")?;
                let mut mask = 0u8;
                let mut at = days.at;
                for item in days.text.split(',') {
                    let day = value(item, at, 0, 6, &DAYS)?;
                    mask |= 1 << day;
                    at += item.chars().count() + 1;
                }
                (Spec::At(calendar(times(when)?, mask, false)), 3)
            }
            "at" => {
                let date = need(&words, 1, spec, "the date (2026-11-06)")?;
                let day = date_of(date)?;
                let time = need(&words, 2, spec, "the time of day (09:00)")?;
                // A moment is told to the minute: a third part is not read and not dropped, it is pointed at.
                if let Some((colon, _)) = time.text.match_indices(':').nth(1) {
                    return fail(time.at + time.text[..colon].chars().count(), "a moment is told in hours and minutes, 09:00, with no seconds");
                }
                let (hour, minute) = clock(time.at, &time.text)?;
                (Spec::Once { wall: day * DAY + i64::from(hour) * 3600 + i64::from(minute) * 60 }, 3)
            }
            "on" => {
                let kind = need(&words, 1, spec, "what happens (file_changed, agent_done, agent_failed, github)")?;
                match kind.text.to_ascii_lowercase().as_str() {
                    "file_changed" => {
                        let glob = need(&words, 2, spec, "the files (a glob, in quotes)")?;
                        if glob.text.is_empty() {
                            return fail(glob.at, "the glob is empty");
                        }
                        match words.get(3) {
                            Some(word) if word.text.eq_ignore_ascii_case("debounce") => {
                                let time = need(&words, 4, spec, "how long it is quiet (30s)")?;
                                (Spec::FileChanged { glob: glob.text.clone(), debounce: duration(time, true)? }, 5)
                            }
                            _ => (Spec::FileChanged { glob: glob.text.clone(), debounce: 30 }, 3),
                        }
                    }
                    "agent_done" => {
                        let (rig, seat) = seat_of(&words, spec)?;
                        (Spec::AgentDone { rig, seat }, 3)
                    }
                    "agent_failed" => {
                        let (rig, seat) = seat_of(&words, spec)?;
                        (Spec::AgentFailed { rig, seat }, 3)
                    }
                    "github" => {
                        let what = need(&words, 2, spec, "what happens on GitHub (pr_opened, review_requested, checks_failed)")?;
                        match PrEvent::from_word(&what.text) {
                            Some(event) => (Spec::Github { event }, 3),
                            None => return fail(what.at, format!("`{}` is not a GitHub event: pr_opened, review_requested or checks_failed", what.text)),
                        }
                    }
                    other => {
                        return fail(kind.at, format!("`{other}` is not an event: file_changed, agent_done, agent_failed or github"));
                    }
                }
            }
            lone if lone.starts_with('@') => {
                let line = match lone {
                    "@hourly" => ["0", "*", "*", "*", "*"],
                    "@daily" | "@midnight" => ["0", "0", "*", "*", "*"],
                    "@weekly" => ["0", "0", "*", "*", "0"],
                    "@monthly" => ["0", "0", "1", "*", "*"],
                    "@yearly" | "@annually" => ["0", "0", "1", "1", "*"],
                    other => return fail(first.at, format!("`{other}` is not one of @hourly, @daily, @weekly, @monthly, @yearly")),
                };
                (Spec::At(cron(line.map(|text| (0, text)))?), 1)
            }
            _ if words.len() == 5 => {
                let at = |n: usize| (words[n].at, words[n].text.as_str());
                (Spec::At(cron([at(0), at(1), at(2), at(3), at(4)])?), 5)
            }
            other => {
                return fail(
                    first.at,
                    format!("`{other}` does not start a schedule: every, daily, weekdays, weekly, at, on, or the five fields of a cron line"),
                );
            }
        };
        if let Some(extra) = words.get(parsed.1) {
            return fail(extra.at, format!("`{}` is more than the schedule says", extra.text));
        }
        Ok(parsed.0)
    }

    /// Whether it is an event, not a time.
    pub fn is_event(&self) -> bool {
        matches!(self, Spec::FileChanged { .. } | Spec::AgentDone { .. } | Spec::AgentFailed { .. } | Spec::Github { .. })
    }

    /// `parse`, and what only the clock knows (the form and `cursio schedule check` ask it): a moment that is behind `now` (a year that has gone
    /// by, or a time that has come) is not one to run at, and one that is more than ten years ahead is a mistake in typing, told here and not
    /// kept. The mistake is pointed at the date. The other kinds of spec are not asked anything of the clock.
    pub fn parse_as_of(spec: &str, now: Unix, zone: &Zone) -> Result<Spec, SpecError> {
        Spec::parse_against(spec, now, zone, true)
    }

    /// The same for the config's reader, which keeps an entry whose moment has come (it ran, or it is made up at the start of the server) and
    /// leaves out one that is more than ten years ahead.
    pub fn parse_kept(spec: &str, now: Unix, zone: &Zone) -> Result<Spec, SpecError> {
        Spec::parse_against(spec, now, zone, false)
    }

    fn parse_against(spec: &str, now: Unix, zone: &Zone, behind_is_wrong: bool) -> Result<Spec, SpecError> {
        let parsed = Spec::parse(spec)?;
        let Spec::Once { wall } = parsed else {
            return Ok(parsed);
        };
        let date_at = words(spec)?.get(1).map_or(0, |word| word.at);
        if behind_is_wrong {
            let (year_now, _, _) = civil_from_days(zone.local_of(now).div_euclid(DAY));
            let (year, _, _) = civil_from_days(wall.div_euclid(DAY));
            if year < year_now {
                return fail(date_at, format!("{year} is a year gone by: it is {year_now}"));
            }
            if instant_of(&parsed, zone).is_some_and(|at| at <= now) {
                return fail(date_at, "that moment has gone by");
            }
        }
        if wall > ten_years_on(zone.local_of(now)) {
            return fail(date_at, "that is more than ten years ahead");
        }
        Ok(parsed)
    }
}

/// The instant of a spec that is one moment, whether it is ahead or behind: the moment on the clock of `zone`, which the clock says once, never, or
/// twice. A moment it never says (the hour it skips) is the instant it jumps over it, and one it says twice is the first.
pub fn instant_of(spec: &Spec, zone: &Zone) -> Option<Unix> {
    let Spec::Once { wall } = spec else {
        return None;
    };
    Some(match zone.resolve(*wall) {
        Wall::One(at) | Wall::Skipped(at) | Wall::Twice(at, _) => at,
    })
}

/// When a spec runs next after `now`, for a clock in `zone`. An `every` runs a time after `now`, which the caller makes
/// the last run; an event is not a time, and has none; a moment (`at`) is ahead once and has none after it.
pub fn next_after(spec: &Spec, now: Unix, zone: &Zone) -> Option<Unix> {
    match spec {
        Spec::Every(seconds) => Some(now + seconds),
        Spec::At(calendar) => calendar.next_after(now, zone),
        Spec::Once { .. } => instant_of(spec, zone).filter(|at| *at > now),
        Spec::FileChanged { .. } | Spec::AgentDone { .. } | Spec::AgentFailed { .. } | Spec::Github { .. } => None,
    }
}

/// The next `count` times.
pub fn upcoming(spec: &Spec, now: Unix, zone: &Zone, count: usize) -> Vec<Unix> {
    let mut out = Vec::new();
    let mut at = now;
    while out.len() < count {
        let Some(next) = next_after(spec, at, zone) else { break };
        out.push(next);
        at = next;
    }
    out
}

// ---- the files that an event is about --------------------------------------------------------

/// Whether a path is one that a glob names: `*` is any run of a name, `?` one character of it, `**` any number of
/// folders. A character is a `char`, whatever its size in bytes (`?` names `é`, and `??` does not; a letter with its accents apart from it is
/// two), and never a `/`. It costs the two lengths multiplied at the most, whatever the glob: a person types it, and the scheduler's thread runs it.
pub fn glob_matches(glob: &str, path: &str) -> bool {
    /// A glob held against a path. A star can be left in many ways, and two of them come to the same place (`*a*a*b` against `aaa` reaches
    /// the second star after the first `a` and after the second), so the pairs of a star and a place in the path that did not name the rest
    /// are kept in `failed`, a row for each star of the glob and a place for each position of the path and its end: each pair is tried once,
    /// and a glob of many stars against a long path costs what the two lengths make it, not a loop inside the loop of the star before.
    struct Held<'a> {
        glob: &'a [u8],
        path: &'a str,
        failed: Vec<bool>,
    }

    impl Held<'_> {
        /// Whether `glob[at..]` names `path[from..]`; `star` is how many stars of the glob come before `at`. A place in the path is a byte
        /// index, and a star goes a byte at a time, so `from` can be in the middle of a character: no letter of the glob and no `?` begins there.
        fn names(&mut self, at: usize, from: usize, star: usize) -> bool {
            let Some(&letter) = self.glob.get(at) else { return from == self.path.len() };
            match letter {
                b'*' => {
                    // `**` takes any letters, slashes too, and `**/` also matches no folder at all; `*` takes the letters of a name.
                    let deep = self.glob.get(at + 1) == Some(&b'*');
                    let rest = if !deep { at + 1 } else if self.glob.get(at + 2) == Some(&b'/') { at + 3 } else { at + 2 };
                    // The star leaves the rest of the glob to name what is after the place it has reached, or takes one letter more. That is a
                    // loop and not a call for each letter, so the depth of the calls stays the glob's, as it was, and a long path does not deepen it.
                    let row = star * (self.path.len() + 1);
                    let mut place = from;
                    let named = loop {
                        if self.failed.get(row + place) == Some(&true) {
                            break false;
                        }
                        if self.names(rest, place, star + 1) {
                            break true;
                        }
                        if place < self.path.len() && (deep || self.path.as_bytes()[place] != b'/') {
                            place += 1;
                        } else {
                            break false;
                        }
                    };
                    if !named {
                        if self.failed.is_empty() {
                            self.failed = vec![false; self.glob.iter().filter(|c| **c == b'*').count() * (self.path.len() + 1)];
                        }
                        // From where the star began to where it stopped, no place has a way to the end of the glob: none is tried again.
                        self.failed[row + from..=row + place].fill(true);
                    }
                    named
                }
                // One whole character of a name, however many bytes it has: where `from` is inside one, `get` has no text to give.
                b'?' => match self.path.get(from..).and_then(|rest| rest.chars().next()) {
                    Some(one) if one != '/' => self.names(at + 1, from + one.len_utf8(), star),
                    _ => false,
                },
                _ => self.path.as_bytes().get(from) == Some(&letter) && self.names(at + 1, from + 1, star),
            }
        }
    }

    Held { glob: glob.as_bytes(), path, failed: Vec::new() }.names(0, 0, 0)
}

/// The folder to look in for the files a glob names: what is before its first wildcard, up to the last slash. On Windows a glob that begins at the
/// root of a drive (`D:/*.csv`) is looked for in the root, `D:/`: `D:` is the folder that a program of that drive is in.
pub fn glob_folder(glob: &str) -> &str {
    let wild = glob.find(['*', '?']).unwrap_or(glob.len());
    match glob[..wild].rfind('/') {
        Some(0) => "/",
        Some(2) if cfg!(windows) && matches!(glob.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic()) => &glob[..3],
        Some(slash) => &glob[..slash],
        None => "",
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod glob_chars_tests;
#[cfg(test)]
mod drive_root_tests;
#[cfg(test)]
mod step_tests;
#[cfg(test)]
mod once_tests;
#[cfg(test)]
mod cron_day_tests;
#[cfg(test)]
mod github_tests;
#[cfg(test)]
mod agent_failed_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::{DAY, days_from_civil};

    /// An instant from what a clock at `offset` hours east of UTC says.
    fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
        days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 - offset * 3600
    }

    fn zone(name: &str) -> Zone {
        Zone::named(name).unwrap()
    }

    fn next(spec: &str, after: Unix, zone: &Zone) -> Option<Unix> {
        next_after(&Spec::parse(spec).unwrap_or_else(|error| panic!("{spec}: {error}")), after, zone)
    }

    #[test]
    fn the_forms_are_read() {
        assert_eq!(Spec::parse("every 30m").unwrap(), Spec::Every(1800));
        assert_eq!(Spec::parse("Every 2H").unwrap(), Spec::Every(7200));
        assert_eq!(Spec::parse("every 1d").unwrap(), Spec::Every(86_400));
        assert_eq!(Spec::parse("  every   45s ").unwrap(), Spec::Every(45), "seconds are for tests");
        let daily = Spec::parse("daily 09:00,17:30").unwrap();
        let Spec::At(calendar) = &daily else { panic!("{daily:?}") };
        assert_eq!(calendar.times, [(9, 0), (17, 30)]);
        assert_eq!(Spec::parse("weekdays 18:30").unwrap(), Spec::parse("30 18 * * 1-5").unwrap());
        assert_eq!(Spec::parse("weekly mon 10:00").unwrap(), Spec::parse("0 10 * * mon").unwrap());
        assert_eq!(Spec::parse("weekly Monday,thu 10:00").unwrap(), Spec::parse("0 10 * * 1,4").unwrap());
        assert_eq!(Spec::parse("@daily").unwrap(), Spec::parse("0 0 * * *").unwrap());
        assert_eq!(Spec::parse("0 9 * * 7").unwrap(), Spec::parse("0 9 * * 0").unwrap(), "both are Sunday");
        assert_eq!(
            Spec::parse(r#"on file_changed "src/**/*.rs" debounce 30s"#).unwrap(),
            Spec::FileChanged { glob: "src/**/*.rs".into(), debounce: 30 }
        );
        assert_eq!(
            Spec::parse(r#"on file_changed "a b/*.md""#).unwrap(),
            Spec::FileChanged { glob: "a b/*.md".into(), debounce: 30 }
        );
        assert_eq!(
            Spec::parse(r#"on agent_done "review/builder""#).unwrap(),
            Spec::AgentDone { rig: "review".into(), seat: "builder".into() }
        );
        assert!(Spec::parse("on agent_done review/builder").unwrap().is_event());
        assert!(!Spec::parse("every 1h").unwrap().is_event());
    }

    #[test]
    fn a_mistake_says_where_it_is_and_nothing_panics() {
        let table = [
            ("", 0, "nothing is said"),
            ("every", 5, "how often"),
            ("every 30", 8, "unit is missing"),
            ("every 30x", 8, "not a unit"),
            ("every abc", 6, "not a time"),
            ("every 0m", 6, "between"),
            ("every 30m now", 10, "more than"),
            ("daily 25:00", 6, "not an hour"),
            ("daily 09:60", 9, "not a minute"),
            ("daily 9", 6, "not a time of day"),
            ("daily 09:00,", 12, "not a time of day"),
            ("daily 09:5", 9, "not a minute"),
            ("weekly funday 10:00", 7, "not a number or a name"),
            ("weekly mon", 10, "the time of day"),
            ("weekdays", 8, "the time of day"),
            ("*/0 * * * *", 2, "not a step"),
            ("61 * * * *", 0, "out of its range"),
            ("* * * 13 *", 6, "out of its range"),
            ("* * 0 * *", 4, "out of its range"),
            ("5-1 * * * *", 0, "after"),
            ("1,,2 * * * *", 2, "nothing in a place"),
            ("0 0 30 2 *", 4, "never run"),
            ("0 0 31 4,6,9,11 *", 4, "never run"),
            ("* * * *", 0, "does not start a schedule"),
            ("sometimes", 0, "does not start a schedule"),
            ("@never", 0, "is not one of"),
            ("on", 2, "what happens"),
            ("on weekdays", 3, "not an event"),
            (r#"on file_changed "oops"#, 16, "never closed"),
            (r#"on file_changed """#, 16, "empty"),
            (r#"on file_changed "a" debounce"#, 28, "how long"),
            // b179: the seat is told as NAME/SEAT, with what it names (a pane called so, or a run of the Automation called NAME). These
            // rows pinned the old first half of the words, a name of a thing that is gone; they are mended to the new words of the error.
            ("on agent_done", 13, r#"the seat ("NAME/SEAT") is missing"#),
            (r#"on agent_done "builder""#, 14, "a seat is written as NAME/SEAT: a pane called NAME/SEAT, or a run of the Automation NAME"),
            (r#"on agent_done "a/""#, 14, "a seat is written as NAME/SEAT: a pane called NAME/SEAT, or a run of the Automation NAME"),
        ];
        for (spec, at, says) in table {
            let error = Spec::parse(spec).expect_err(spec);
            assert!(error.message.contains(says), "{spec:?}: {error}");
            assert_eq!(error.at, at, "{spec:?}: {error}");
            assert!(error.pointed(spec).contains('^'));
        }
        // What the user might type, in any form, is an error or a spec: never a panic.
        for spec in ["\u{0}", "é é é é é", "* * * * * *", "every 99999999999999999999d", "daily :", "0 0 1-2-3 * *", "/", "***"] {
            let _ = Spec::parse(spec);
        }
    }

    #[test]
    fn an_every_runs_a_time_after_the_one_it_is_asked_from_across_midnight() {
        let utc = Zone::utc();
        let late = at(0, 2026, 10, 13, 22, 0);
        assert_eq!(next("every 7h", late, &utc), Some(at(0, 2026, 10, 14, 5, 0)));
        assert_eq!(next("every 1d", late, &utc), Some(at(0, 2026, 10, 14, 22, 0)));
        assert_eq!(upcoming(&Spec::parse("every 90m").unwrap(), late, &utc, 3).len(), 3);
        // It is a duration, whatever the clocks do: across the night they change it is still the same time.
        let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        let before = at(-5, 2026, 3, 7, 23, 0);
        assert_eq!(next("every 6h", before, &new_york), Some(before + 6 * 3600));
        // An event is not a time.
        assert_eq!(next(r#"on agent_done "a/b""#, late, &utc), None);
    }

    #[test]
    fn a_day_and_a_time_are_the_next_one_in_the_zone_asked() {
        let moscow = zone("+03:00");
        let local = |day, hour, minute| at(3, 2026, 10, day, hour, minute);
        // 2026-10-13 is a Tuesday.
        assert_eq!(next("daily 09:00", local(13, 8, 59), &moscow), Some(local(13, 9, 0)));
        assert_eq!(next("daily 09:00", local(13, 9, 0), &moscow), Some(local(14, 9, 0)), "strictly after");
        assert_eq!(next("daily 09:00,17:30", local(13, 10, 0), &moscow), Some(local(13, 17, 30)));
        assert_eq!(next("daily 09:00", local(13, 8, 59), &Zone::utc()), Some(at(0, 2026, 10, 13, 9, 0)), "UTC is not Moscow");
        assert_eq!(next("weekly mon 10:00", local(13, 12, 0), &moscow), Some(local(19, 10, 0)));
        assert_eq!(next("weekly mon,thu 10:00", local(13, 12, 0), &moscow), Some(local(15, 10, 0)));
        // Friday evening to Monday.
        assert_eq!(next("weekdays 18:30", local(16, 19, 0), &moscow), Some(local(19, 18, 30)));
        assert_eq!(next("weekdays 18:30", local(13, 19, 0), &moscow), Some(local(14, 18, 30)));
        assert_eq!(next("*/15 9-17 * * mon-fri", local(13, 17, 50), &moscow), Some(local(14, 9, 0)));
        assert_eq!(next("*/15 9-17 * * mon-fri", local(13, 9, 14), &moscow), Some(local(13, 9, 15)));
        assert_eq!(next("0 0 * * *", local(13, 0, 0), &moscow), Some(local(14, 0, 0)));
        assert_eq!(next("0 * * * *", local(13, 23, 30), &moscow), Some(local(14, 0, 0)));
    }

    #[test]
    fn the_ends_of_months_and_the_leap_day_are_found() {
        let utc = Zone::utc();
        // A day that some months do not have: April and June are skipped.
        assert_eq!(next("0 12 31 * *", at(0, 2026, 4, 15, 0, 0), &utc), Some(at(0, 2026, 5, 31, 12, 0)));
        assert_eq!(next("0 12 31 * *", at(0, 2026, 5, 31, 12, 0), &utc), Some(at(0, 2026, 7, 31, 12, 0)));
        assert_eq!(next("0 12 30 * *", at(0, 2026, 1, 31, 0, 0), &utc), Some(at(0, 2026, 3, 30, 12, 0)), "no 30th of February");
        // The end of a month, a year and a leap year.
        assert_eq!(next("daily 00:30", at(0, 2026, 1, 31, 23, 0), &utc), Some(at(0, 2026, 2, 1, 0, 30)));
        assert_eq!(next("daily 23:59", at(0, 2026, 12, 31, 23, 59), &utc), Some(at(0, 2027, 1, 1, 23, 59)));
        assert_eq!(next("daily 12:00", at(0, 2028, 2, 28, 12, 0), &utc), Some(at(0, 2028, 2, 29, 12, 0)));
        assert_eq!(next("daily 12:00", at(0, 2027, 2, 28, 12, 0), &utc), Some(at(0, 2027, 3, 1, 12, 0)));
        // The 29th of February comes every fourth year, and not in 2100.
        assert_eq!(next("0 0 29 2 *", at(0, 2026, 1, 1, 0, 0), &utc), Some(at(0, 2028, 2, 29, 0, 0)));
        assert_eq!(next("0 0 29 2 *", at(0, 2096, 3, 1, 0, 0), &utc), Some(at(0, 2104, 2, 29, 0, 0)));
        assert_eq!(next("@yearly", at(0, 2026, 10, 13, 0, 0), &utc), Some(at(0, 2027, 1, 1, 0, 0)));
        assert_eq!(next("@monthly", at(0, 2026, 12, 1, 0, 0), &utc), Some(at(0, 2027, 1, 1, 0, 0)));
        assert_eq!(next("@weekly", at(0, 2026, 10, 13, 0, 0), &utc), Some(at(0, 2026, 10, 18, 0, 0)), "Sunday");
        // A month by its name.
        assert_eq!(next("0 9 1 jan,jul *", at(0, 2026, 2, 1, 0, 0), &utc), Some(at(0, 2026, 7, 1, 9, 0)));
    }

    #[test]
    fn a_day_of_the_week_and_a_day_of_the_month_together_are_either_as_cron_has_it() {
        let utc = Zone::utc();
        // 2026-10-13 is a Tuesday, the 13th; the next Friday is the 16th.
        let either = "0 9 13 * fri";
        assert_eq!(next(either, at(0, 2026, 10, 13, 8, 0), &utc), Some(at(0, 2026, 10, 13, 9, 0)));
        assert_eq!(next(either, at(0, 2026, 10, 13, 9, 0), &utc), Some(at(0, 2026, 10, 16, 9, 0)));
        // The 13th of November is a Friday too; the Friday before it is the 6th.
        assert_eq!(next(either, at(0, 2026, 10, 31, 0, 0), &utc), Some(at(0, 2026, 11, 6, 9, 0)));
        // With a plain star for one of them, only the other counts.
        assert_eq!(next("0 9 * * fri", at(0, 2026, 10, 13, 8, 0), &utc), Some(at(0, 2026, 10, 16, 9, 0)));
        assert_eq!(next("0 9 13 * *", at(0, 2026, 10, 13, 9, 0), &utc), Some(at(0, 2026, 11, 13, 9, 0)));
        // A field that begins with a star, a step or not, makes a day have to be in both: the Fridays that are odd days of the month, so not
        // the 16th, which is a Friday and an even day, but the 23rd. `cron_day_tests` has the rest.
        assert_eq!(next("0 9 */2 * fri", at(0, 2026, 10, 13, 9, 0), &utc), Some(at(0, 2026, 10, 23, 9, 0)));
    }

    #[test]
    fn a_time_the_clock_skips_runs_once_as_it_jumps_and_one_it_repeats_runs_the_first_time() {
        let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        let est = |month, day, hour, minute| at(-5, 2026, month, day, hour, minute);
        let edt = |month, day, hour, minute| at(-4, 2026, month, day, hour, minute);
        // 2026-03-08, the clock goes from 02:00 to 03:00: "02:30" is not on it, and runs as it comes out of the gap.
        assert_eq!(next("daily 02:30", est(3, 7, 3, 0), &new_york), Some(edt(3, 8, 3, 0)), "03:00 EDT, the instant of 02:00 EST");
        assert_eq!(next("daily 02:30", edt(3, 8, 3, 0) - 1, &new_york), Some(edt(3, 8, 3, 0)));
        assert_eq!(next("daily 02:30", edt(3, 8, 3, 0), &new_york), Some(edt(3, 9, 2, 30)), "once, not twice");
        assert_eq!(next("daily 03:00", est(3, 7, 4, 0), &new_york), Some(edt(3, 8, 3, 0)));
        // 2026-11-01, the clock goes back from 02:00 to 01:00: "01:30" is on it twice, and runs the first time only.
        assert_eq!(next("daily 01:30", edt(10, 31, 2, 0), &new_york), Some(edt(11, 1, 1, 30)));
        assert_eq!(next("daily 01:30", edt(11, 1, 1, 30), &new_york), Some(est(11, 2, 1, 30)), "not at 01:30 EST that night");
        // From inside the second hour, the same: the first has gone by.
        assert_eq!(next("daily 01:30", est(11, 1, 1, 10), &new_york), Some(est(11, 2, 1, 30)));
        // An hourly job goes on through both nights, and the hour it repeats counts once.
        assert_eq!(next("0 * * * *", est(3, 8, 1, 0), &new_york), Some(edt(3, 8, 3, 0)), "02:00 is the same instant as 03:00");
        assert_eq!(next("0 * * * *", edt(11, 1, 0, 30), &new_york), Some(edt(11, 1, 1, 0)));
        assert_eq!(next("0 * * * *", edt(11, 1, 1, 0), &new_york), Some(est(11, 1, 2, 0)));
        // A job every half hour has one run for the whole skipped hour.
        assert_eq!(next("*/30 * * * *", est(3, 8, 1, 30), &new_york), Some(edt(3, 8, 3, 0)));
        assert_eq!(next("*/30 * * * *", edt(3, 8, 3, 0), &new_york), Some(edt(3, 8, 3, 30)));
        // The south has its changes the other way round, and half an hour is a change too.
        let sydney = Zone::posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(next("daily 02:30", at(10, 2026, 10, 3, 3, 0), &sydney), Some(at(11, 2026, 10, 4, 3, 0)));
        assert_eq!(next("daily 02:30", at(11, 2026, 10, 4, 3, 0), &sydney), Some(at(11, 2026, 10, 5, 2, 30)));
        // Lord Howe's clock jumps from 02:00 to 02:30 on the first Sunday of October: the run of 02:15 is at 02:30.
        let howe = Zone::posix("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").unwrap();
        assert_eq!(next("daily 02:15", at(10, 2026, 10, 3, 12, 0), &howe), Some(at(0, 2026, 10, 3, 15, 30)));
    }

    #[test]
    fn a_daily_job_runs_once_a_day_for_a_year_in_any_hour_of_the_night_the_clocks_change() {
        for rule in ["EST5EDT,M3.2.0,M11.1.0", "CET-1CEST,M3.5.0,M10.5.0/3", "AEST-10AEDT,M10.1.0,M4.1.0/3", "<+1030>-10:30<+11>-11,M10.1.0,M4.1.0"] {
            let zone = Zone::posix(rule).unwrap();
            for hour in 0..24 {
                for minute in [0, 30] {
                    let spec = Spec::parse(&format!("daily {hour:02}:{minute:02}")).unwrap();
                    let mut now = at(0, 2025, 12, 31, 12, 0);
                    let mut days = std::collections::HashSet::new();
                    let mut runs = 0;
                    while let Some(run) = next_after(&spec, now, &zone) {
                        if run >= at(0, 2027, 1, 1, 12, 0) {
                            break;
                        }
                        assert!(run > now, "{rule} {hour}:{minute}: the runs go forward");
                        // The day of its wall clock: one run for each of them.
                        let civil = zone.civil(run);
                        assert!(days.insert((civil.year, civil.month, civil.day)), "{rule} {hour}:{minute}: twice on {civil:?}");
                        runs += 1;
                        now = run;
                    }
                    // 2026 has 365 days; the run of 2025-12-31 and of 2027-01-01 are in the window too, or not.
                    assert!((365..=367).contains(&runs), "{rule} {hour}:{minute}: {runs} runs");
                }
            }
        }
    }

    #[test]
    fn a_glob_names_files_by_stars_and_double_stars() {
        assert!(glob_matches("src/**/*.rs", "src/main.rs"));
        assert!(glob_matches("src/**/*.rs", "src/a/b/c.rs"));
        assert!(!glob_matches("src/*.rs", "src/a/b.rs"));
        assert!(glob_matches("src/*.rs", "src/b.rs"));
        assert!(!glob_matches("src/*.rs", "src/b.rs.bak"));
        assert!(glob_matches("**/*.md", "README.md"));
        assert!(glob_matches("**/*.md", "docs/a/README.md"));
        assert!(glob_matches("a?c", "abc") && !glob_matches("a?c", "a/c"));
        assert!(glob_matches("/abs/dir/**", "/abs/dir/x/y"));
        assert!(!glob_matches("/abs/dir/*", "/abs/other/x"));
        assert_eq!(glob_folder("/abs/dir/**/*.rs"), "/abs/dir");
        assert_eq!(glob_folder("src/*.rs"), "src");
        assert_eq!(glob_folder("*.md"), "");
        assert_eq!(glob_folder("/*.md"), "/");
        assert_eq!(glob_folder("/a/b/c.txt"), "/a/b");
    }
}
