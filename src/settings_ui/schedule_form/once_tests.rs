//! The form of an Automation and a moment (`at 2026-11-06 09:00`, R13): the kind `Once` begins on tomorrow on the clock of the form (it was the pill `Once`, which wrote the whole
//! moment, until build171, f2), the line under the field says the one time, and a moment that has gone by or is too far ahead is refused where the form can see the clock (the
//! reader of the config keeps one that has gone by, because an entry that ran stays in the file).

use super::*;
use crate::zone::days_from_civil;

/// An instant from what a clock at `offset` hours east of UTC says.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 - offset * 3600
}

/// A draft that has everything but the time.
fn with(when: &str) -> Draft {
    Draft { name: "reminder".into(), command: "echo hi".into(), starts: Starts::Command, ..Draft::blank().at(when) }
}

/// Mended to the NEW fact of build171 (f2), not loosened: the pill wrote the whole moment (`at 2026-11-06 09:00`); the kind `Once` begins on the DATE of tomorrow, on the same clock, and
/// its time field begins at 09:00 (`Parts::default`), so what is said is the same.
#[test]
fn the_kind_once_begins_on_tomorrow_on_the_clock_of_the_form() {
    let utc = Zone::utc();
    let moscow = Zone::fixed("Europe/Moscow", 3 * 3600);
    assert_eq!(tomorrow(&utc, at(0, 2026, 11, 5, 12, 0)), "2026-11-06");
    assert_eq!(tomorrow(&utc, at(0, 2026, 11, 5, 0, 0)), "2026-11-06", "the first minute of a day");
    assert_eq!(tomorrow(&utc, at(0, 2026, 11, 5, 23, 59)), "2026-11-06", "the last");
    // 00:30 on the 6th in Moscow is still the 5th in UTC: tomorrow is the one of the clock that the form is on.
    let late = at(0, 2026, 11, 5, 21, 30);
    assert_eq!(tomorrow(&moscow, late), "2026-11-07");
    assert_eq!(tomorrow(&utc, late), "2026-11-06");
    // The end of a month, of a year, and the leap day.
    assert_eq!(tomorrow(&utc, at(0, 2026, 11, 30, 12, 0)), "2026-12-01");
    assert_eq!(tomorrow(&utc, at(0, 2026, 12, 31, 12, 0)), "2027-01-01");
    assert_eq!(tomorrow(&utc, at(0, 2028, 2, 28, 12, 0)), "2028-02-29");
    assert_eq!(tomorrow(&utc, at(0, 2027, 2, 28, 12, 0)), "2027-03-01");
    assert_eq!(Parts::default().time, "09:00", "and at nine");
}

#[test]
fn what_the_kind_once_begins_with_is_always_a_moment_the_form_accepts() {
    // Across a year of one zone that changes its clock, every half hour is not needed: every 7 hours and 13 minutes lands on every hour of the day over
    // the two nights of the change, which is where tomorrow at nine might not be the instant that a day (86,400 s) later is.
    let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let utc = Zone::utc();
    let mut now = at(0, 2026, 1, 1, 0, 0);
    while now < at(0, 2027, 1, 1, 0, 0) {
        for zone in [&utc, &new_york] {
            let when = schedule_when::compose(WhenKind::Once, &Parts { date: tomorrow(zone, now), ..Parts::default() }).expect("a moment");
            let spec = Spec::parse_as_of(&when, now, zone).unwrap_or_else(|error| panic!("{when} at {now}: {error}"));
            let first = schedule::upcoming(&spec, now, zone, 5);
            assert_eq!(first.len(), 1, "{when} at {now}");
            assert!(first[0] > now && first[0] - now <= 2 * DAY, "{when} at {now} is {} s ahead", first[0] - now);
        }
        now += 7 * 3600 + 13 * 60;
    }
}

