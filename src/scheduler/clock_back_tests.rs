//! A clock that is found more than `JUMP_BACK` before where it stood at the last step (it ran fast and was corrected, or a wake-up put it back) arms every schedule again from where it is.
//! A moment (`at 2026-11-06 09:00`) that has run must not come back with it: `next_after` of a moment is the moment itself while the clock is before it, so the clock that goes back across
//! a moment that was used would start it a second time. A moment that has not run is still ahead after it. The host is a stand-in whose seats are over as soon as they are looked at,
//! except where a test needs a run that goes on (`Hung`): the correction takes its start back with the clock, to before its moment, so the history alone is no word on whose run it was.

use super::put_back_tests::Hung;
use super::*;
use crate::zone::{DAY, days_from_civil, local_in_test};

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

#[test]
fn a_moment_whose_run_goes_on_is_not_made_again_by_two_corrections_in_a_row() {
    // The seats work for ever, so the run is going at each correction, and each one takes its start back with the clock: after the first it began ten minutes before the moment, after the second half an hour.
    let mut host = Hung::default();
    let mut engine = engine(&entry(WHEN, "max_minutes = 600"), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    assert_eq!(engine.runs().len(), 1, "the moment ran at 09:00:05");
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    for back in [moment() - 600, moment() - 1800] {
        engine.step(back, &mut host);
        assert_eq!(engine.slots[0].due, None, "a moment that has run is not armed again by the clock at {back}");
    }
    assert!(engine.runs()[0].started < moment(), "the run began before its moment, by the clock that was put right: the history alone cannot say whose run it is");
    engine.step(moment() + 60, &mut host);
    assert_eq!(engine.runs().len(), 1, "the moment runs once: {:?}", engine.runs());
    assert!(engine.take_finished().is_empty(), "and is told done once");
    assert_eq!(engine.wanted(), 1, "only the run that goes on keeps the server up");
}

#[test]
fn a_moment_that_a_start_made_up_is_not_made_again_by_a_correction_either() {
    let mut host = Brief::default();
    // The server comes up three hours after the moment, so the run is a catch-up. It has not been looked at when the clock, which was ahead, is put right to before the moment.
    let mut engine = engine(&entry(WHEN, ""), moment() + 3 * 3600);
    engine.step(moment() + 3 * 3600, &mut host);
    assert_eq!(engine.runs()[0].why, "catch-up");
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    engine.step(moment() - 1800, &mut host);
    assert_eq!(engine.slots[0].due, None, "a moment that was made up is not armed again");
    engine.step(moment() + 60, &mut host);
    assert_eq!(host.started.len(), 1, "the moment runs once");
    assert_eq!(engine.runs().len(), 1, "{:?}", engine.runs());
    assert!(engine.take_finished().is_empty());
}

#[test]
fn a_config_that_is_read_again_after_a_correction_arms_a_moment_that_is_changed_and_not_the_one_that_ran() {
    let mut host = Brief::default();
    let mut engine = engine(&entry(WHEN, ""), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    engine.step(moment() - 600, &mut host);
    assert_eq!(engine.slots[0].due, None);
    // The thread reads the config again, with the key that it wrote when the moment came and without it (a write that failed): it is the entry that ran, and it stays so.
    for more in [format!("done = \"{WHEN}\""), String::new()] {
        engine.reload(Config::parse(&entry(WHEN, &more)).unwrap(), moment() - 590);
        assert_eq!(engine.slots[0].due, None, "the entry that ran is not armed as a new one by `{more}`");
    }
    // A moment that the person moves to a later time is another moment: it is armed for its own time, and runs there once.
    let later = "at 2026-11-06 09:30";
    engine.reload(Config::parse(&entry(later, "")).unwrap(), moment() - 580);
    assert_eq!(engine.slots[0].due, Some(moment() + 1800));
    engine.step(moment() + 1805, &mut host);
    assert_eq!(host.started.len(), 2, "the new moment runs, and the one before it did not come again");
    assert_eq!(engine.take_finished(), [("deploy".to_string(), later.to_string())]);
}

#[test]
fn a_start_after_a_correction_does_not_make_a_moment_again_that_the_key_says_ran() {
    let mut host = Hung::default();
    let mut first = engine(&entry(WHEN, "max_minutes = 600"), moment() - 3600);
    first.step(moment() + 5, &mut host);
    first.step(moment() - 600, &mut host);
    // What the first server left: the run, with its start taken back with the clock to before the moment, and the config that the thread wrote the key into when the moment came.
    let history = first.runs().to_vec();
    assert!(history[0].started < moment());
    let config = Config::parse(&entry(WHEN, &format!("done = \"{WHEN}\""))).unwrap();
    let (mut restarted, recovered) = Engine::new(config, history, moment() - 500);
    assert_eq!(recovered.len(), 1, "the run that was going when the server stopped is told failed");
    assert_eq!(restarted.slots[0].due, None, "the key says that it ran");
    let mut again = Brief::default();
    restarted.step(moment() + 60, &mut again);
    assert!(again.started.is_empty(), "nothing is started");
    assert!(restarted.take_finished().is_empty());
    assert_eq!(restarted.wanted(), 0, "and it keeps nobody up");
}

#[test]
fn a_run_by_hand_that_goes_on_does_not_use_up_the_moment_when_the_clock_is_put_back() {
    let mut host = Brief::default();
    let mut engine = engine(&entry(WHEN, ""), moment() - 3600);
    engine.step(moment() - 1800, &mut host);
    assert_eq!(engine.run_now("deploy", moment() - 1800, &mut host).unwrap().why, "manual");
    // The run by hand has not been looked at when the clock is put back by ten minutes: its start goes back with it, and it was no run of the moment either way.
    engine.step(moment() - 2400, &mut host);
    assert_eq!(engine.slots[0].due, Some(moment()), "a moment that has not run is still to come");
    engine.step(moment() + 5, &mut host);
    assert_eq!(host.started.len(), 2, "the moment runs once, after the run by hand");
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
}

#[test]
fn a_correction_arms_the_entries_that_repeat_and_not_the_moment_that_ran_beside_them() {
    let mut host = Brief::default();
    let hourly = "[[schedule]]\nname = \"hourly\"\nwhen = \"every 1h\"\ntz = \"UTC\"\ncommand = \"./hourly.sh\"\nproject = \"/tmp\"\n";
    let mut engine = engine(&format!("{}{hourly}", entry(WHEN, "")), moment() - 3600);
    engine.step(moment() + 5, &mut host);
    assert_eq!(host.started.len(), 2, "the moment and the hour came together");
    assert_eq!(engine.slots[1].due, Some(moment() + 5 + 3600));
    engine.step(moment() - 600, &mut host);
    assert_eq!(engine.slots[0].due, None, "the moment ran");
    assert_eq!(engine.slots[1].due, Some(moment() - 600 + 3600), "the hour is counted again from the clock that was put right");
}

#[test]
fn a_moment_that_ran_is_not_made_again_by_the_zone_that_the_computer_is_taken_to() {
    // The entry names no zone, so its moment is on the clock of the computer: 09:00 in New York is 14:00 in UTC, and 09:00 in Los Angeles is 17:00.
    let _in_new_york = local_in_test(Zone::fixed("New York", -5 * 3600));
    let text = format!("[[schedule]]\nname = \"deploy\"\nwhen = \"{WHEN}\"\ncommand = \"./deploy.sh\"\nproject = \"/tmp\"\n");
    let (in_new_york, in_los_angeles) = (moment() + 5 * 3600, moment() + 8 * 3600);
    let mut host = Brief::default();
    let mut engine = Engine::new(Config::parse(&text).unwrap(), Vec::new(), in_new_york - 3600).0;
    assert_eq!(engine.slots[0].due, Some(in_new_york));
    engine.step(in_new_york + 5, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(engine.take_finished(), [("deploy".to_string(), WHEN.to_string())]);
    // The computer is taken to Los Angeles: the times of the entries that name no zone are found again there, and a moment that ran is not one that is still to come.
    let _in_los_angeles = local_in_test(Zone::fixed("Los Angeles", -8 * 3600));
    engine.step(in_new_york + 5 + ZONE_EVERY, &mut host);
    assert_eq!(engine.slots[0].due, None, "a moment that ran is not armed again for its hour in the new zone");
    engine.step(in_los_angeles + 5, &mut host);
    assert_eq!(host.started.len(), 1, "the moment runs once");
    assert!(engine.take_finished().is_empty());
}
