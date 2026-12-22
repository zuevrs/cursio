//! What the next runs of an Automation are told to be: up to three instants on the clock of its zone, each after now and each one that the scheduler arms, and, where there are none, the state that
//! says why (off, an event, a moment that has run or gone by, a time that was missed, a time or a zone that cannot be read). Nothing is armed, started or written to tell it.

use super::preview::{Preview, Wrong};
use super::*;
use crate::zone::{DAY, days_from_civil, local_in_test};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The instant of a time on a clock that is `offset` hours east of UTC.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    utc(year, month, day, hour, minute) - offset * 3600
}

/// Winter on New York's clock, in 2026.
fn est(month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    at(-5, 2026, month, day, hour, minute)
}

/// Summer on New York's clock, in 2026.
fn edt(month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    at(-4, 2026, month, day, hour, minute)
}

/// The clock of these tests: ten in the morning of a Tuesday, in UTC.
fn now() -> Unix {
    utc(2026, 12, 15, 10, 0)
}

/// The United States' Eastern time: its clocks go forward on 2026-03-08 and back on 2026-11-01.
fn new_york() -> Zone {
    Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
}

/// The line of an entry that puts its times on UTC, so that the clock of the computer that runs a test is none of its business.
const UTC: &str = "tz = \"UTC\"";

