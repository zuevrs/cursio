//! Claude words the end of some limits as a clock and the zone it is read in, and not as a span or a time stamp: `resets 6:20pm
//! (Asia/Calcutta)`, `resets tomorrow 9am (Europe/Moscow)`, `resets Nov 14, 5am (Asia/Calcutta)`. `clock_reset` reads such words as the
//! instant they mean, for `parse_reset_at` and for the wait of the window (`workspace/limit_resume.rs`), which reads this one reader and keeps
//! to itself how far off a reset may be believed (this reader has no bound, and a build with no window needs none).
//!
//! Nothing is guessed. A clock alone says no place, so with no zone, a zone that this computer has not got, no am or pm (a 24-hour clock is
//! not told from a number of something else), or a clock or a date that is not one, the words say nothing and the profile that said them
//! is kept out of the rotation only as long as the ceiling for words with no time says (`EXHAUSTED_CEILING`).

use crate::zone::{self, Wall, Zone};
use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    /// The zones that the words of limits named, so that a caller that asks again and again (the card of a failed turn is drawn at every frame)
    /// does not read a time zone file each time. A name that is no zone is kept too, or a line with a made-up name would be looked for on the
    /// disk at every frame. A thread of a window is one thread, so there is one list for each.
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
/// (Europe/Moscow)`, `resets Nov 14, 5am (Asia/Calcutta)`, with or without an `at`. A clock alone says no place and no day, so with no zone,
/// a zone that this computer has not got, no am or pm, or a clock or a date that is not one, it says nothing (`None`). `lower` is `words` in
/// lower case; the name of the zone is read from `words`, as the zone files tell `Asia/Calcutta` from `asia/calcutta` on a computer whose
/// disk does.
pub(crate) fn clock_reset(words: &str, lower: &str, now: i64) -> Option<i64> {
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

#[cfg(test)]
mod reader_tests;
