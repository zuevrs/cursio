//! Two Automations that each wait for the other's agent to finish a turn start each other for ever, and a loop that nothing stops is a bill that nobody asked for: one Automation starts at most
//! `CHAIN_CAP` times inside one chain of them, counted from the pane that began the chain, and the start that is refused is told in the history as skipped. A chain of different Automations is
//! not cut, and a pane of the person's own begins a chain of its own every time it finishes a turn. The host is a stand-in whose seats are over as soon as they are looked at and whose turns
//! the test tells; no real agent.

use super::*;

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

/// A host whose seats are over the next time they are looked at (while `working` is not set), and whose finished turns are what a test puts in `turned`.
#[derive(Default)]
struct Turns {
    started: Vec<Job>,
    turned: Vec<String>,
    working: bool,
}

impl Host for Turns {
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

/// An Automation that starts when the agent in a seat called `{after}/run` finishes a turn (a run of an Automation called `after` counts as that rig).
fn follows(name: &str, after: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"on agent_done \\\"{after}/run\\\"\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n")
}

fn engine(text: &str) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), T0).0
}

/// Lets the agent in `pane` finish a turn, and follows what that starts: the agent of each run that begins finishes a turn in its turn, until nothing more begins. Then one more step, so that
/// the runs are looked at and are over. The time it ends at is what comes back.
fn chain_from(engine: &mut Engine, host: &mut Turns, mut now: Unix, pane: &str) -> Unix {
    host.turned = vec![pane.to_string()];
    for _ in 0..200 {
        let before = host.started.len();
        engine.step(now, host);
        now += 3;
        match host.started.get(before..).and_then(<[Job]>::last) {
            Some(job) => host.turned = vec![job.name.clone()],
            None => break,
        }
    }
    engine.step(now, host);
    now + 3
}

fn skipped(engine: &Engine) -> Vec<Run> {
    engine.runs().iter().filter(|run| run.status == Status::Skipped).cloned().collect()
}

#[test]
fn two_automations_that_start_each_other_stop_after_three_runs_each() {
    let mut engine = engine(&format!("{}{}", follows("ping", "pong", ""), follows("pong", "ping", "")));
    let mut host = Turns::default();
    // A pane of the person's own, called `pong`, finishes a turn: `ping` waits for that, `pong` for the runs of `ping`, and so on.
    chain_from(&mut engine, &mut host, T0 + 10, "pong/run");
    let order: Vec<&str> = host.started.iter().map(|job| job.name.as_str()).collect();
    assert_eq!(order, ["ping-1/run", "pong-2/run", "ping-3/run", "pong-4/run", "ping-5/run", "pong-6/run"], "three runs of each, one after the other, and then no more");
    let refused = skipped(&engine);
    assert_eq!(refused.len(), 1, "the start that was refused is in the history once: {refused:?}");
    assert_eq!((refused[0].schedule.as_str(), refused[0].why.as_str()), ("ping", "agent_done"));
    assert!(refused[0].note.as_deref().is_some_and(|note| note.contains("3 times")), "{:?}", refused[0].note);
    assert!(engine.runs().iter().filter(|run| run.status != Status::Skipped).all(|run| run.status == Status::Done), "every run that was made is over");
}

#[test]
fn a_chain_of_different_automations_is_not_cut_and_a_pane_that_is_no_run_begins_a_new_chain_with_each_turn() {
    let text = [follows("one", "src", ""), follows("two", "one", ""), follows("three", "two", ""), follows("four", "three", "")].concat();
    let mut engine = engine(&text);
    let mut host = Turns::default();
    let mut now = T0 + 10;
    for _ in 0..5 {
        now = chain_from(&mut engine, &mut host, now, "src/run");
    }
    assert!(skipped(&engine).is_empty(), "{:?}", skipped(&engine));
    assert_eq!(host.started.len(), 20, "four runs for each of the five turns, the fourth of them as well as the first");
}

#[test]
fn an_automation_that_waits_for_the_run_before_it_keeps_its_chain() {
    // `ping` queues its start while its run goes on: the run that begins later is still in the chain that asked for it, so the loop is cut where it is cut without a queue.
    let text = format!("{}{}", follows("ping", "pong", "on_overlap = \"queue\""), follows("pong", "ping", ""));
    let mut engine = engine(&text);
    let mut host = Turns { working: true, ..Turns::default() };
    host.turned = vec!["pong/run".into()];
    engine.step(T0 + 10, &mut host);
    host.turned = vec!["ping-1/run".into()];
    engine.step(T0 + 13, &mut host);
    host.turned = vec!["pong-2/run".into()];
    engine.step(T0 + 16, &mut host);
    assert_eq!(host.started.len(), 2, "the second start of `ping` waits for its first run, which goes on");
    // The runs end, and the one that waited begins: it is in the chain that asked for it.
    host.working = false;
    engine.step(T0 + 19, &mut host);
    assert_eq!(host.started.len(), 3);
    chain_from(&mut engine, &mut host, T0 + 22, "ping-3/run");
    let order: Vec<&str> = host.started.iter().map(|job| job.name.as_str()).collect();
    assert_eq!(order, ["ping-1/run", "pong-2/run", "ping-3/run", "pong-4/run", "ping-5/run", "pong-6/run"]);
    assert_eq!(skipped(&engine).len(), 1);
}
