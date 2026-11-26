//! The time of an Automation asked by KIND (`build171_automation_form_calm`, f2): `Every few minutes`, `Hourly`, `Daily`, `Weekdays`, `Some days`, `Once` and
//! `On file change`, each with only the fields that kind needs (a number of minutes, a time of day, the days, a date, the files), and what each says in the
//! language of `schedule.rs` (`every 30m`, `weekly mon,thu 09:00`, `at 2026-11-09 09:00`). What is stored is that text and nothing else (the config and
//! `schedule.rs` do not change): the kinds only write it and read it back. A time that the seven cannot say (`every 2h`, two times a day, a cron line, an
//! event of an agent, a debounce) is the eighth kind, `Type it yourself`, and keeps its words as they were typed. A part that is wrong is a sentence for the
//! part, under it (`Refused`), as Muxin's dialog does it ("Every 1 to 59 minutes."), and not a line beside the buttons. Plain values and no window: the
//! tests below are the proof, and `schedule_form.rs` draws what this says.

use crate::schedule::{Spec, month_name};
use crate::zone::{DAY, Zone, civil_from_days};

/// What kind of time it is: the seven that a person asks for by name, and the one that is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WhenKind {
    Minutes,
    Hourly,
    Daily,
    Weekdays,
    SomeDays,
    Once,
    FileChange,
    /// Another time (`every 2h`, a cron line, two times a day): its words are typed, under More options.
    Typed,
}

/// The kinds in the order of the list a person chooses from.
pub(super) const KINDS: [WhenKind; 8] =
    [WhenKind::Minutes, WhenKind::Hourly, WhenKind::Daily, WhenKind::Weekdays, WhenKind::SomeDays, WhenKind::Once, WhenKind::FileChange, WhenKind::Typed];

impl WhenKind {
    /// What the list says.
    pub(super) fn words(self) -> &'static str {
        match self {
            WhenKind::Minutes => tr!("Every few minutes"),
            WhenKind::Hourly => tr!("Hourly"),
            WhenKind::Daily => tr!("Daily"),
            WhenKind::Weekdays => tr!("Weekdays"),
            WhenKind::SomeDays => tr!("Some days"),
            WhenKind::Once => tr!("Once"),
            WhenKind::FileChange => tr!("On file change"),
            WhenKind::Typed => tr!("Type it yourself"),
        }
    }

    /// Where it stands in `KINDS`: what the select chooses by.
    pub(super) fn index(self) -> usize {
        KINDS.iter().position(|kind| *kind == self).unwrap_or(0)
    }
}

/// The days of the week as the chips of `Some days` are drawn, Monday first: what the language calls a day, and what the chip says.
pub(super) const DAYS: [(&str, &str); 7] = [
    ("mon", tr_const!("Mon")),
    ("tue", tr_const!("Tue")),
    ("wed", tr_const!("Wed")),
    ("thu", tr_const!("Thu")),
    ("fri", tr_const!("Fri")),
    ("sat", tr_const!("Sat")),
    ("sun", tr_const!("Sun")),
];

/// The days of `Some days` as the language names them: `mon,thu`.
pub(super) fn day_words(days: u8) -> String {
    DAYS.iter().enumerate().filter(|(n, _)| days & (1 << n) != 0).map(|(_, (word, _))| *word).collect::<Vec<_>>().join(",")
}

/// What the reader of the language says of a moment, as a sentence for the part it is about: a capital, and a full stop at the end.
pub(super) fn sentence(message: &str) -> String {
    let message = message.trim().trim_end_matches('.');
    let mut chars = message.chars();
    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

/// What the fields of the kinds say, as they were typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Parts {
    /// How many minutes between two runs.
    pub(super) minutes: String,
    /// The time of day, `09:00`.
    pub(super) time: String,
    /// The day of a moment, `2026-11-09`.
    pub(super) date: String,
    /// The files that an event is about.
    pub(super) glob: String,
    /// The days of `Some days`, a bit for each from Monday (bit 0) to Sunday (bit 6).
    pub(super) days: u8,
}

impl Default for Parts {
    /// What a kind begins with when nothing was said for it: half an hour, nine in the morning, Mondays, the sources.
    fn default() -> Parts {
        Parts { minutes: "30".to_string(), time: "09:00".to_string(), date: String::new(), glob: "src/**".to_string(), days: 1 }
    }
}

/// The part of the time that a refusal is about: it is told under that part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Minutes,
    Time,
    Days,
    Date,
    Glob,
    /// The words that were typed, as they are.
    Typed,
}

