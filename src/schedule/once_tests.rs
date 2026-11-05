//! `at 2026-11-06 09:00`: one moment on a wall clock, which runs once (R13). The language reads it, `next_after` answers it while it is
//! ahead and never after, the two nights a year on which the clock changes keep its one run, and what a person types wrong is pointed at.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// An instant from what a clock at `offset` hours east of UTC says.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60 - offset * 3600
}

fn next(spec: &str, after: Unix, zone: &Zone) -> Option<Unix> {
    next_after(&Spec::parse(spec).unwrap_or_else(|error| panic!("{spec}: {error}")), after, zone)
}

#[test]
fn a_moment_is_read_and_runs_once_and_never_again() {
    let utc = Zone::utc();
    let moment = at(0, 2026, 11, 6, 9, 0);
    assert!(!Spec::parse("at 2026-11-06 09:00").expect("the form").is_event());
    assert_eq!(next("at 2026-11-06 09:00", moment - 1, &utc), Some(moment));
    assert_eq!(next("at 2026-11-06 09:00", moment - 30 * DAY, &utc), Some(moment), "a month before, it is the same moment");
    assert_eq!(next("at 2026-11-06 09:00", moment, &utc), None, "at the moment itself it has come, and has no next");
    assert_eq!(next("at 2026-11-06 09:00", moment + 1, &utc), None);
    assert_eq!(next("at 2026-11-06 09:00", moment + 400 * DAY, &utc), None);
    let spec = Spec::parse("at 2026-11-06 09:00").unwrap();
    assert_eq!(upcoming(&spec, moment - 5, &utc, 5), vec![moment], "five times were asked for, and there is one");
    assert!(upcoming(&spec, moment, &utc, 5).is_empty());
    // The words are read as the other forms read them: any case, any spaces, an hour of one digit, a month or a day of one.
    let plain = Spec::parse("at 2026-01-06 09:05").unwrap();
    assert_eq!(Spec::parse("  AT   2026-1-6   9:05 ").unwrap(), plain);
    assert_eq!(Spec::parse("At 2026-01-06 09:05").unwrap(), plain);
    assert_ne!(Spec::parse("at 2026-01-06 09:06").unwrap(), plain);
}

#[test]
fn the_zone_chooses_the_instant_of_a_moment() {
    let moscow = Zone::fixed("Europe/Moscow", 3 * 3600);
    let utc = Zone::utc();
    let before = at(0, 2026, 11, 1, 0, 0);
    assert_eq!(next("at 2026-11-06 09:00", before, &moscow), Some(at(3, 2026, 11, 6, 9, 0)));
    assert_eq!(next("at 2026-11-06 09:00", before, &utc), Some(at(0, 2026, 11, 6, 9, 0)));
    assert_eq!(at(3, 2026, 11, 6, 9, 0) + 3 * 3600, at(0, 2026, 11, 6, 9, 0), "Moscow's nine o'clock is three hours before UTC's");
}

#[test]
fn a_mistake_in_a_moment_says_where_it_is() {
    // (what is typed, the column of the mistake counted from 0, a part of what is said)
    let table = [
        ("at", 2, "the date (2026-11-06) is missing"),
        ("at 2026-11-06", 13, "the time of day (09:00) is missing"),
        ("at 2026-11-06 09:00 now", 20, "more than"),
        ("at tomorrow 09:00", 3, "not a date"),
        ("at 2026-11 09:00", 3, "not a date"),
        ("at 26-11-06 09:00", 3, "not a date"),
        ("at 2026-11-06-01 09:00", 3, "not a date"),
        ("at 2026-ab-06 09:00", 3, "not a date"),
        ("at 1969-12-31 23:59", 3, "not a year"),
        ("at 2026-13-01 09:00", 8, "not a month"),
        ("at 2026-00-10 09:00", 8, "not a month"),
        ("at 2026-02-30 09:00", 11, "February 2026 has no day 30"),
        ("at 2027-02-29 09:00", 11, "February 2027 has no day 29"),
        ("at 2026-04-31 09:00", 11, "April 2026 has no day 31"),
        ("at 2026-11-00 09:00", 11, "November 2026 has no day 0"),
        ("at 2026-11-06 24:00", 14, "`24` is not an hour"),
        ("at 2026-11-06 09:60", 17, "`60` is not a minute"),
        ("at 2026-11-06 9", 14, "not a time of day"),
        ("at 2026-11-06 09:00:30", 19, "no seconds"),
        ("at 2026-11-06 0900", 14, "not a time of day"),
    ];
    for (spec, at, says) in table {
        let error = Spec::parse(spec).expect_err(spec);
        assert!(error.message.contains(says), "{spec:?}: {error}");
        assert_eq!(error.at, at, "{spec:?}: {error}");
        let pointed = error.pointed(spec);
        assert!(pointed.starts_with(spec) && pointed.contains('^'), "{pointed}");
    }
}

