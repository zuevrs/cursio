//! The times that `Preview` tells for an entry are the times that `Engine` arms it for: the first when the engine starts, and each next one as the one before it begins. A time that was missed is made
//! up once and what is armed after it is found from now, a moment is armed once and spent when it has begun, and an entry that is off or waits for an event is armed for no time of a day.

use super::preview::{MOST, Preview};
use super::*;
use crate::zone::{DAY, days_from_civil, local_in_test};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The clock of these tests: ten in the morning of a Tuesday, in UTC.
fn now() -> Unix {
    utc(2026, 12, 15, 10, 0)
}

/// The line of an entry that puts its times on UTC.
const UTC: &str = "tz = \"UTC\"";

/// A host with nothing to start: these tests look at when things are due, not at what a run does.
#[derive(Default)]
struct Idle;

impl Host for Idle {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| Look::Done).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        Ok(vec![Seat { pane: 100 + 10 * job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, _: &[Seat]) {}

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }
}

/// An engine that holds one entry and `history`, started at `now`. The name is the entry's own to each test: the table of when schedules were armed is shared by the tests of a run.
fn engine(name: &str, when: &str, more: &str, history: Vec<Run>, now: Unix) -> Engine {
    let text = format!("[[schedule]]\nname = \"{name}\"\nwhen = '{when}'\ncommand = \"./run.sh\"\nproject = \"/tmp\"\n{more}\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new(), "{when}");
    Engine::new(config, history, now).0
}

/// What `Preview` tells for the one entry of the engine, with the history that the engine has.
fn told(engine: &Engine, now: Unix) -> Preview {
    Preview::of_entry(&engine.config.schedules.list[0], engine.runs(), now)
}

/// A run of `schedule` that began at `started`, for the reason `why`.
fn run(schedule: &str, why: &str, started: Unix) -> Run {
    Run { id: 1, schedule: schedule.to_string(), started, finished: Some(started + 60), status: Status::Done, why: why.to_string(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }
}

#[test]
fn each_time_that_is_told_is_the_time_the_engine_arms_when_the_one_before_it_has_begun() {
    let _in_new_york = local_in_test(Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap());
    let est = |month: i64, day: i64, hour: i64, minute: i64| utc(2026, month, day, hour + 5, minute);
    let edt = |month: i64, day: i64, hour: i64, minute: i64| utc(2026, month, day, hour + 4, minute);
    // (when, the line that names its zone or none, now): both nights that the clocks change, an hourly entry through each, a fixed offset, a weekend, an every.
    let table = [
        ("daily 02:30", "", est(3, 7, 12, 0)),
        ("daily 01:30", "", edt(10, 31, 12, 0)),
        ("0 * * * *", "", est(3, 8, 0, 30)),
        ("0 * * * *", "", edt(11, 1, 0, 30)),
        ("daily 09:00", "tz = \"+03:00\"", now()),
        ("weekdays 09:00", UTC, utc(2026, 12, 18, 10, 0)),
        ("every 6h", UTC, now()),
    ];
    for (row, (when, more, now)) in table.into_iter().enumerate() {
        let mut host = Idle;
        let mut armed = engine(&format!("parity-{row}"), when, more, Vec::new(), now);
        let Preview::Runs { times, .. } = told(&armed, now) else {
            panic!("{when} was to run");
        };
        assert_eq!(times.len(), MOST, "{when}");
        assert_eq!(armed.slots[0].due, Some(times[0]), "{when}: the first is the time that is armed");
        for pair in times.windows(2) {
            armed.step(pair[0], &mut host);
            assert_eq!(armed.slots[0].due, Some(pair[1]), "{when}: what is armed when the run at {} has begun", pair[0]);
        }
    }
}

#[test]
fn a_missed_time_is_the_one_the_engine_makes_up_and_what_comes_is_armed_from_now() {
    // It last ran two days ago: the 14th at nine was missed, and so was the 15th's an hour ago.
    let history = vec![run("parity-missed", "schedule", utc(2026, 12, 13, 9, 0))];
    let mut armed = engine("parity-missed", "daily 09:00", UTC, history, now());
    let Preview::Missed { due, times, .. } = told(&armed, now()) else {
        panic!("it was to be missed");
    };
    assert_eq!(armed.slots[0].due, Some(due), "the engine holds the first time that was missed");
    armed.step(now(), &mut Idle);
    // One run is made up for both nights, and what is armed after it is what was told.
    let made_up = armed.runs().iter().filter(|run| run.why == "catch-up").count();
    assert_eq!((armed.runs().len(), made_up), (2, 1));
    assert_eq!(armed.slots[0].due, Some(times[0]));
    match told(&armed, now()) {
        Preview::Runs { times: after, .. } => assert_eq!(after, times),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_moment_is_armed_once_and_is_spent_when_it_has_begun() {
    let moment = utc(2026, 12, 15, 12, 0);
    let mut armed = engine("parity-moment", "at 2026-12-15 12:00", UTC, Vec::new(), now());
    assert_eq!(told(&armed, now()), Preview::Runs { zone: Zone::utc(), times: vec![moment] });
    assert_eq!(armed.slots[0].due, Some(moment));
    armed.step(moment, &mut Idle);
    assert_eq!(armed.slots[0].due, None, "a moment has no time after it");
    assert_eq!(armed.runs().len(), 1);
    assert_eq!(told(&armed, moment), Preview::Spent);
}

#[test]
fn an_entry_that_is_off_or_waits_for_an_event_is_armed_for_no_run_at_a_time() {
    // Off: its time comes and goes, and nothing starts.
    let mut off = engine("parity-off", "daily 09:00", &format!("{UTC}\nenabled = false"), Vec::new(), now());
    assert_eq!(told(&off, now()), Preview::Paused);
    off.step(utc(2026, 12, 16, 9, 0), &mut Idle);
    assert!(off.runs().is_empty());
    assert_eq!(told(&off, utc(2026, 12, 16, 9, 1)), Preview::Paused);
    // An event has no time to arm.
    let event = engine("parity-event", r#"on file_changed "src/**/*.rs" debounce 30s"#, UTC, Vec::new(), now());
    assert_eq!(told(&event, now()), Preview::Event);
    assert_eq!(event.slots[0].due, None);
}