/// An entry as the config keeps it; `more` is lines that are added to its table. Its time is in single quotes, so that the quotes of an event's own are left alone.
/// Its name is at most 20 characters, as the config has it (a name is the front of the names of its panes): a longer one is a problem of the config, which fails here.
fn entry(name: &str, when: &str, more: &str) -> ScheduleConfig {
    let text = format!("[[schedule]]\nname = \"{name}\"\nwhen = '{when}'\ncommand = \"./run.sh\"\nproject = \"/tmp\"\n{more}\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new(), "{when}");
    config.schedules.list[0].clone()
}

/// A run of `schedule` that began at `started`, for the reason `why`.
fn run(schedule: &str, why: &str, started: Unix) -> Run {
    Run { id: 1, schedule: schedule.to_string(), started, finished: Some(started + 60), status: Status::Done, why: why.to_string(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

/// The times of an entry that runs.
fn told(schedule: &ScheduleConfig, history: &[Run], now: Unix) -> Vec<Unix> {
    match Preview::of_entry(schedule, history, now) {
        Preview::Runs { times, .. } => times,
        other => panic!("{} was to run, and is told {other:?}", schedule.when),
    }
}

#[test]
fn a_calendar_entry_tells_the_next_three_times_on_the_clock_that_it_names() {
    // (when, the zone it names, now, the three times)
    let table: [(&str, &str, Unix, [Unix; 3]); 7] = [
        // Ten in UTC is one in the afternoon in Moscow: this morning's nine has gone by there, so the first is tomorrow's.
        ("daily 09:00", "+03:00", now(), [utc(2026, 12, 16, 6, 0), utc(2026, 12, 17, 6, 0), utc(2026, 12, 18, 6, 0)]),
        // And two in the morning at -08:00, where today's nine is still ahead.
        ("daily 09:00", "-08:00", now(), [utc(2026, 12, 15, 17, 0), utc(2026, 12, 16, 17, 0), utc(2026, 12, 17, 17, 0)]),
        // From a Friday, the weekend has none.
        ("weekdays 09:00", "UTC", utc(2026, 12, 18, 10, 0), [utc(2026, 12, 21, 9, 0), utc(2026, 12, 22, 9, 0), utc(2026, 12, 23, 9, 0)]),
        ("weekly mon,thu 10:00", "UTC", now(), [utc(2026, 12, 17, 10, 0), utc(2026, 12, 21, 10, 0), utc(2026, 12, 24, 10, 0)]),
        // A cron line, the turn of the year, and a day that only a leap year has, which is found by a search that is bounded.
        ("*/20 * * * *", "UTC", now(), [utc(2026, 12, 15, 10, 20), utc(2026, 12, 15, 10, 40), utc(2026, 12, 15, 11, 0)]),
        ("0 0 1 * *", "UTC", now(), [utc(2027, 1, 1, 0, 0), utc(2027, 2, 1, 0, 0), utc(2027, 3, 1, 0, 0)]),
        ("0 0 29 2 *", "UTC", now(), [utc(2028, 2, 29, 0, 0), utc(2032, 2, 29, 0, 0), utc(2036, 2, 29, 0, 0)]),
    ];
    for (when, tz, now, expected) in table {
        let schedule = entry("preview-calendar", when, &format!("tz = \"{tz}\""));
        match Preview::of_entry(&schedule, &[], now) {
            Preview::Runs { zone, times } => assert_eq!((zone.name(), times), (tz, expected.to_vec()), "{when} on {tz}"),
            other => panic!("{when} on {tz}: {other:?}"),
        }
    }
}

#[test]
fn an_entry_that_names_no_zone_is_told_on_the_clock_of_the_computer() {
    let _in_moscow = local_in_test(Zone::fixed("Moscow", 3 * 3600));
    let schedule = entry("preview-local", "daily 09:00", "");
    match Preview::of_entry(&schedule, &[], now()) {
        Preview::Runs { zone, times } => {
            assert_eq!(zone.name(), "Moscow");
            assert_eq!(times, [utc(2026, 12, 16, 6, 0), utc(2026, 12, 17, 6, 0), utc(2026, 12, 18, 6, 0)]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_every_entry_counts_from_its_last_run_and_a_run_by_hand_does_not_move_it() {
    let every = entry("preview-every", "every 6h", UTC);
    let hours = |first: i64| [now() + first * 3600, now() + (first + 6) * 3600, now() + (first + 12) * 3600];
    // Never run: from now.
    assert_eq!(told(&every, &[], now()), hours(6));
    // It ran two hours ago: the first is four hours from now, and each one after it is a length on.
    assert_eq!(told(&every, &[run("preview-every", "schedule", now() - 2 * 3600)], now()), hours(4));
    // A run that a person asked for, and a run of another Automation, are no run on its time.
    let others = [run("preview-every", "manual", now() - 2 * 3600), run("other", "schedule", now() - 2 * 3600)];
    assert_eq!(told(&every, &others, now()), hours(6));
}

#[test]
fn the_time_that_the_clocks_skip_is_told_once_at_the_instant_they_jump() {
    let _in_new_york = local_in_test(new_york());
    // 2026-03-08: at 02:00 the clock goes to 03:00, so "02:30" is not on it. It runs as the clock comes out of the gap, and the nights after at their own 02:30.
    let daily = entry("preview-gap", "daily 02:30", "");
    assert_eq!(told(&daily, &[], est(3, 7, 12, 0)), [edt(3, 8, 3, 0), edt(3, 9, 2, 30), edt(3, 10, 2, 30)]);
    // From the instant it jumps, the skipped time is behind: it is not told again for that night.
    assert_eq!(told(&daily, &[], edt(3, 8, 3, 0)), [edt(3, 9, 2, 30), edt(3, 10, 2, 30), edt(3, 11, 2, 30)]);
    // An hourly one has one run for the skipped hour, and a half-hourly one has one, at the jump, for the hour's two.
    let hourly = entry("preview-gap-hourly", "0 * * * *", "");
    assert_eq!(told(&hourly, &[], est(3, 8, 1, 0)), [edt(3, 8, 3, 0), edt(3, 8, 4, 0), edt(3, 8, 5, 0)]);
    let half = entry("preview-gap-half", "*/30 * * * *", "");
    assert_eq!(told(&half, &[], est(3, 8, 1, 30)), [edt(3, 8, 3, 0), edt(3, 8, 3, 30), edt(3, 8, 4, 0)]);
}

#[test]
fn the_time_that_the_clocks_say_twice_is_told_at_its_first_hour_only() {
    let _in_new_york = local_in_test(new_york());
    // 2026-11-01: at 02:00 the clock goes back to 01:00, so "01:30" is on it twice. It runs the first time, and the nights after it once.
    let daily = entry("preview-repeat", "daily 01:30", "");
    assert_eq!(told(&daily, &[], edt(10, 31, 12, 0)), [edt(11, 1, 1, 30), est(11, 2, 1, 30), est(11, 3, 1, 30)]);
    // From inside the second hour the first has gone by, and that night is not told again.
    assert_eq!(told(&daily, &[], est(11, 1, 1, 10)), [est(11, 2, 1, 30), est(11, 3, 1, 30), est(11, 4, 1, 30)]);
    // An hourly one goes through the night, and the hour that is said twice counts once.
    let hourly = entry("preview-repeat-hour", "0 * * * *", "");
    assert_eq!(told(&hourly, &[], edt(11, 1, 0, 30)), [edt(11, 1, 1, 0), est(11, 1, 2, 0), est(11, 1, 3, 0)]);
}

#[test]
fn the_south_and_a_change_of_half_an_hour_are_told_the_same_way() {
    // 2026-10-04: at 02:00 the clock goes to 03:00 (+10 to +11).
    let _in_sydney = local_in_test(Zone::posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap());
    let sydney = entry("preview-sydney", "daily 02:30", "");
    assert_eq!(told(&sydney, &[], at(10, 2026, 10, 3, 3, 0)), [at(11, 2026, 10, 4, 3, 0), at(11, 2026, 10, 5, 2, 30), at(11, 2026, 10, 6, 2, 30)]);
    // Lord Howe's clock jumps from 02:00 to 02:30 that night: the run of 02:15 is at the jump, 15:30 UTC, and the nights after it are at 02:15 on the new clock.
    let _in_howe = local_in_test(Zone::posix("<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").unwrap());
    let howe = entry("preview-howe", "daily 02:15", "");
    assert_eq!(told(&howe, &[], at(10, 2026, 10, 3, 12, 0)), [at(0, 2026, 10, 3, 15, 30), at(0, 2026, 10, 4, 15, 15), at(0, 2026, 10, 5, 15, 15)]);
}

#[test]
fn a_moment_is_one_time_and_none_after_it_also_where_the_clocks_skip_or_say_twice() {
    let _in_new_york = local_in_test(new_york());
    // (when, the zone it names or none, now, its one time): a moment in UTC, on an offset, in the hour that is skipped (it is the instant of the jump) and in the hour that is said twice (the first).
    let table: [(&str, Option<&str>, Unix, Unix); 4] = [
        ("at 2026-12-20 09:00", Some("UTC"), now(), utc(2026, 12, 20, 9, 0)),
        ("at 2026-12-20 09:00", Some("+03:00"), now(), utc(2026, 12, 20, 6, 0)),
        ("at 2026-03-08 02:30", None, est(3, 7, 12, 0), edt(3, 8, 3, 0)),
        ("at 2026-11-01 01:30", None, edt(10, 31, 12, 0), edt(11, 1, 1, 30)),
    ];
    for (row, (when, tz, now, time)) in table.into_iter().enumerate() {
        let schedule = entry(&format!("preview-moment-{row}"), when, &tz.map_or(String::new(), |tz| format!("tz = \"{tz}\"")));
        assert_eq!(told(&schedule, &[], now), [time], "{when}");
    }
}

#[test]
fn a_moment_that_came_while_nothing_ran_is_missed_and_past_what_is_made_up_it_is_gone() {
    let moment = entry("preview-missed", "at 2026-12-15 08:00", UTC);
    let due = utc(2026, 12, 15, 8, 0);
    // Two hours late: the server makes it up when it starts, and a moment has no time after it.
    match Preview::of_entry(&moment, &[], now()) {
        Preview::Missed { zone, due: missed, times } => assert_eq!((zone.name(), missed, times), ("UTC", due, Vec::new())),
        other => panic!("{other:?}"),
    }
    // The second that it comes it is due, and until then it is a time that is ahead.
    assert_eq!(told(&moment, &[], due - 1), [due]);
    assert!(matches!(Preview::of_entry(&moment, &[], due), Preview::Missed { .. }));
    // As late as it is made up, and one second later, when it is not.
    assert!(matches!(Preview::of_entry(&moment, &[], due + CATCH_UP), Preview::Missed { .. }));
    assert_eq!(Preview::of_entry(&moment, &[], due + CATCH_UP + 1), Preview::Spent);
    // The words of a moment that has gone by are not taken by the form, which is where one that was never to run is refused: an entry that has it is the one that is missed.
    assert!(Spec::parse_as_of("at 2026-12-15 08:00", now(), &Zone::utc()).is_err());
}

#[test]
fn a_moment_that_has_run_is_spent_by_what_the_entry_says_or_what_the_history_has() {
    let due = utc(2026, 12, 15, 8, 0);
    let plain = entry("preview-spent", "at 2026-12-15 08:00", UTC);
    // The entry says that it ran: the scheduler writes that a moment after the run begins.
    let told_done = entry("preview-told", "at 2026-12-15 08:00", &format!("{UTC}\ndone = \"at 2026-12-15 08:00\""));
    assert_eq!(Preview::of_entry(&told_done, &[], now()), Preview::Spent);
    // The history says it where the entry does not (the write of that word can fail), for a run on its time and for one that made it up.
    for why in ["schedule", "catch-up"] {
        assert_eq!(Preview::of_entry(&plain, &[run("preview-spent", why, due + 1)], now()), Preview::Spent, "{why}");
    }
    // A run by hand, one that began before its time, and one of another Automation do not spend it: it is still missed.
    let not_its = [run("preview-spent", "manual", due + 1), run("preview-spent", "schedule", due - 60), run("other", "schedule", due + 1)];
    assert!(matches!(Preview::of_entry(&plain, &not_its, now()), Preview::Missed { .. }));
    // What the entry says wins over a time that is still ahead: the scheduler arms nothing for a moment that is told done either (`once_due`).
    let ahead = entry("preview-ahead", "at 2026-12-20 09:00", &format!("{UTC}\ndone = \"at 2026-12-20 09:00\""));
    assert_eq!(Preview::of_entry(&ahead, &[], now()), Preview::Spent);
}

#[test]
fn a_recurring_entry_that_missed_its_time_says_so_and_goes_on_from_now() {
    // It last ran two days ago at nine. The 14th at nine was missed, and it is that one that is told: the 15th's, an hour ago, is the one the server makes up, once, for both.
    // What is armed after it is found from now.
    let daily = entry("preview-late", "daily 09:00", UTC);
    match Preview::of_entry(&daily, &[run("preview-late", "schedule", utc(2026, 12, 13, 9, 0))], now()) {
        Preview::Missed { zone, due, times } => {
            assert_eq!(zone.name(), "UTC");
            assert_eq!(due, utc(2026, 12, 14, 9, 0));
            assert_eq!(times, [utc(2026, 12, 16, 9, 0), utc(2026, 12, 17, 9, 0), utc(2026, 12, 18, 9, 0)]);
        }
        other => panic!("{other:?}"),
    }
    // An `every` is due a length after its last run, and goes on a length from now: a long sleep is one run.
    let every = entry("preview-late-every", "every 1h", UTC);
    match Preview::of_entry(&every, &[run("preview-late-every", "schedule", now() - 5400)], now()) {
        Preview::Missed { due, times, .. } => {
            assert_eq!(due, now() - 1800);
            assert_eq!(times, [now() + 3600, now() + 7200, now() + 10800]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_entry_that_was_switched_on_again_is_told_from_when_it_was_armed_and_not_as_missed() {
    let every = entry("preview-armed", "every 1h", UTC);
    let history = [run("preview-armed", "schedule", now() - 2 * DAY)];
    assert!(matches!(Preview::of_entry(&every, &history, now()), Preview::Missed { .. }));
    assert_eq!(armed_at("preview-armed"), None, "telling does not arm anything");
    // It was armed half a minute ago, as the scheduler does when an entry is switched on: the list says the same.
    note_armed("preview-armed", now() - 30);
    assert_eq!(told(&every, &history, now()), [now() + 3570, now() + 7170, now() + 10770]);
    assert_eq!(crate::schedule_cmd::next_due(&every, &history, now()), Some(now() + 3570));
    lock(armed_map()).remove("preview-armed");
}

#[test]
fn an_entry_that_is_off_is_paused_whatever_its_time_is() {
    let whens = [
        "daily 09:00",
        "every 6h",
        "at 2026-12-15 08:00",
        "at 2026-12-20 09:00",
        r#"on file_changed "src/**/*.rs" debounce 30s"#,
    ];
    for (row, when) in whens.into_iter().enumerate() {
        let off = entry(&format!("preview-off-{row}"), when, &format!("{UTC}\nenabled = false"));
        assert_eq!(Preview::of_entry(&off, &[], now()), Preview::Paused, "{when}");
    }
    // The switch is the first word, also over a time that cannot be read.
    let unread = ScheduleConfig { when: "sometimes".to_string(), ..entry("preview-off-unread", "daily 09:00", "enabled = false") };
    assert_eq!(Preview::of_entry(&unread, &[], now()), Preview::Paused);
}

#[test]
fn an_event_has_no_time_and_a_zone_does_not_matter_to_it() {
    let events = [
        r#"on file_changed "src/**/*.rs" debounce 30s"#,
        r#"on agent_done "review/builder""#,
        r#"on agent_failed "review/builder""#,
        "on github pr_opened",
    ];
    for (row, when) in events.into_iter().enumerate() {
        let event = entry(&format!("preview-event-{row}"), when, "");
        assert_eq!(Preview::of_entry(&event, &[], now()), Preview::Event, "{when}");
        let away = ScheduleConfig { tz: Some("Nowhere/Land".to_string()), ..event };
        assert_eq!(Preview::of_entry(&away, &[], now()), Preview::Event, "{when} on a zone that is none");
    }
}

#[test]
fn a_time_or_a_zone_that_cannot_be_read_is_told_as_wrong_with_the_readers_own_reason() {
    let base = entry("preview-wrong", "daily 09:00", UTC);
    // A time that no kind of time starts, an hour that is not one, a length of nothing, and a day that no month has.
    for when in ["sometimes", "daily 25:00", "every 0m", "0 0 31 2 *", "on agent_done builder"] {
        let schedule = ScheduleConfig { when: when.to_string(), ..base.clone() };
        let error = Spec::parse(when).unwrap_err();
        assert_eq!(Preview::of_entry(&schedule, &[], now()), Preview::Wrong(Wrong::When(error)), "{when}");
    }
    // A zone that no computer has, and a word that is no zone's name.
    for tz in ["Nowhere/Land", "not a zone"] {
        let schedule = ScheduleConfig { tz: Some(tz.to_string()), ..base.clone() };
        let error = Zone::named(tz).unwrap_err();
        assert_eq!(Preview::of_entry(&schedule, &[], now()), Preview::Wrong(Wrong::Zone(error)), "{tz}");
    }
}

#[test]
fn never_more_than_three_times_each_after_now_and_in_order() {
    let whens = [
        "every 1m",
        "* * * * *",
        "daily 09:00",
        "weekdays 18:30",
        "weekly sun 00:00",
        "0 0 29 2 *",
        "@yearly",
        "at 2026-12-20 09:00",
    ];
    for (row, when) in whens.into_iter().enumerate() {
        let times = told(&entry(&format!("preview-bound-{row}"), when, UTC), &[], now());
        // A moment has one time; every other has more than three.
        assert_eq!(times.len(), if when.starts_with("at ") { 1 } else { 3 }, "{when}: {times:?}");
        assert!(times[0] > now() && times.windows(2).all(|pair| pair[0] < pair[1]), "{when}: {times:?}");
    }
}

#[test]
fn the_times_of_words_that_are_typed_are_the_times_of_the_entry_that_they_are_saved_as() {
    let _in_new_york = local_in_test(new_york());
    // The form asks `Spec::parse_as_of` and `schedule::upcoming` for words that are not saved yet; the entry that they become is told the same, with nothing run before it.
    let table: [(&str, Option<&str>, Unix); 6] = [
        ("daily 02:30", None, est(3, 7, 12, 0)),
        ("daily 01:30", None, edt(10, 31, 12, 0)),
        ("0 * * * *", None, est(3, 8, 0, 30)),
        ("weekdays 09:00", Some("+03:00"), now()),
        ("every 6h", Some("UTC"), now()),
        ("at 2026-12-20 09:00", Some("UTC"), now()),
    ];
    for (row, (when, tz, now)) in table.into_iter().enumerate() {
        let schedule = entry(&format!("preview-typed-{row}"), when, &tz.map_or(String::new(), |tz| format!("tz = \"{tz}\"")));
        let zone = schedule.zone().unwrap();
        let spec = Spec::parse_as_of(when, now, &zone).unwrap();
        assert_eq!(told(&schedule, &[], now), schedule::upcoming(&spec, now, &zone, 3), "{when}");
    }
}