/// One part that cannot be read, and the sentence for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    pub(super) at: Asked,
    pub(super) text: String,
}

fn refused(at: Asked, text: &str) -> Refused {
    Refused { at, text: text.to_string() }
}

/// A run of digits only, which `parse` would not say of `+5` or ` 5`.
fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `9:05` and `09:05` are `09:05`: hours and minutes, and the minutes in two digits, as the language reads a time of day.
fn clock(text: &str) -> Result<String, Refused> {
    let said = || refused(Asked::Time, tr!("A time like 09:00."));
    let (hour, minute) = text.trim().split_once(':').ok_or_else(said)?;
    if !digits(hour) || hour.len() > 2 || !digits(minute) || minute.len() != 2 {
        return Err(said());
    }
    let (hour, minute): (u32, u32) = (hour.parse().unwrap_or(99), minute.parse().unwrap_or(99));
    if hour > 23 || minute > 59 {
        return Err(said());
    }
    Ok(format!("{hour:02}:{minute:02}"))
}

/// `2026-11-9` is `2026-11-09`: the year in four digits, the month and the day in one or two. Whether the calendar has it is asked of the language
/// (`Spec::parse_as_of` says `November 2026 has no day 31`), which the form puts under the date.
fn date(text: &str) -> Result<String, Refused> {
    let said = || refused(Asked::Date, tr!("A date like 2026-11-09."));
    let parts: Vec<&str> = text.trim().split('-').collect();
    let &[year, month, day] = parts.as_slice() else { return Err(said()) };
    if year.len() != 4 || !digits(year) || !digits(month) || month.len() > 2 || !digits(day) || day.len() > 2 {
        return Err(said());
    }
    Ok(format!("{year}-{month:0>2}-{day:0>2}"))
}

/// The words of the language for a kind and what its fields say, or the first part that cannot be read. `Typed` has no words of its own: they are what was
/// typed, and the caller has them.
pub(super) fn compose(kind: WhenKind, parts: &Parts) -> Result<String, Refused> {
    match kind {
        WhenKind::Minutes => match parts.minutes.trim().parse::<u32>() {
            // The words of the language (`every 30m`), which a person types and `schedule.rs` reads: not a time that is said to anyone, so they are not
            // put together as `{minutes}m`, which the words test takes for one (and no marker of its capped list is spent on them).
            Ok(minutes) if digits(parts.minutes.trim()) && (1..=59).contains(&minutes) => Ok(["every ", &minutes.to_string(), "m"].concat()),
            _ => Err(refused(Asked::Minutes, tr!("Every 1 to 59 minutes."))),
        },
        WhenKind::Hourly => Ok("every 1h".to_string()),
        WhenKind::Daily => Ok(format!("daily {}", clock(&parts.time)?)),
        WhenKind::Weekdays => Ok(format!("weekdays {}", clock(&parts.time)?)),
        WhenKind::SomeDays => {
            let days = day_words(parts.days);
            if days.is_empty() {
                return Err(refused(Asked::Days, tr!("Pick a day.")));
            }
            Ok(format!("weekly {days} {}", clock(&parts.time)?))
        }
        WhenKind::Once => {
            let day = date(&parts.date)?;
            Ok(format!("at {day} {}", clock(&parts.time)?))
        }
        WhenKind::FileChange => {
            let glob = parts.glob.trim();
            if glob.is_empty() {
                Err(refused(Asked::Glob, tr!("Which files? Like src/**.")))
            } else if glob.contains('"') {
                Err(refused(Asked::Glob, tr!("The files are named without quote marks.")))
            } else {
                Ok(format!("on file_changed \"{glob}\""))
            }
        }
        WhenKind::Typed => Ok(String::new()),
    }
}

/// A day of `weekly` as a chip counts it (Monday is 0): the language counts from Sunday, by name (the first three letters, or all of them) or by number.
fn chip_of(item: &str) -> Option<u8> {
    let lower = item.to_ascii_lowercase();
    let names = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    let from_sunday = lower
        .parse::<u8>()
        .ok()
        .filter(|n| *n <= 6)
        .or_else(|| names.iter().position(|name| lower == *name || (lower.len() == 3 && name.starts_with(&lower))).map(|n| n as u8))?;
    Some((from_sunday + 6) % 7)
}