#[test]
fn the_clock_says_what_it_knows_of_a_moment_and_the_reader_of_the_config_only_part_of_it() {
    let utc = Zone::utc();
    let now = at(0, 2026, 11, 5, 12, 0);
    let ask = |spec: &str| Spec::parse_as_of(spec, now, &utc);
    assert!(ask("at 2026-11-06 09:00").is_ok());
    assert!(ask("at 2026-11-05 12:01").is_ok(), "a minute ahead is ahead");
    // (what is typed, the column of the mistake, a part of what is said): a year gone by, a time that has come, a moment of today that is behind.
    for (spec, column, says) in [
        ("at 2025-11-06 09:00", 3, "2025 is a year gone by: it is 2026"),
        ("at 2025-12-31 23:59", 3, "a year gone by"),
        ("at 2026-11-05 12:00", 3, "has gone by"),
        ("at 2026-11-05 11:59", 3, "has gone by"),
        ("at 2026-01-01 00:00", 3, "has gone by"),
    ] {
        let error = ask(spec).expect_err(spec);
        assert_eq!((error.at, error.message.contains(says)), (column, true), "{spec:?}: {error}");
        assert!(error.pointed(spec).contains('^'));
    }
    // What the language alone finds wrong is found first, whatever the clock.
    assert_eq!(ask("at 2026-02-30 09:00").unwrap_err().at, 11);
    assert_eq!(Spec::parse_as_of("daily 09:00", now, &utc), Spec::parse("daily 09:00"), "the other kinds are not asked anything of the clock");
    assert_eq!(Spec::parse_as_of("every 30m", now, &utc), Spec::parse("every 30m"));
    // Ten years ahead is the same day and time ten years on; one minute more is told, and a leap day counts back to the 28th.
    assert!(ask("at 2036-11-05 12:00").is_ok());
    let far = ask("at 2036-11-05 12:01").unwrap_err();
    assert_eq!((far.at, far.message.as_str()), (3, "that is more than ten years ahead"));
    assert!(ask("at 2099-01-01 00:00").is_err());
    let leap = at(0, 2028, 2, 29, 12, 0);
    assert!(Spec::parse_as_of("at 2038-02-28 12:00", leap, &utc).is_ok());
    assert!(Spec::parse_as_of("at 2038-02-28 12:01", leap, &utc).is_err());
    assert!(Spec::parse_as_of("at 2038-03-01 00:00", leap, &utc).is_err());
    // The reader of the config keeps a moment that has come (it ran, or it is made up when the server starts) and leaves out the far one.
    for spec in ["at 2025-11-06 09:00", "at 2026-11-05 11:59", "at 2036-11-05 12:00"] {
        assert!(Spec::parse_kept(spec, now, &utc).is_ok(), "{spec}");
    }
    let far = Spec::parse_kept("at 2036-11-05 12:01", now, &utc).unwrap_err();
    assert_eq!((far.at, far.message.as_str()), (3, "that is more than ten years ahead"));
    // The zone moves the moment against the clock: nine o'clock in Moscow is not yet nine in UTC at the edge of ten years.
    let moscow = Zone::fixed("Europe/Moscow", 3 * 3600);
    let late_in_moscow = at(0, 2026, 11, 5, 21, 30);
    assert!(Spec::parse_as_of("at 2036-11-06 00:00", late_in_moscow, &moscow).is_ok(), "it is 00:30 on the 6th in Moscow already");
    assert!(Spec::parse_as_of("at 2036-11-06 00:00", late_in_moscow, &utc).is_err());
}