#[test]
fn the_line_under_the_field_says_the_one_time_and_a_mistake_in_a_sentence() {
    let utc = Zone::utc();
    let now = at(0, 2026, 11, 5, 12, 0);
    match check_when("at 2026-11-06 09:00", &utc, now) {
        WhenCheck::Times(lines) => {
            assert_eq!(lines.len(), 1, "one moment is one line, not five");
            assert_eq!(lines[0], "Fri 2026-11-06 09:00 +00:00  (in 21h)");
        }
        other => panic!("not a time: {other:?}"),
    }
    let wrong = |when: &str| match check_when(when, &utc, now) {
        WhenCheck::Wrong(words) => words,
        other => panic!("{when}: {other:?}"),
    };
    assert_eq!(wrong("at 2026-02-30 09:00"), "\"at 2026-02-30 09:00\": February 2026 has no day 30.");
    assert_eq!(wrong("at 2026-11-06 24:00"), "\"at 2026-11-06 24:00\": `24` is not an hour (0 to 23).");
    assert!(wrong("at 2026-11-06 09:00:30").contains("no seconds"));
    assert!(wrong("at 2026-11-05 11:00").contains("has gone by"));
    assert!(wrong("at 2025-11-06 09:00").contains("2025 is a year gone by: it is 2026"));
    assert!(wrong("at 2037-11-06 09:00").contains("more than ten years ahead"));
    assert!(wrong("at 2026-11-06").contains("time of day"));
    assert!(wrong("at").contains("date"));
    assert_eq!(check_when("at 2026-11-06 09:00", &Zone::fixed("Europe/Moscow", 3 * 3600), now), WhenCheck::Times(vec![
        "Fri 2026-11-06 09:00 +03:00  (in 18h)".to_string()
    ]), "the moment is on the clock of the zone");
}

#[test]
fn the_form_does_not_save_a_moment_that_has_gone_by_and_says_so_in_one_line() {
    let utc = Zone::utc();
    let now = at(0, 2026, 11, 5, 12, 0);
    let others: Vec<String> = Vec::new();
    // The words of what is wrong (`refusal_as_of` also says where it is told, which `schedule_form_when` pins in the window).
    let as_of = |draft: Draft| draft.refusal_as_of(&others, &utc, now).map(|refusal| refusal.text);
    assert_eq!(as_of(with("at 2026-11-06 09:00")), None);
    let gone = as_of(with("at 2026-11-05 09:00")).expect("it has gone by");
    assert!(gone.starts_with("Not read: \"at 2026-11-05 09:00\": ") && gone.contains("has gone by"), "{gone}");
    assert!(!gone.contains('!'), "{gone}");
    // What `problem` says is first, whatever the clock: a name that is missing is told before a time that is behind.
    assert_eq!(as_of(Draft { name: String::new(), ..with("at 2026-11-05 09:00") }).as_deref(), Some("It needs a name"));
    // The clock is not asked about the other kinds.
    assert_eq!(as_of(with("daily 09:00")), None);
    assert_eq!(as_of(with("sometimes")), with("sometimes").problem(&others));
    // The reader of the config keeps the same entry (it is the form that refuses what is behind).
    assert_eq!(with("at 2026-11-05 09:00").problem(&others), None);
}

/// Mended to the NEW fact of build171 (f2), not loosened: the pill was lit by the first word `at`; the kind `Once` is what a WHOLE moment reads as (a date and a time), and the words
/// that only begin one are not read as any kind: they stay as typed, under More options.
#[test]
fn a_moment_that_is_typed_is_read_as_the_kind_once_and_words_that_only_begin_one_are_not() {
    for (when, once) in [("at 2026-11-06 09:00", true), ("AT 2026-11-06 09:00", true), ("at 2026-11-06", false), ("  at ", false), ("at", false), ("attack", false), ("daily 09:00", false), ("", false)] {
        assert_eq!(schedule_when::read(when).is_some_and(|(kind, _)| kind == WhenKind::Once), once, "{when:?}");
    }
}
