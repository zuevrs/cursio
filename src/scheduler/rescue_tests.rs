//! `on agent_failed "NAME/SEAT"`: a rescuer for a failed agent starts ONCE for each failure and is never a loop. The host is a stand-in whose seats are over as soon as they are looked at (while `working`
//! is not set) and whose failed seats and finished turns are what a test puts in it; no real agent. What a pane says of itself is read by `news_of`, which these tests give panes as the server
//! lists them.

use super::*;

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

#[derive(Default)]
struct Seats {
    started: Vec<Job>,
    turned: Vec<String>,
    failed: Vec<String>,
    working: bool,
    /// How many times the engine asked for the failures.
    asked: usize,
}

impl Host for Seats {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| if self.working { Look::Working } else { Look::Done }).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        std::mem::take(&mut self.turned)
    }

    fn failures(&mut self) -> Vec<String> {
        self.asked += 1;
        std::mem::take(&mut self.failed)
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

/// An Automation that starts when the agent in a seat called `{watches}` fails (a run of an Automation called as the first part counts as that rig).
fn rescuer(name: &str, watches: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"on agent_failed \\\"{watches}\\\"\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n")
}

fn engine(text: &str) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), T0).0
}

/// The agent in `pane` fails, and the engine looks at it once; the clock moves on.
fn fail(engine: &mut Engine, host: &mut Seats, now: &mut Unix, pane: &str) {
    host.failed = vec![pane.to_string()];
    engine.step(*now, host);
    *now += 3;
}

/// The engine looks once more, with nothing new said, so that the runs it started are looked at.
fn settle(engine: &mut Engine, host: &mut Seats, now: &mut Unix) {
    engine.step(*now, host);
    *now += 3;
}

fn skipped(engine: &Engine) -> Vec<Run> {
    engine.runs().iter().filter(|run| run.status == Status::Skipped).cloned().collect()
}

fn names(host: &Seats) -> Vec<&str> {
    host.started.iter().map(|job| job.name.as_str()).collect()
}

#[test]
fn a_failed_agent_starts_the_rescuer_that_waits_for_it_once_and_the_run_says_why() {
    let mut engine = engine(&rescuer("rescue", "work/builder", ""));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    fail(&mut engine, &mut host, &mut now, "work/builder");
    assert_eq!(names(&host), ["rescue-1/run"]);
    assert_eq!(engine.runs().last().map(|run| run.why.as_str()), Some("agent_failed"));
    for _ in 0..4 {
        settle(&mut engine, &mut host, &mut now);
    }
    assert_eq!(names(&host), ["rescue-1/run"], "nothing more failed, so nothing more starts");
    assert!(engine.runs().iter().all(|run| run.status == Status::Done), "the rescuer's run is over: {:?}", engine.runs());
}

#[test]
fn an_agent_that_nobody_waits_for_starts_nothing_and_a_name_is_read_as_a_seat_is() {
    let mut engine = engine(&rescuer("rescue", "work/builder", ""));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    for pane in ["work/other", "other/builder", "work/builder/extra", "builder", "work/builder2", ""] {
        fail(&mut engine, &mut host, &mut now, pane);
    }
    assert!(host.started.is_empty(), "none of those is the seat: {:?}", names(&host));
    fail(&mut engine, &mut host, &mut now, "WORK/Builder");
    assert_eq!(names(&host), ["rescue-1/run"], "the case of a name is not told apart");
    let mut engine = engine_of_off();
    let mut host = Seats::default();
    fail(&mut engine, &mut host, &mut now, "work/builder");
    assert!(host.started.is_empty(), "an Automation that is off starts nothing");
    assert_eq!(host.asked, 0, "and nothing is asked of the host for it");
}

fn engine_of_off() -> Engine {
    engine(&rescuer("rescue", "work/builder", "enabled = false"))
}

#[test]
fn a_seat_that_fails_again_before_it_finished_a_turn_gets_no_second_rescuer_and_the_history_says_so() {
    let mut engine = engine(&rescuer("rescue", "work/builder", ""));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    fail(&mut engine, &mut host, &mut now, "work/builder");
    settle(&mut engine, &mut host, &mut now);
    // The rescuer is over, and the worker fails again, in other letters and a minute later: a worker that is rescued and fails straight after is no loop.
    now += 60;
    fail(&mut engine, &mut host, &mut now, "Work/Builder");
    fail(&mut engine, &mut host, &mut now, "work/builder");
    assert_eq!(names(&host), ["rescue-1/run"], "one rescuer, however often it fails");
    let refused = skipped(&engine);
    assert_eq!(refused.len(), 2, "each start that was refused is in the history: {refused:?}");
    assert!(refused.iter().all(|run| run.schedule == "rescue" && run.why == "agent_failed"));
    assert!(refused[0].note.as_deref().is_some_and(|note| note.contains("failed again before it finished a turn")), "{:?}", refused[0].note);
}