#[test]
fn the_calendar_is_the_calendars() {
    // The leap day is there in a leap year and not in the others, the last day of each month is the last, and the century that is not a leap one is not.
    for (spec, ok) in [
        ("at 2028-02-29 12:00", true),
        ("at 2027-02-29 12:00", false),
        ("at 2100-02-29 12:00", false),
        ("at 2400-02-29 12:00", true),
        ("at 2026-12-31 23:59", true),
        ("at 2026-01-31 00:00", true),
        ("at 2026-04-30 00:00", true),
        ("at 2026-04-31 00:00", false),
        ("at 2026-06-31 00:00", false),
        ("at 2026-09-31 00:00", false),
        ("at 2026-11-31 00:00", false),
    ] {
        assert_eq!(Spec::parse(spec).is_ok(), ok, "{spec}");
    }
    // The first and the last instants of a year are one minute apart on the clock and a year apart on the calendar.
    let utc = Zone::utc();
    assert_eq!(next("at 2027-01-01 00:00", at(0, 2026, 12, 31, 23, 59), &utc), Some(at(0, 2027, 1, 1, 0, 0)));
}

#[test]
fn a_moment_the_clock_skips_runs_as_it_comes_out_of_the_gap_and_one_it_repeats_runs_the_first_time_only() {
    let new_york = Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    let est = |month, day, hour, minute| at(-5, 2026, month, day, hour, minute);
    let edt = |month, day, hour, minute| at(-4, 2026, month, day, hour, minute);
    // 2026-03-08: the clock goes from 02:00 to 03:00 and "02:30" is not on it: the moment is the instant the clock jumps over it.
    assert_eq!(next("at 2026-03-08 02:30", est(3, 7, 12, 0), &new_york), Some(edt(3, 8, 3, 0)), "03:00 EDT, which is the instant of 02:00 EST");
    assert_eq!(next("at 2026-03-08 02:30", edt(3, 8, 3, 0) - 1, &new_york), Some(edt(3, 8, 3, 0)));
    assert_eq!(next("at 2026-03-08 02:30", edt(3, 8, 3, 0), &new_york), None, "once, and not again at 03:30");
    assert_eq!(next("at 2026-03-08 02:00", est(3, 7, 12, 0), &new_york), Some(edt(3, 8, 3, 0)), "the first minute of the gap is skipped too");
    assert_eq!(next("at 2026-03-08 03:00", est(3, 7, 12, 0), &new_york), Some(edt(3, 8, 3, 0)), "03:00 is the same instant");
    assert_eq!(next("at 2026-03-08 01:59", est(3, 7, 12, 0), &new_york), Some(est(3, 8, 1, 59)), "the minute before the gap is an ordinary one");
    // 2026-11-01: the clock goes back from 02:00 to 01:00 and "01:30" is on it twice: the moment is the first.
    assert_eq!(next("at 2026-11-01 01:30", edt(11, 1, 0, 0), &new_york), Some(edt(11, 1, 1, 30)));
    assert_eq!(next("at 2026-11-01 01:30", edt(11, 1, 1, 30) - 1, &new_york), Some(edt(11, 1, 1, 30)));
    assert_eq!(next("at 2026-11-01 01:30", edt(11, 1, 1, 30), &new_york), None, "the second 01:30, an hour later, is not another run");
    assert_eq!(next("at 2026-11-01 01:30", est(11, 1, 1, 10), &new_york), None, "from inside the second hour the first has gone by");
    assert_eq!(next("at 2026-11-01 01:30", edt(11, 1, 0, 0), &new_york).map(|first| first + 3600), Some(est(11, 1, 1, 30)));
    // Neither night leaves a list of more than one.
    for spec in ["at 2026-03-08 02:30", "at 2026-11-01 01:30"] {
        let spec = Spec::parse(spec).unwrap();
        assert_eq!(upcoming(&spec, est(3, 1, 0, 0), &new_york, 5).len(), 1, "{spec:?}");
    }
    // The south has the change the other way round, and Lord Howe's is half an hour.
    let sydney = Zone::posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
    assert_eq!(next("at 2026-10-04 02:30", at(10, 2026, 10, 3, 3, 0), &sydney), Some(at(11, 2026, 10, 4, 3, 0)));
    assert_eq!(next("at 2026-10-04 02:30", at(11, 2026, 10, 4, 3, 0), &sydney), None);
    let howe = Zone::posix("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").unwrap();
    assert_eq!(next("at 2026-10-04 02:15", at(10, 2026, 10, 3, 12, 0), &howe), Some(at(0, 2026, 10, 3, 15, 30)));
}
