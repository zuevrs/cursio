//! The summary of a history (`runs::Summary`) tells why a run was not made from the sentence that the engine wrote into the line of it. So the engine is driven into three of its skips here, with a
//! stand-in for the host that starts nothing, and what it kept is counted: a sentence that is changed in the scheduler fails here, and not as a count that is quietly wrong in a window.

use super::*;
use crate::runs::summary::{Period, SkipReason, Summary};
use crate::zone::{DAY, days_from_civil};

/// The time the engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

/// A host whose seats go on working (`working`), or are over the next time they are looked at, and whose finished turns are what a test puts in `turned`.
#[derive(Default)]
struct Stand {
    working: bool,
    turned: Vec<String>,
    started: Vec<Job>,
}

impl Host for Stand {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| if self.working { Look::Working } else { Look::Done }).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        std::mem::take(&mut self.turned)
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

fn entry(name: &str, when: &str) -> String {
    let when = when.replace('\\', "\\\\").replace('"', "\\\"");
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n")
}

fn engine(text: &str, now: Unix) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), now).0
}

#[test]
fn a_run_that_found_the_run_before_it_going_is_counted_as_that() {
    let mut host = Stand { working: true, ..Stand::default() };
    let mut engine = engine(&entry("tests", "every 10m"), T0);
    for at in [T0 + 600, T0 + 1200, T0 + 1800] {
        engine.step(at, &mut host);
    }
    let counted = Summary::of(engine.runs(), "tests", Period::All, T0 + 1800);
    assert_eq!((counted.runs, counted.going), (1, 1));
    assert_eq!((counted.skipped.of(SkipReason::StillGoing), counted.skipped.all()), (2, 2), "{:?}", engine.runs());
}

#[test]
fn a_moment_that_came_while_the_server_was_off_is_counted_as_missed() {
    let moment = days_from_civil(2026, 11, 6) * DAY + 9 * 3600;
    let mut host = Stand::default();
    let mut engine = engine(&entry("deploy", "at 2026-11-06 09:00"), moment + 3 * DAY);
    engine.step(moment + 3 * DAY, &mut host);
    assert!(host.started.is_empty());
    let counted = Summary::of(engine.runs(), "deploy", Period::All, moment + 3 * DAY);
    assert_eq!((counted.skipped.of(SkipReason::Missed), counted.skipped.all(), counted.runs), (1, 1, 0), "{:?}", engine.runs());
}

#[test]
fn a_chain_that_stopped_is_counted_as_a_chain_and_the_runs_that_it_made_are_runs() {
    let follows = |name: &str, after: &str| entry(name, &format!("on agent_done \"{after}/run\""));
    let mut engine = engine(&format!("{}{}", follows("ping", "pong"), follows("pong", "ping")), T0);
    let mut host = Stand { turned: vec!["pong/run".to_string()], ..Stand::default() };
    let mut now = T0 + 10;
    // As each run begins, its agent finishes a turn, until the chain is cut; then one more step, so that the runs are looked at and are over.
    for _ in 0..200 {
        let before = host.started.len();
        engine.step(now, &mut host);
        now += 3;
        match host.started.get(before..).and_then(<[Job]>::last) {
            Some(job) => host.turned = vec![job.name.clone()],
            None => break,
        }
    }
    engine.step(now, &mut host);
    let (ping, pong) = (Summary::of(engine.runs(), "ping", Period::All, now), Summary::of(engine.runs(), "pong", Period::All, now));
    assert_eq!((ping.skipped.of(SkipReason::Chain), ping.skipped.all()), (1, 1), "{:?}", engine.runs());
    assert_eq!((ping.runs, pong.runs, pong.skipped.all()), (3, 3, 0));
    assert_eq!((ping.said, pong.said), (3, 3), "every run that was made is over");
}