#[test]
fn a_seat_that_finished_a_turn_between_two_failures_is_rescued_for_each_of_them() {
    let mut engine = engine(&rescuer("rescue", "work/builder", ""));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    fail(&mut engine, &mut host, &mut now, "work/builder");
    settle(&mut engine, &mut host, &mut now);
    // The worker works again (a turn of it ends), and what fails after that is a new failure.
    host.turned = vec!["work/builder".to_string()];
    settle(&mut engine, &mut host, &mut now);
    fail(&mut engine, &mut host, &mut now, "work/builder");
    assert_eq!(names(&host), ["rescue-1/run", "rescue-2/run"], "a rescuer for each failure");
    assert!(skipped(&engine).is_empty(), "nothing was refused: {:?}", skipped(&engine));
    // A turn of another seat does not clear this one.
    host.turned = vec!["work/other".to_string()];
    settle(&mut engine, &mut host, &mut now);
    fail(&mut engine, &mut host, &mut now, "work/builder");
    assert_eq!(names(&host).len(), 2, "the second failure had no turn after it");
    assert_eq!(skipped(&engine).len(), 1);
}

#[test]
fn a_rescuer_that_fails_is_not_rescued_by_the_automation_that_started_it() {
    let mut engine = engine(&rescuer("rescue", "rescue/run", ""));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    engine.run_now("rescue", now, &mut host).expect("a run by hand");
    assert_eq!(names(&host), ["rescue-1/run"]);
    settle(&mut engine, &mut host, &mut now);
    fail(&mut engine, &mut host, &mut now, "rescue-1/run");
    assert_eq!(names(&host), ["rescue-1/run"], "the runs of an Automation do not start it again");
    assert!(skipped(&engine).is_empty(), "and nothing is said of it: that is no start that was refused");
}

#[test]
fn two_automations_that_rescue_each_other_stop_after_three_runs_each() {
    let mut engine = engine(&format!("{}{}", rescuer("ping", "pong/run", ""), rescuer("pong", "ping/run", "")));
    let mut host = Seats::default();
    let mut now = T0 + 10;
    // A pane of the person's own, called `pong`, fails: `ping` waits for that, `pong` for the runs of `ping`, and so on, each rescuer's seat failing in its turn.
    host.failed = vec!["pong/run".to_string()];
    for _ in 0..200 {
        let before = host.started.len();
        engine.step(now, &mut host);
        now += 3;
        match host.started.get(before..).and_then(<[Job]>::last) {
            Some(job) => host.failed = vec![job.name.clone()],
            None => break,
        }
    }
    settle(&mut engine, &mut host, &mut now);
    assert_eq!(names(&host), ["ping-1/run", "pong-2/run", "ping-3/run", "pong-4/run", "ping-5/run", "pong-6/run"], "three runs of each, one after the other, and then no more");
    let refused = skipped(&engine);
    assert_eq!(refused.len(), 1, "the start that was refused is in the history once: {refused:?}");
    assert_eq!((refused[0].schedule.as_str(), refused[0].why.as_str()), ("ping", "agent_failed"));
    assert!(refused[0].note.as_deref().is_some_and(|note| note.contains("3 times")), "{:?}", refused[0].note);
}

#[test]
fn a_failure_that_waits_for_the_rescuer_before_it_or_is_skipped_for_it_does_not_use_the_seat_up() {
    // `work-1/builder` and `work-2/builder` are two seats of runs of an Automation called `work`: one rescuer waits for the failure of either.
    let mut engine = engine(&rescuer("rescue", "work/builder", ""));
    let mut host = Seats { working: true, ..Seats::default() };
    let mut now = T0 + 10;
    fail(&mut engine, &mut host, &mut now, "work-1/builder");
    fail(&mut engine, &mut host, &mut now, "work-2/builder");
    assert_eq!(names(&host), ["rescue-1/run"], "the rescuer is at work for the first: the second is skipped, as any run is while the one before goes on");
    assert!(skipped(&engine).iter().any(|run| run.note.as_deref().is_some_and(|note| note.contains("still going"))), "{:?}", skipped(&engine));
    host.working = false;
    settle(&mut engine, &mut host, &mut now);
    fail(&mut engine, &mut host, &mut now, "work-2/builder");
    // The run that was skipped took the number 2.
    assert_eq!(names(&host), ["rescue-1/run", "rescue-3/run"], "no rescuer was started for the second seat, so it is not one that was rescued");
    settle(&mut engine, &mut host, &mut now);
    fail(&mut engine, &mut host, &mut now, "work-1/builder");
    assert_eq!(names(&host).len(), 2, "but the first was, and it has done no turn since");
}

