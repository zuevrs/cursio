//! A clock that is found more than `JUMP_BACK` before where it stood at the last step (it ran fast and was corrected, or a wake-up put it back) arms every schedule again from where it is.
//! A moment (`at 2026-11-06 09:00`) that has run must not come back with it: `next_after` of a moment is the moment itself while the clock is before it, so the clock that goes back across
//! a moment that was used would start it a second time. A moment that has not run is still ahead after it. The host is a stand-in whose seats are over as soon as they are looked at.

use super::*;
use crate::zone::{DAY, days_from_civil};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> Unix {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The time the moments of these tests are at.
fn moment() -> Unix {
    utc(2026, 11, 6, 9, 0)
}

const WHEN: &str = "at 2026-11-06 09:00";

/// A host whose seats are up when they are begun and over the next time that they are looked at, so that a run is not still going when its moment is asked for again.
#[derive(Default)]
struct Brief {
    started: Vec<Job>,
}

impl Host for Brief {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| Look::Done).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        self.started.push(job.clone());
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

fn entry(when: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"deploy\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"./deploy.sh\"\nproject = \"/tmp\"\n{more}\n")
}

fn engine(text: &str, now: Unix) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), now).0
}

#[test]
fn a_moment_that_has_run_is_not_made_again_by_a_clock_that_is_put_back_before_it() {
    let mut host = Brief::default();
    let mut engine = engine(&entry(WHEN, ""), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    assert_eq!(host.started.len(), 1, "the moment ran at 09:00:05");
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    // The clock is put back to ten minutes before the moment: every schedule is armed again from there, and the moment, which was used, has nothing to come.
    engine.step(moment() - 600, &mut host);
    assert_eq!(engine.slots[0].due, None, "a moment that has run is not armed again");
    // A minute after the moment by the clock that was put right: nothing is started, and nothing is told done again.
    engine.step(moment() + 60, &mut host);
    assert_eq!(host.started.len(), 1, "the moment runs once");
    assert_eq!(engine.runs().len(), 1, "{:?}", engine.runs());
    assert!(engine.take_finished().is_empty());
    assert_eq!(engine.wanted(), 0, "and it keeps nobody up");
}

#[test]
fn a_moment_that_is_only_told_done_is_not_made_again_by_a_clock_that_is_put_back_before_it() {
    let mut host = Brief::default();
    // The key of the entry says that it ran, and the history has nothing of it (a write of the history failed, or it was cleared).
    let mut engine = engine(&entry(WHEN, &format!("done = \"{WHEN}\"")), moment() + 3600);
    assert_eq!(engine.slots[0].due, None);
    engine.step(moment() - 600, &mut host);
    assert_eq!(engine.slots[0].due, None, "an entry that is told done is not armed again");
    engine.step(moment() + 60, &mut host);
    assert!(host.started.is_empty() && engine.runs().is_empty(), "{:?}", engine.runs());
    assert!(engine.take_finished().is_empty());
}

#[test]
fn a_moment_that_has_not_run_is_ahead_again_when_the_clock_is_put_back() {
    let mut host = Brief::default();
    let mut engine = engine(&entry(WHEN, ""), moment() - 3600);
    engine.step(moment() - 1800, &mut host);
    // The clock is put back by half an hour, still before the moment.
    engine.step(moment() - 3600, &mut host);
    assert_eq!(engine.slots[0].due, Some(moment()), "a moment that has not run is still to come");
    assert_eq!(engine.wanted(), 1);
    engine.step(moment() + 5, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
}
