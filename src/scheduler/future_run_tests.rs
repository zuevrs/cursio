//! A run in the history that is dated after the clock (the clock was ahead when it began and has been put right since) is not the last run that a schedule goes on from: a server that
//! starts again arms the schedule from now, as it does one that never ran, and the list that says when it is next due says the same.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The clock of these tests: ten in the morning.
fn now() -> Unix {
    utc(2026, 12, 15, 10, 0)
}

fn config(when: &str) -> Config {
    let text = format!("[[schedule]]\nname = \"future-run\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"./run.sh\"\nproject = \"/tmp\"\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    config
}

/// A run of `schedule` that began `from_now` seconds from now, for the reason `why`.
fn run(id: u64, schedule: &str, why: &str, from_now: i64) -> Run {
    let started = now() + from_now;
    Run { id, schedule: schedule.to_string(), started, finished: Some(started + 60), status: Status::Done, why: why.to_string(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

#[test]
fn the_last_run_is_the_latest_that_has_begun_and_a_date_that_has_not_come_is_now() {
    let table: [(Vec<Run>, Option<i64>); 9] = [
        (vec![], None),
        (vec![run(1, "future-run", "schedule", -3 * DAY)], Some(-3 * DAY)),
        (vec![run(1, "future-run", "schedule", -3 * DAY), run(2, "future-run", "catch-up", -DAY)], Some(-DAY)),
        (vec![run(1, "future-run", "schedule", 60)], Some(0)),
        (vec![run(1, "future-run", "schedule", 40 * DAY)], Some(0)),
        (vec![run(1, "future-run", "schedule", -DAY), run(2, "future-run", "schedule", 40 * DAY)], Some(0)),
        (vec![run(1, "future-run", "schedule", 0)], Some(0)),
        // A run that a person asked for, and a run of another schedule, are no run on the time of this one.
        (vec![run(1, "future-run", "manual", -3600), run(2, "other", "schedule", -3600)], None),
        (vec![run(1, "future-run", "manual", 3600), run(2, "future-run", "schedule", -7200)], Some(-7200)),
    ];
    for (row, (runs, last)) in table.iter().enumerate() {
        assert_eq!(last_began(runs, "future-run", now()), last.map(|secs| now() + secs), "row {row}");
    }
}

#[test]
fn a_schedule_that_starts_again_after_a_run_dated_ahead_of_the_clock_is_armed_from_now() {
    // (when it runs, the date of the one run in the history as seconds from now, when the schedule is due next)
    let table = [
        ("daily 09:00", 48 * DAY, utc(2026, 12, 16, 9, 0)),
        ("daily 09:00", 60, utc(2026, 12, 16, 9, 0)),
        ("every 6h", 10 * DAY, now() + 6 * 3600),
        // A run that is behind the clock goes on as it did: what was due since is found, and is made up when the first step comes.
        ("daily 09:00", -DAY, utc(2026, 12, 15, 9, 0)),
        ("every 6h", -3 * 3600, now() + 3 * 3600),
    ];
    for (when, from_now, due) in table {
        let config = config(when);
        let history = vec![run(1, "future-run", "schedule", from_now)];
        let (engine, _) = Engine::new(config, history, now());
        assert_eq!(engine.slots[0].due, Some(due), "{when} after a run at {from_now}");
        assert_eq!(crate::schedule_cmd::next_due(&engine.config.schedules.list[0], engine.runs(), now()), Some(due), "{when} as the list says it, after a run at {from_now}");
    }
}