#[test]
fn a_failure_that_waits_in_the_queue_of_the_rescuer_counts_as_rescued() {
    let mut engine = engine(&rescuer("rescue", "work/builder", "on_overlap = \"queue\""));
    let mut host = Seats { working: true, ..Seats::default() };
    let mut now = T0 + 10;
    fail(&mut engine, &mut host, &mut now, "work-1/builder");
    fail(&mut engine, &mut host, &mut now, "work-2/builder");
    assert_eq!(names(&host), ["rescue-1/run"], "the second waits for the first");
    host.working = false;
    for _ in 0..3 {
        settle(&mut engine, &mut host, &mut now);
    }
    assert_eq!(names(&host), ["rescue-1/run", "rescue-2/run"], "and starts when the first is over");
    fail(&mut engine, &mut host, &mut now, "work-2/builder");
    assert_eq!(names(&host).len(), 2, "its seat was rescued by that, and has done no turn since");
    assert_eq!(skipped(&engine).len(), 1);
}

#[test]
fn nothing_is_asked_of_the_host_when_no_automation_waits_for_a_failure() {
    let text = "[[schedule]]\nname = \"clock\"\nwhen = \"every 30m\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n";
    let mut engine = engine(text);
    let mut host = Seats { failed: vec!["work/builder".to_string()], ..Seats::default() };
    let mut now = T0 + 10;
    for _ in 0..4 {
        settle(&mut engine, &mut host, &mut now);
    }
    assert_eq!((host.asked, host.failed.len()), (0, 1), "a host that is not asked keeps what it was told, and the server caps that (`MOST_TOLD`)");
    let mut waiting = engine_for_failures();
    settle(&mut waiting, &mut host, &mut now);
    assert!(host.asked >= 1, "an Automation that waits for one asks for them");
}

fn engine_for_failures() -> Engine {
    engine(&rescuer("rescue", "work/other", ""))
}

#[test]
fn the_failures_that_nobody_asked_for_are_kept_to_the_newest_few() {
    let mut told = Vec::new();
    for n in 0..200 {
        rescue::tell(&mut told, &format!("work-{n}/builder"));
    }
    assert_eq!(told.len(), rescue::MOST_TOLD);
    assert_eq!(told.last().map(String::as_str), Some("work-199/builder"), "the newest are the ones that stay");
    assert_eq!(told.first().map(String::as_str), Some("work-136/builder"));
}

fn pane(id: u32, name: &str, state: AgentState, serial: u64) -> PaneInfo {
    serde_json::from_value(serde_json::json!({
        "id": id, "pid": 2, "cols": 80, "rows": 24, "scrollback": 0, "process": "claude", "exited": null,
        "status": {"state": state, "message": "rate limit", "serial": serial}, "name": name
    }))
    .unwrap()
}

#[test]
fn a_pane_that_says_it_went_wrong_is_one_failure_each_time_it_says_so_and_what_it_said_before_it_was_seen_is_none() {
    let mut serials = HashMap::new();
    let both = |builder: PaneInfo, other: PaneInfo| vec![builder, other];
    // The first sight is what the panes said before: an agent that was failed already is no news, and nor is one that was done.
    let panes = both(pane(1, "work/builder", AgentState::Error, 5), pane(2, "work/other", AgentState::Done, 7));
    assert_eq!(news_of(&mut serials, &panes), (vec![], vec![]));
    // The same words, still there at the next look, are the same failure.
    assert_eq!(news_of(&mut serials, &panes), (vec![], vec![]));
    // It works (not news), is asked a question (not news), and goes wrong again: that is a failure.
    for (state, serial) in [(AgentState::Working, 6), (AgentState::Waiting, 7)] {
        let panes = both(pane(1, "work/builder", state, serial), pane(2, "work/other", AgentState::Done, 7));
        assert_eq!(news_of(&mut serials, &panes), (vec![], vec![]), "{state:?}");
    }
    let panes = both(pane(1, "work/builder", AgentState::Error, 8), pane(2, "work/other", AgentState::Done, 7));
    assert_eq!(news_of(&mut serials, &panes), (vec![], vec!["work/builder".to_string()]));
    assert_eq!(news_of(&mut serials, &panes), (vec![], vec![]), "told once");
    // The other finishes a turn.
    let panes = both(pane(1, "work/builder", AgentState::Error, 8), pane(2, "work/other", AgentState::Done, 9));
    assert_eq!(news_of(&mut serials, &panes), (vec!["work/other".to_string()], vec![]));
    // A pane that has no name or says nothing is news of nobody.
    let mut unnamed = pane(3, "x", AgentState::Error, 1);
    unnamed.name = None;
    let silent: PaneInfo = serde_json::from_value(serde_json::json!({"id": 4, "pid": 2, "cols": 80, "rows": 24, "scrollback": 0, "process": "zsh", "exited": null, "status": null, "name": "work/quiet"})).unwrap();
    assert_eq!(news_of(&mut serials, &[unnamed.clone(), silent.clone()]), (vec![], vec![]));
    unnamed.status.as_mut().expect("it says something").serial = 2;
    assert_eq!(news_of(&mut serials, &[unnamed, silent]), (vec![], vec![]), "no name, no news");
}
