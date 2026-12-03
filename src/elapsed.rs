//! How long, in the one way the window writes it. Three things are said and each has one function: a SPAN is a length (`running 20s`,
//! `waiting for 4m`), AGO is how long since (`just now`, `5m ago`, `yesterday`) and TOOK is how long something ran (`<1s`, `2.3s`,
//! `1m 15s`); a row of the Sessions list says its time SHORT (`3h`, no `ago`: `short`, Cursor's own ladder). All of them read the same ladder of units, `s m h d w mo y`: a number and a letter or two, no space between them, never `min`
//! and never `2 h`, so that the same moment reads the same in the search, the Sessions panel, the Board, the Automations page and the
//! limits. A caller that has two instants takes `ago_at`; a caller that has a count of seconds hands that over, of any whole type (a count
//! below zero is none: a time ahead of this clock is `just now`, a plan that is past is `0s`). A picture to keep hands over zero
//! (`widgets::deterministic_clock`), so that two renders of one scene agree whatever the clock did between them.
//!
//! `span_fine` is the ladder with a second unit (`2h 5m`, `3d 4h`) for a plan, a countdown or a limit: it never says seconds after the first
//! minute, since a plan that is told to the second is wrong by the time it is read. `took` keeps the seconds for what ran, to ten minutes.

use std::fmt::Display;
use std::time::{Duration, SystemTime};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;
const TWO_DAYS: u64 = 2 * DAY;
const TWO_WEEKS: u64 = 2 * WEEK;
const TWO_MONTHS: u64 = 2 * MONTH;

/// The seconds of a whole count of any type; below zero it is none.
fn whole(secs: impl Into<i128>) -> u64 {
    secs.into().clamp(0, i128::from(u64::MAX)) as u64
}

/// The units of the ladder. Each is a row of the table (`{n}s`, `{n}m` ...), so that a language writes its own letters: Russian says
/// `с мин ч д нед мес г`, and still with no space after the number.
#[derive(Clone, Copy)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// A number and its unit, with no space between them.
fn put(number: impl Display, unit: Unit) -> String {
    match unit {
        Unit::Second => tr_f!("{n}s", n = number),
        Unit::Minute => tr_f!("{n}m", n = number),
        Unit::Hour => tr_f!("{n}h", n = number),
        Unit::Day => tr_f!("{n}d", n = number),
        Unit::Week => tr_f!("{n}w", n = number),
        Unit::Month => tr_f!("{n}mo", n = number),
        Unit::Year => tr_f!("{n}y", n = number),
    }
}

/// The number and the unit that say `secs`: seconds under a minute, then minutes, hours, days up to two weeks, weeks up to two months,
/// months up to a year, and years.
fn ladder(secs: u64) -> (u64, Unit) {
    match secs {
        0..MINUTE => (secs, Unit::Second),
        MINUTE..HOUR => (secs / MINUTE, Unit::Minute),
        HOUR..DAY => (secs / HOUR, Unit::Hour),
        DAY..TWO_WEEKS => (secs / DAY, Unit::Day),
        TWO_WEEKS..TWO_MONTHS => (secs / WEEK, Unit::Week),
        TWO_MONTHS..YEAR => (secs / MONTH, Unit::Month),
        _ => (secs / YEAR, Unit::Year),
    }
}

/// A length of time: `42s`, `5m`, `2h`, `3d`, `3w`, `4mo`, `1y`.
pub fn span(secs: impl Into<i128>) -> String {
    let (number, unit) = ladder(whole(secs));
    put(number, unit)
}

/// A length of time to its second unit where it has one: `42s`, `5m`, `2h 5m`, `3d 4h`; an even hour or day has none (`2h`, `3d`). Seconds
/// are said under a minute only. Days are the biggest unit, so a plan a month away is `31d 2h`.
pub fn span_fine(secs: impl Into<i128>) -> String {
    let secs = whole(secs);
    let (days, hours, minutes) = (secs / DAY, secs % DAY / HOUR, secs % HOUR / MINUTE);
    match (days, hours, minutes) {
        (0, 0, 0) => put(secs, Unit::Second),
        (0, 0, minutes) => put(minutes, Unit::Minute),
        (0, hours, 0) => put(hours, Unit::Hour),
        (0, hours, minutes) => format!("{} {}", put(hours, Unit::Hour), put(minutes, Unit::Minute)),
        (days, 0, _) => put(days, Unit::Day),
        (days, hours, _) => format!("{} {}", put(days, Unit::Day), put(hours, Unit::Hour)),
    }
}