/// The kind that a time says and what its fields say, when it is a time of the seven and says nothing that the kind cannot: what is composed
/// from the fields means the same as what was read (`Spec` is compared, not the text, so `daily 9:00` is `Daily` at 09:00). Anything else is `None`: it is
/// typed.
pub(super) fn read(when: &str) -> Option<(WhenKind, Parts)> {
    let text = when.trim();
    let spec = Spec::parse(text).ok()?;
    let words: Vec<&str> = text.split_whitespace().collect();
    let first = words.first()?.to_ascii_lowercase();
    let mut parts = Parts::default();
    let kind = match (&spec, first.as_str()) {
        (Spec::Every(3600), _) => WhenKind::Hourly,
        (Spec::Every(seconds), _) if seconds % 60 == 0 && (60..=59 * 60).contains(seconds) => {
            parts.minutes = (seconds / 60).to_string();
            WhenKind::Minutes
        }
        (Spec::At(_), "daily") if words.len() == 2 => {
            parts.time = words[1].to_string();
            WhenKind::Daily
        }
        (Spec::At(_), "weekdays") if words.len() == 2 => {
            parts.time = words[1].to_string();
            WhenKind::Weekdays
        }
        (Spec::At(_), "weekly") if words.len() == 3 => {
            parts.time = words[2].to_string();
            parts.days = words[1].split(',').try_fold(0u8, |days, item| chip_of(item).map(|chip| days | 1 << chip))?;
            WhenKind::SomeDays
        }
        (Spec::Once { wall }, _) => {
            let (year, month, day) = civil_from_days(wall.div_euclid(DAY));
            let of_day = wall.rem_euclid(DAY);
            parts.date = format!("{year:04}-{month:02}-{day:02}");
            parts.time = format!("{:02}:{:02}", of_day / 3600, of_day % 3600 / 60);
            WhenKind::Once
        }
        (Spec::FileChanged { glob, .. }, _) => {
            parts.glob = glob.clone();
            WhenKind::FileChange
        }
        _ => return None,
    };
    let again = compose(kind, &parts).ok()?;
    (Spec::parse(&again).ok()? == spec).then_some((kind, parts))
}

/// The name of a place for a sentence: `Europe/Moscow` is `Moscow time`, `America/New_York` is `New York time`, and a clock that is only an offset
/// (`+03:00`, `MSK`, a rule such as `CET-1CEST,...`) is `UTC+03:00` by what it says at `at`, `UTC` where it says nothing more.
pub(super) fn zone_words(zone: &Zone, at: i64) -> String {
    let name = zone.name();
    // A place of the database is `Area/Place` and nothing else. A rule such as `CET-1CEST,M3.5.0,M10.5.0/3` has a slash in it too (and said `3 time`), and
    // `Etc/GMT+3` is a place whose sign is the other way round: both are said by their offset.
    if let Some((_, place)) = name.rsplit_once('/')
        && !name.starts_with("Etc/")
        && name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '+' | '/'))
        && place.starts_with(|ch: char| ch.is_ascii_alphabetic())
    {
        return tr_f!("{} time", place.replace('_', " "));
    }
    let offset = zone.offset_at(at);
    if offset == 0 {
        return tr!("UTC").to_string();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let (hours, minutes) = (offset.abs() / 3600, offset.abs() % 3600 / 60);
    // The offset is made first: a hole of a text holds a finished piece and takes no width or fill of its own.
    let from_utc = if minutes == 0 { format!("{sign}{hours:02}:00") } else { format!("{sign}{hours:02}:{minutes:02}") };
    tr_f!("UTC{from_utc}", from_utc = from_utc)
}

