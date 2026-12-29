//! An Automation that names no zone keeps the time of the computer's, and a computer that is taken to another zone moves it: the next time of the Automation is found again in the zone the computer has now,
//! within `ZONE_EVERY` of the change. An Automation that names its zone, and one whose time is no time of a day, are where they were.

use super::*;
use crate::zone::{DAY, days_from_civil, local_in_test};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The clock of these tests: ten in the morning in UTC, which is one in the afternoon in Moscow and five in the morning in New York.
fn now() -> Unix {
    utc(2026, 12, 15, 10, 0)
}

fn moscow() -> Zone {
    Zone::fixed("Moscow", 3 * 3600)
}

fn new_york() -> Zone {
    Zone::fixed("New York", -5 * 3600)
}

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

/// An entry that is on the clock of `zone` when it names one, and on the computer's when it does not.
fn engine(when: &str, zone: Option<&str>) -> Engine {
    let tz = zone.map_or(String::new(), |zone| format!("tz = \"{zone}\"\n"));
    let text = format!("[[schedule]]\nname = \"trip\"\nwhen = \"{when}\"\n{tz}command = \"./trip.sh\"\nproject = \"/tmp\"\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), now()).0
}

#[test]
fn an_automation_with_no_zone_is_due_at_the_time_of_the_zone_the_computer_is_taken_to() {
    let _in_moscow = local_in_test(moscow());
    let mut host = Idle;
    let mut engine = engine("daily 09:00", None);
    assert_eq!(engine.slots[0].due, Some(utc(2026, 12, 16, 6, 0)), "nine in the morning in Moscow");
    let _in_new_york = local_in_test(new_york());
    // Not looked at again before `ZONE_EVERY`, and then it is.
    engine.step(now() + ZONE_EVERY - 1, &mut host);
    assert_eq!(engine.slots[0].due, Some(utc(2026, 12, 16, 6, 0)));
    engine.step(now() + ZONE_EVERY, &mut host);
    assert_eq!(engine.slots[0].due, Some(utc(2026, 12, 15, 14, 0)), "nine in the morning in New York, which is still to come today: it is five there");
    // And it stays there while the zone does.
    engine.step(now() + 5 * ZONE_EVERY, &mut host);
    assert_eq!(engine.slots[0].due, Some(utc(2026, 12, 15, 14, 0)));
}

#[test]
fn an_automation_that_names_its_zone_or_has_no_time_of_a_day_is_where_it_was_when_the_computer_changes_zone() {
    let _in_moscow = local_in_test(moscow());
    let mut host = Idle;
    let mut named = engine("daily 09:00", Some("UTC"));
    let mut every = engine("every 6h", None);
    let (named_due, every_due) = (named.slots[0].due, every.slots[0].due);
    assert_eq!((named_due, every_due), (Some(utc(2026, 12, 16, 9, 0)), Some(now() + 6 * 3600)));
    let _in_new_york = local_in_test(new_york());
    for engine in [&mut named, &mut every] {
        engine.step(now() + ZONE_EVERY, &mut host);
    }
    assert_eq!((named.slots[0].due, every.slots[0].due), (named_due, every_due));
}

#[test]
fn a_moment_with_no_zone_follows_the_computer_and_one_that_is_behind_in_the_new_zone_is_made_up() {
    let _in_new_york = local_in_test(new_york());
    let mut host = Idle;
    // Nine in the morning of the 15th in New York is 14:00 UTC: ahead of the clock of the test, which is 10:00 UTC.
    let mut engine = engine("at 2026-12-15 09:00", None);
    assert_eq!(engine.slots[0].due, Some(utc(2026, 12, 15, 14, 0)));
    // The computer is taken to Moscow, where that moment was at 06:00 UTC, four hours ago: it is not lost, and it begins at the next step as a run that is made up.
    let _in_moscow = local_in_test(moscow());
    engine.step(now() + ZONE_EVERY, &mut host);
    assert_eq!(engine.runs().len(), 1);
    assert_eq!(engine.runs()[0].why, "catch-up");
}