/// How long something ran: `<1s` under a second, tenths of a second up to ten when it has them (`2.3s`, and a whole `5s` has none to say),
/// seconds up to a minute (`42s`), minutes and seconds up to ten minutes (`2m 14s`, `9m 59s`), then `span_fine` (`10m`, `1h 5m`). A command,
/// a tool, a turn and the run of an automation all say it this way. Tenths are cut, not rounded, so that `9.96s` never reads `10.0s`.
pub fn took(took: Duration) -> String {
    let secs = took.as_secs();
    match secs {
        0 => tr!("<1s").to_string(),
        1..=9 => match took.as_millis() / 100 {
            tenths if tenths % 10 == 0 => put(tenths / 10, Unit::Second),
            // The tenth is a row of its own: Russian writes the decimal point as a comma.
            tenths => tr_f!("{whole}.{tenth}s", whole = tenths / 10, tenth = tenths % 10),
        },
        10..MINUTE => put(secs, Unit::Second),
        MINUTE..=599 if !secs.is_multiple_of(MINUTE) => format!("{} {}", put(secs / MINUTE, Unit::Minute), put(secs % MINUTE, Unit::Second)),
        _ => span_fine(secs),
    }
}

/// `took` of a count of whole seconds, which is what a turn, a run and a timer have.
pub fn took_secs(secs: impl Into<i128>) -> String {
    took(Duration::from_secs(whole(secs)))
}

/// A count of milliseconds in its one unit, on the same ladder (no space): `530ms`, `1050ms`. It is for a setting that is kept in them
/// (`cursor_blink_interval`): the number a person presses toward must read as the file says it, so it is never turned into tenths of a second
/// (`took` cuts tenths, and says `<1s` for all that is under a second).
pub fn millis(ms: impl Into<i128>) -> String {
    tr_f!("{n}ms", n = whole(ms))
}

/// How long since: `just now` for less than a minute, `5m ago`, `2h ago`, `yesterday` for the day after the first, then `3d ago`, `3w ago`,
/// `4mo ago` and `1y ago`. It is a whole phrase: a line says `finished {}` and not `finished {} ago`.
pub fn ago(secs: impl Into<i128>) -> String {
    let secs = whole(secs);
    match secs {
        0..MINUTE => tr!("just now").to_string(),
        DAY..TWO_DAYS => tr!("yesterday").to_string(),
        _ => tr_f!("{span} ago", span = span(secs)),
    }
}

/// `ago` of the whole seconds from `then` to `now`; a time that is ahead of this clock (two clocks that differ) is just now.
pub fn ago_at(now: SystemTime, then: SystemTime) -> String {
    ago(now.duration_since(then).map_or(0, |gone| gone.as_secs()))
}

/// A span of the ladder of `span` (`5m`, `2h`, `3d`, `3w`, `4mo`, `1y`, the number of an `ago`) in the language of the window: each unit is a text of its own, written short, for the end of a row
/// has little room and a short word has no plural to get wrong. English says it as it came. A span that is none of these is given back as it came.
pub fn span_words(span: &str) -> String {
    let unit_at = span.find(|ch: char| !ch.is_ascii_digit()).unwrap_or(span.len());
    let (number, unit) = span.split_at(unit_at);
    let Ok(n) = number.parse::<u64>() else {
        return span.to_string();
    };
    match unit {
        "m" => tr_f!("{n}m", n = n),
        "h" => tr_f!("{n}h", n = n),
        "d" => tr_f!("{n}d", n = n),
        "w" => tr_f!("{n}w", n = n),
        "mo" => tr_f!("{n}mo", n = n),
        "y" => tr_f!("{n}y", n = n),
        _ => span.to_string(),
    }
}