/// An instant as a person says it in a line: `Mon 9 Nov, 09:00`, with the year (`Mon 9 Nov 2027, 09:00`) when it is not this one, and the clock it is on
/// after it, `(Moscow time)`. No date in the order of a machine.
pub(super) fn next_words(at: i64, zone: &Zone, now: i64) -> String {
    let (civil, here) = (zone.civil(at), zone.civil(now));
    let days = [tr!("Sun"), tr!("Mon"), tr!("Tue"), tr!("Wed"), tr!("Thu"), tr!("Fri"), tr!("Sat")];
    let month = month_name(civil.month);
    let year = if civil.year == here.year { String::new() } else { format!(" {}", civil.year) };
    format!(
        "{} {} {}{year}, {:02}:{:02} ({})",
        days[civil.weekday.rem_euclid(7) as usize],
        civil.day,
        month.get(..3).unwrap_or(&month),
        civil.hour,
        civil.minute,
        zone_words(zone, at)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(minutes: &str, time: &str, date: &str, glob: &str, days: u8) -> Parts {
        Parts { minutes: minutes.into(), time: time.into(), date: date.into(), glob: glob.into(), days }
    }

    #[test]
    fn each_kind_says_its_fields_in_the_words_of_the_language() {
        let fields = parts("15", "9:05", "2031-6-5", "src/**", 0b0001001);
        let said = |kind| compose(kind, &fields).expect("a kind that is said");
        assert_eq!(said(WhenKind::Minutes), "every 15m");
        assert_eq!(said(WhenKind::Hourly), "every 1h");
        assert_eq!(said(WhenKind::Daily), "daily 09:05");
        assert_eq!(said(WhenKind::Weekdays), "weekdays 09:05");
        assert_eq!(said(WhenKind::SomeDays), "weekly mon,thu 09:05");
        assert_eq!(said(WhenKind::Once), "at 2031-06-05 09:05");
        assert_eq!(said(WhenKind::FileChange), "on file_changed \"src/**\"");
        assert_eq!(said(WhenKind::Typed), "", "the typed words are not made here");
        for kind in KINDS {
            if kind != WhenKind::Typed {
                assert!(Spec::parse(&said(kind)).is_ok(), "{kind:?}: the language reads what was composed");
            }
        }
    }

    #[test]
    fn a_part_that_is_wrong_is_one_sentence_for_that_part() {
        let bad = |kind, fields: Parts| compose(kind, &fields).expect_err("a part that cannot be read");
        let (one, at) = (Parts::default(), Asked::Minutes);
        for minutes in ["0", "60", "", "x", "+5", "1.5", "-3", " "] {
            assert_eq!(bad(WhenKind::Minutes, Parts { minutes: minutes.into(), ..one.clone() }), Refused { at, text: "Every 1 to 59 minutes.".into() }, "{minutes:?}");
        }
        for time in ["", "9", "25:00", "09:60", "09:5", "9:005", "ab:cd", "09:00:00"] {
            assert_eq!(bad(WhenKind::Daily, Parts { time: time.into(), ..one.clone() }), Refused { at: Asked::Time, text: "A time like 09:00.".into() }, "{time:?}");
        }
        assert_eq!(bad(WhenKind::SomeDays, Parts { days: 0, ..one.clone() }), Refused { at: Asked::Days, text: "Pick a day.".into() });
        assert_eq!(bad(WhenKind::Once, one.clone()).at, Asked::Date, "no date is said for Once until one is typed");
        for date in ["2031-06", "06-05-2031", "2031/06/05", "31-6-5", "2031-006-05", "2031-06-005", "x"] {
            assert_eq!(bad(WhenKind::Once, Parts { date: date.into(), ..one.clone() }).at, Asked::Date, "{date:?}");
        }
        assert_eq!(bad(WhenKind::FileChange, Parts { glob: " ".into(), ..one.clone() }).at, Asked::Glob);
        assert_eq!(bad(WhenKind::FileChange, Parts { glob: "a\"b".into(), ..one.clone() }).at, Asked::Glob);
        // Which part is told first is the one that is drawn first: the days over the time, the date over the time.
        assert_eq!(bad(WhenKind::SomeDays, Parts { days: 0, time: "x".into(), ..one.clone() }).at, Asked::Days);
        assert_eq!(bad(WhenKind::Once, Parts { date: "x".into(), time: "x".into(), ..one }).at, Asked::Date);
    }

    #[test]
    fn a_time_of_the_seven_is_read_back_into_its_kind_and_its_fields() {
        let read_as = read;
        assert_eq!(read_as("every 30m"), Some((WhenKind::Minutes, Parts { minutes: "30".into(), ..Parts::default() })));
        assert_eq!(read_as("every 1h"), Some((WhenKind::Hourly, Parts::default())));
        assert_eq!(read_as("every 60m"), Some((WhenKind::Hourly, Parts::default())), "an hour is an hour however it was said");
        assert_eq!(read_as("Daily 9:00"), Some((WhenKind::Daily, Parts { time: "9:00".into(), ..Parts::default() })));
        assert_eq!(read_as("weekdays 18:30"), Some((WhenKind::Weekdays, Parts { time: "18:30".into(), ..Parts::default() })));
        assert_eq!(read_as("weekly thu,mon 10:00"), Some((WhenKind::SomeDays, Parts { time: "10:00".into(), days: 0b0001001, ..Parts::default() })));
        assert_eq!(read_as("weekly Sunday 08:15"), Some((WhenKind::SomeDays, Parts { time: "08:15".into(), days: 0b1000000, ..Parts::default() })));
        assert_eq!(read_as("weekly 1,5 08:15"), Some((WhenKind::SomeDays, Parts { time: "08:15".into(), days: 0b0010001, ..Parts::default() })), "numbers count from Sunday");
        assert_eq!(read_as("at 2031-06-15 09:00"), Some((WhenKind::Once, Parts { date: "2031-06-15".into(), time: "09:00".into(), ..Parts::default() })));
        assert_eq!(read_as("on file_changed \"src/**\""), Some((WhenKind::FileChange, Parts { glob: "src/**".into(), ..Parts::default() })));
        assert_eq!(read_as("on file_changed \"my docs/*.md\" debounce 30s"), Some((WhenKind::FileChange, Parts { glob: "my docs/*.md".into(), ..Parts::default() })), "the debounce of 30 seconds is the one that is said");
        // What each kind composes from what it read says the same as what was read.
        for when in ["every 30m", "every 1h", "daily 09:00", "weekdays 18:30", "weekly mon,thu 10:00", "at 2031-06-15 09:00", "on file_changed \"src/**\""] {
            let (kind, fields) = read(when).expect(when);
            assert_eq!(compose(kind, &fields).as_deref(), Ok(when), "{when}: the words that were read are the words that are composed");
        }
    }

    #[test]
    fn a_time_the_seven_cannot_say_is_typed_and_is_never_changed_into_one_of_them() {
        for when in [
            "every 2h",
            "every 1d",
            "every 90m",
            "every 45s",
            "daily 09:00,17:00",
            "weekdays 09:00,17:00",
            "weekly mon 09:00,10:00",
            "*/5 * * * *",
            "0 9 * * 1-5",
            "@hourly",
            "@daily",
            "on file_changed \"src/**\" debounce 10s",
            "on agent_done \"duo/builder\"",
            "sometimes",
            "",
        ] {
            assert_eq!(read(when), None, "{when:?}");
        }
    }

    #[test]
    fn a_place_is_named_for_a_sentence_and_a_bare_offset_is_said_as_one() {
        let at = 1_760_000_000;
        assert_eq!(zone_words(&Zone::fixed("Europe/Moscow", 3 * 3600), at), "Moscow time");
        assert_eq!(zone_words(&Zone::fixed("America/New_York", -5 * 3600), at), "New York time");
        assert_eq!(zone_words(&Zone::fixed("America/Argentina/Buenos_Aires", -3 * 3600), at), "Buenos Aires time");
        assert_eq!(zone_words(&Zone::utc(), at), "UTC");
        assert_eq!(zone_words(&Zone::fixed("+03:00", 3 * 3600), at), "UTC+03:00");
        assert_eq!(zone_words(&Zone::fixed("MSK", 3 * 3600), at), "UTC+03:00");
        assert_eq!(zone_words(&Zone::fixed("-0530", -(5 * 3600 + 1800)), at), "UTC-05:30");
        assert_eq!(zone_words(&Zone::fixed("Etc/GMT+3", -3 * 3600), at), "UTC-03:00", "a place whose sign is the other way round is not named by it");
        assert_eq!(zone_words(&Zone::posix("CET-1CEST,M3.5.0,M10.5.0/3").expect("a rule"), at), "UTC+02:00", "a rule is said by its offset at that time, not as the rule");
    }

    #[test]
    fn the_next_run_is_said_as_a_day_and_a_time_with_its_clock_and_no_date_of_a_machine() {
        let zone = Zone::fixed("Europe/Moscow", 3 * 3600);
        // Thursday 2025-10-09, a quarter to noon in Moscow.
        let now = 1_760_000_000;
        let tomorrow = crate::schedule::next_after(&Spec::parse("daily 09:00").expect("a time"), now, &zone).expect("a next run");
        assert_eq!(next_words(tomorrow, &zone, now), "Fri 10 Oct, 09:00 (Moscow time)");
        let far = crate::schedule::instant_of(&Spec::parse("at 2031-06-15 09:00").expect("a moment"), &zone).expect("an instant");
        assert_eq!(next_words(far, &zone, now), "Sun 15 Jun 2031, 09:00 (Moscow time)", "the year is said when it is not this one");
        let said = next_words(tomorrow, &zone, now);
        assert!(!said.contains("2025") && !said.contains("+03:00") && !said.contains("-10-"), "{said}");
    }
}
