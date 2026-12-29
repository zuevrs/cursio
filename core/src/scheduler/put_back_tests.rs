//! A clock that is put back while a run goes on takes the run's times back with it: the run is as old as it was at the last step, and goes on from there, so that its time-out comes after the time that it is given,
//! and the host is never told that the run began in the future.

use super::*;

/// A host whose seats work for ever, that remembers the ages it was asked about and the panes it was told to end.
#[derive(Default)]
pub(super) struct Hung {
    pub(super) ages: Vec<i64>,
    pub(super) closed: Vec<u32>,
}

impl Host for Hung {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], age: i64) -> Vec<Look> {
        self.ages.push(age);
        seats.iter().map(|_| Look::Working).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        Ok(vec![Seat { pane: 100 + 10 * job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, seats: &[Seat]) {
        self.closed.extend(seats.iter().map(|seat| seat.pane));
    }

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }
}

/// The time the schedule of these tests begins its run at.
pub(super) const BEGUN: Unix = 1_760_000_000 + 100 * 3600;

pub(super) fn engine() -> Engine {
    let text = "[[schedule]]\nname = \"slow\"\nwhen = \"every 100h\"\ntz = \"UTC\"\ncommand = \"./slow.sh\"\nproject = \"/tmp\"\nmax_minutes = 10\n";
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), 1_760_000_000).0
}

#[test]
fn a_run_that_goes_on_when_the_clock_is_put_back_keeps_its_age_and_its_time_out() {
    let mut host = Hung::default();
    let mut engine = engine();
    engine.step(BEGUN, &mut host);
    assert_eq!(engine.runs().len(), 1, "the run begins when it is due");
    // Six minutes in, the clock is put back by an hour. The run is six minutes old by the clock that is right now, as it was a step before.
    engine.step(BEGUN + 6 * 60, &mut host);
    let back = BEGUN + 6 * 60 - 3600;
    engine.step(back, &mut host);
    assert_eq!(engine.runs()[0].started, BEGUN - 3600, "the run began an hour back with the clock");
    assert_eq!(host.ages.last(), Some(&(6 * 60)));
    assert!(host.ages.iter().all(|age| *age >= 0), "no seat is asked about a run that began in the future: {:?}", host.ages);
    // It is timed out when it has gone on for the ten minutes that it is given, and its panes are ended at twice that.
    engine.step(back + 3 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::Running);
    engine.step(back + 4 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::TimedOut);
    engine.step(back + 13 * 60, &mut host);
    assert!(host.closed.is_empty());
    engine.step(back + 14 * 60, &mut host);
    assert_eq!(host.closed, [100 + 10]);
}

#[test]
fn a_run_that_goes_on_is_told_as_changed_when_the_clock_puts_its_start_back() {
    let mut host = Hung::default();
    let mut engine = engine();
    engine.step(BEGUN, &mut host);
    engine.step(BEGUN + 2, &mut host);
    engine.take_changed();
    engine.step(BEGUN + 4 - 3600, &mut host);
    let changed = engine.take_changed();
    assert_eq!(changed.len(), 1, "the history is written again with the date that the run has now");
    assert_eq!(changed[0].started, BEGUN - 3600 + 2);
}

#[test]
fn a_run_that_is_over_keeps_the_time_it_was_given_when_the_clock_is_put_back() {
    let mut host = Hung::default();
    let mut engine = engine();
    engine.step(BEGUN, &mut host);
    engine.step(BEGUN + 4 * 60, &mut host);
    engine.step(BEGUN + 10 * 60, &mut host);
    assert_eq!(engine.runs()[0].status, Status::TimedOut);
    let (started, finished) = (engine.runs()[0].started, engine.runs()[0].finished);
    engine.step(BEGUN + 10 * 60 - 7200, &mut host);
    assert_eq!((engine.runs()[0].started, engine.runs()[0].finished), (started, finished));
}