/// How long since, as the end of a row of Cursor's list says it (b3721; the ladder was read in its bundle and not copied): a number and a unit and no word after it, minutes
/// under an hour (a minute that has not passed is `1m` too, there is no `just now`), then hours under a day, days under a month of thirty, months (`30d` is `1mo`) under a year
/// of 365 days, and years. Weeks and seconds are not on this ladder: a short row has no room for a second word. Only the row of the Sessions list says it so; every other
/// place says `ago`.
pub fn short(secs: impl Into<i128>) -> String {
    let secs = whole(secs);
    match secs {
        0..HOUR => put((secs / MINUTE).max(1), Unit::Minute),
        HOUR..DAY => put(secs / HOUR, Unit::Hour),
        _ => match secs / DAY {
            days @ 0..30 => put(days, Unit::Day),
            days @ 30..365 => put(days / 30, Unit::Month),
            days => put(days / 365, Unit::Year),
        },
    }
}

/// `short` of the whole seconds from `then` to `now`; a time that is ahead of this clock is `1m`, as every time under a minute is.
pub fn short_at(now: SystemTime, then: SystemTime) -> String {
    short(now.duration_since(then).map_or(0, |gone| gone.as_secs()))
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod millis_tests;
#[cfg(test)]
mod ru_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// The inputs that the old helpers wrote in six ways (`59 s`, `2 min`, `2 h`, `2h`, `yesterday`) and the very old.
    const TABLE: &[(u64, &str, &str)] = &[
        // (seconds, span, ago)
        (0, "0s", "just now"),
        (1, "1s", "just now"),
        (59, "59s", "just now"),
        (60, "1m", "1m ago"),
        (119, "1m", "1m ago"),
        (120, "2m", "2m ago"),
        (3_599, "59m", "59m ago"),
        (3_600, "1h", "1h ago"),
        (2 * HOUR + 1_800, "2h", "2h ago"),
        (86_399, "23h", "23h ago"),
        (86_400, "1d", "yesterday"),
        (129_600, "1d", "yesterday"),
        (172_799, "1d", "yesterday"),
        (172_800, "2d", "2d ago"),
        (13 * DAY, "13d", "13d ago"),
        (14 * DAY, "2w", "2w ago"),
        (59 * DAY, "8w", "8w ago"),
        (60 * DAY, "2mo", "2mo ago"),
        (364 * DAY, "12mo", "12mo ago"),
        (365 * DAY, "1y", "1y ago"),
        (800 * DAY, "2y", "2y ago"),
        (u64::MAX, "584942417355y", "584942417355y ago"),
    ];

    #[test]
    fn a_length_and_a_time_ago_are_said_on_one_ladder_of_units() {
        for (secs, span_said, ago_said) in TABLE {
            assert_eq!(span(*secs), *span_said, "span of {secs} s");
            assert_eq!(ago(*secs), *ago_said, "ago of {secs} s");
        }
    }

    #[test]
    fn no_unit_is_spaced_from_its_number_and_none_is_spelled_out() {
        for (secs, _, _) in TABLE {
            for said in [span(*secs), span_fine(*secs), ago(*secs), took(Duration::from_secs(*secs))] {
                assert!(!said.contains(" min") && !said.contains(" h ") && !said.contains(" m ") && !said.contains(" s "), "{said}");
                assert!(said.chars().next().is_some_and(|first| first.is_ascii_digit() || said == "just now" || said == "yesterday" || said == "<1s"), "{said}");
            }
        }
    }

    #[test]
    fn the_second_unit_is_kept_where_a_plan_hangs_on_it_and_seconds_are_not() {
        let said: Vec<_> = [0, 42, 134, 300, 3_599, 3_600, 3_900, 7_500, 86_400, 93_600, 31 * DAY + 2 * HOUR].iter().map(|secs| span_fine(*secs)).collect();
        assert_eq!(said, ["0s", "42s", "2m", "5m", "59m", "1h", "1h 5m", "2h 5m", "1d", "1d 2h", "31d 2h"]);
        assert_eq!(span_fine(3 * DAY + 4 * HOUR + 59), "3d 4h", "the third unit is never said");
    }

    #[test]
    fn how_long_something_ran_has_tenths_when_it_has_them_and_seconds_to_ten_minutes() {
        let said = |millis: u64| took(Duration::from_millis(millis));
        assert_eq!([said(0), said(300), said(999)], ["<1s", "<1s", "<1s"]);
        assert_eq!([said(1_000), said(1_250), said(2_340), said(5_000), said(9_940), said(9_999)], ["1s", "1.2s", "2.3s", "5s", "9.9s", "9.9s"]);
        assert_eq!([said(10_000), said(59_000), said(60_000), said(75_000)], ["10s", "59s", "1m", "1m 15s"]);
        assert_eq!([said(134_000), said(599_000), said(600_000), said(3_599_000), said(3_661_000), said(25 * 3_600_000)], ["2m 14s", "9m 59s", "10m", "59m", "1h 1m", "1d 1h"]);
    }

    #[test]
    fn a_count_below_zero_is_none_and_any_whole_type_is_taken() {
        assert_eq!((span(-5), span_fine(-5), ago(-5)), ("0s".to_string(), "0s".to_string(), "just now".to_string()));
        assert_eq!((span(90_i64), span(90_u32), span(90_u64)), ("1m".to_string(), "1m".to_string(), "1m".to_string()));
    }

    /// (seconds, how the end of a row says them): the ladder of Cursor's list, which has no seconds, no weeks, no `ago` and no `just now`.
    const SHORT: &[(u64, &str)] = &[
        (0, "1m"),
        (59, "1m"),
        (60, "1m"),
        (119, "1m"),
        (120, "2m"),
        (3_599, "59m"),
        (3_600, "1h"),
        (86_399, "23h"),
        (86_400, "1d"),
        (14 * DAY, "14d"),
        (29 * DAY + 86_399, "29d"),
        (30 * DAY, "1mo"),
        (59 * DAY, "1mo"),
        (60 * DAY, "2mo"),
        (364 * DAY, "12mo"),
        (365 * DAY, "1y"),
        (800 * DAY, "2y"),
        (u64::MAX, "584942417355y"),
    ];

    #[test]
    fn the_end_of_a_row_says_its_time_on_cursors_ladder_with_no_word_after_the_number() {
        for (secs, said) in SHORT {
            assert_eq!(short(*secs), *said, "short of {secs} s");
            assert!(!said.contains("ago") && !said.contains(' '), "{said}");
        }
        assert_eq!((short(-5), short(90_i64), short(90_u32)), ("1m".to_string(), "1m".to_string(), "1m".to_string()), "a count below zero is none, and any whole type is taken");
    }

    #[test]
    fn the_short_time_between_two_instants_is_whole_seconds_and_a_time_ahead_is_a_minute() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        assert_eq!(short_at(now, now - Duration::from_secs(5 * 60 + 59)), "5m");
        assert_eq!(short_at(now, now - Duration::from_millis(59_900)), "1m", "a part of a second is not counted, and a minute that has not passed is a minute");
        assert_eq!(short_at(now, now - Duration::from_secs(30 * 3_600)), "1d");
        assert_eq!(short_at(now, now + Duration::from_secs(500)), "1m", "a time ahead of this clock is now");
    }

    #[test]
    fn the_time_between_two_instants_is_whole_seconds_and_a_time_ahead_is_just_now() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        assert_eq!(ago_at(now, now - Duration::from_secs(90)), "1m ago");
        assert_eq!(ago_at(now, now - Duration::from_millis(59_900)), "just now", "a part of a second is not counted");
        assert_eq!(ago_at(now, now - Duration::from_secs(30 * 3_600)), "yesterday");
        assert_eq!(ago_at(now, now + Duration::from_secs(500)), "just now", "a time ahead of this clock is now");
    }
}
