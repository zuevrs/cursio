//! The life of one Automation's run, where the order in which a step settles what it finds, and what a host keeps or has lost between two looks, decide how the history ends: a failure is counted
//! before the start that waited for it, what a pane said while nobody waited for it is no news to an Automation that is switched on later, a seat that is gone while the reason it failed is still to
//! be told is not a seat that is done, a run whose Automation is taken away goes on to its own end, and a run that is over stays as it ended whatever its pane or its threads say later. The host
//! is a stand-in whose seats read as the test says; no real agent, no socket, no file.

use super::*;

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

/// A host whose seats read as `look` says (they go on while it says nothing), except the panes that are `gone`, which the person closed. `told` is what the background threads of a run have told,
/// `turned` and `failed` what the panes said, and `refuse` why a start cannot be made.
#[derive(Default)]
struct Fake {
    started: Vec<Job>,
    closed: Vec<u32>,
    /// The runs that were looked at, each time.
    looked: Vec<u64>,
    look: Option<Look>,
    gone: Vec<u32>,
    turned: Vec<String>,
    failed: Vec<String>,
    told: Vec<(u64, String)>,
    refuse: Option<String>,
}

impl Host for Fake {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, run: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        self.looked.push(run);
        let (gone, look) = (&self.gone, self.look.clone().unwrap_or(Look::Working));
        seats.iter().map(|seat| if gone.contains(&seat.pane) { Look::Done } else { look.clone() }).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        std::mem::take(&mut self.turned)
    }

    fn failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.failed)
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
        self.started.push(job.clone());
        Ok(vec![Seat { pane: 100 + 10 * job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, seats: &[Seat]) {
        self.closed.extend(seats.iter().map(|seat| seat.pane));
    }

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        std::mem::take(&mut self.told)
    }
}

/// An entry of the config: `when` as the person writes it, and `more` for the other keys.
fn entry(name: &str, when: &str, more: &str) -> String {
    let when = when.replace('"', "\\\"");
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n")
}

fn config(text: &str) -> Config {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    config
}

fn engine_of(text: &str) -> Engine {
    Engine::new(config(text), Vec::new(), T0).0
}

/// A run of an earlier life of the server, as its history has it.
fn old_run(id: u64, name: &str, started: Unix, status: Status, why: &str, note: Option<&str>) -> Run {
    Run { id, schedule: name.into(), started, finished: status.over().then_some(started + 60), status, why: why.into(), seats: Vec::new(), note: note.map(str::to_string), read: true, finding: None, spent: None }
}

/// Two runs of `name` that failed of their own, one after the other: one more is what the guard waits for.
fn failed_twice(name: &str, why: &str, from: Unix) -> Vec<Run> {
    let note = Some("cargo ended with code 1");
    vec![old_run(1, name, from, Status::Failed, why, note), old_run(2, name, from + 600, Status::Failed, why, note)]
}

fn states(engine: &Engine) -> Vec<(u64, Status)> {
    engine.runs().iter().map(|run| (run.id, run.status)).collect()
}

fn names(host: &Fake) -> Vec<&str> {
    host.started.iter().map(|job| job.name.as_str()).collect()
}

fn last(engine: &Engine) -> &Run {
    engine.runs().last().expect("a run")
}

// ---- one due Automation and a run that goes on ----------------------------------------------

#[test]
fn a_run_that_waits_on_the_person_holds_the_next_time_as_one_that_goes_on_does() {
    for (more, waits) in [("", false), ("on_overlap = \"queue\"", true)] {
        let mut engine = engine_of(&entry("agent", "every 10m", more));
        let mut host = Fake::default();
        engine.step(T0 + 600, &mut host);
        host.look = Some(Look::Waiting("Allow edits to src/lib.rs?".into()));
        engine.step(T0 + 602, &mut host);
        assert_eq!(states(&engine), [(1, Status::NeedsYou)]);
        assert!(engine.run_now("agent", T0 + 700, &mut host).is_err(), "a run by hand is refused while one goes on, and one that waits on the person goes on");
        engine.step(T0 + 1200, &mut host);
        assert_eq!(names(&host), ["agent-1/run"], "the time that comes while it waits starts nothing (queue: {waits})");
        let held = if waits { vec![(1, Status::NeedsYou)] } else { vec![(1, Status::NeedsYou), (2, Status::Skipped)] };
        assert_eq!(states(&engine), held, "queue: {waits}");
        // The agent is answered and finishes: what waited begins, and what was skipped is not made up.
        host.look = Some(Look::Done);
        engine.step(T0 + 1202, &mut host);
        let begun = if waits { vec!["agent-1/run", "agent-2/run"] } else { vec!["agent-1/run"] };
        assert_eq!(names(&host), begun, "queue: {waits}");
    }
}

#[test]
fn every_way_that_a_run_ends_lets_the_start_that_waited_for_it_begin_in_the_same_step() {
    // A run by hand goes on, the time comes and waits for it, and then the run ends in each of the ways that one can.
    let ways = [
        (Look::Done, 302, Status::Done),
        (Look::Failed("tests-1/run ended with code 1".into()), 302, Status::Failed),
        (Look::Working, 600, Status::TimedOut),
    ];
    for (look, at, ended) in ways {
        let mut engine = engine_of(&entry("tests", "every 5m", "on_overlap = \"queue\"\nmax_minutes = 10"));
        let mut host = Fake::default();
        engine.run_now("tests", T0, &mut host).unwrap();
        engine.step(T0 + 300, &mut host);
        assert_eq!(names(&host), ["tests-1/run"], "the time that came waits for the run by hand");
        host.look = Some(look);
        engine.step(T0 + at, &mut host);
        assert_eq!(engine.runs()[0].status, ended);
        assert_eq!(names(&host), ["tests-1/run", "tests-2/run"], "{ended:?}: the start that waited begins when the run before it is over");
    }
}

#[test]
fn a_time_that_comes_in_the_step_that_a_run_ends_waits_behind_the_start_that_waited_and_is_not_made_with_it() {
    let mut engine = engine_of(&entry("tests", "every 10m", "on_overlap = \"queue\""));
    let mut host = Fake::default();
    engine.step(T0 + 600, &mut host);
    engine.step(T0 + 1200, &mut host);
    assert_eq!(names(&host), ["tests-1/run"], "the second time waits for the first run");
    // The first run ends in the very step in which the third time comes.
    host.look = Some(Look::Done);
    engine.step(T0 + 1800, &mut host);
    assert_eq!(names(&host), ["tests-1/run", "tests-2/run"], "one start in a step: the one that waited");
    assert_eq!(states(&engine), [(1, Status::Done), (2, Status::Running)]);
    engine.step(T0 + 1802, &mut host);
    assert_eq!(names(&host), ["tests-1/run", "tests-2/run", "tests-3/run"], "and the third time is made when the second run is over, and no sooner");
}

#[test]
fn two_panes_that_finish_a_turn_in_one_look_start_one_run_of_an_automation_that_waits_for_either() {
    let panes = vec!["work-1/builder".to_string(), "work-2/builder".to_string()];
    let when = "on agent_done \"work/builder\"";
    let mut engine = engine_of(&entry("review", when, ""));
    let mut host = Fake { turned: panes.clone(), ..Fake::default() };
    engine.step(T0 + 10, &mut host);
    assert_eq!(names(&host), ["review-1/run"], "one run, though two panes finished a turn in the same look");
    assert_eq!(states(&engine), [(1, Status::Running), (2, Status::Skipped)], "the second is told as one that was not made");

    let mut engine = engine_of(&entry("review", when, "on_overlap = \"queue\""));
    let mut host = Fake { turned: panes, ..Fake::default() };
    engine.step(T0 + 10, &mut host);
    assert_eq!(names(&host), ["review-1/run"]);
    assert_eq!(states(&engine), [(1, Status::Running)], "the second waits for the first");
    host.look = Some(Look::Done);
    engine.step(T0 + 12, &mut host);
    assert_eq!(names(&host), ["review-1/run", "review-2/run"], "and begins when the first is over");
}

// ---- the order of a step ---------------------------------------------------------------------

#[test]
fn a_third_failure_switches_the_automation_off_before_the_start_that_waited_for_it_begins() {
    let text = entry("tests", "every 10m", "on_overlap = \"queue\"");
    let (mut engine, _) = Engine::new(config(&text), failed_twice("tests", "schedule", T0 - 1200), T0);
    let mut host = Fake::default();
    engine.step(T0, &mut host);
    assert_eq!(names(&host), ["tests-3/run"], "the third run begins on its time, after the two that failed");
    engine.step(T0 + 600, &mut host);
    assert_eq!(names(&host).len(), 1, "the next time comes while it goes on, and waits for it");
    // The run fails, which is the third failure in a row, in the step in which the start that waited would begin.
    host.look = Some(Look::Failed("tests-3/run ended with code 2".into()));
    engine.step(T0 + 602, &mut host);
    assert_eq!(engine.take_switched_off(), ["tests"], "three failures of its own in a row");
    assert_eq!(names(&host), ["tests-3/run"], "no run is woken after the failure that switched it off: {:?}", engine.runs());
    assert!(runs::guarded(engine.runs(), "tests").is_some(), "the history says so in a line of its own");
}

#[test]
fn a_third_failure_switches_the_automation_off_before_a_turn_in_the_same_look_starts_it_again() {
    let text = entry("review", "on agent_done \"build/lead\"", "");
    let (mut engine, _) = Engine::new(config(&text), failed_twice("review", "agent_done", T0 - 1200), T0);
    let mut host = Fake { turned: vec!["build/lead".into()], ..Fake::default() };
    engine.step(T0 + 10, &mut host);
    assert_eq!(names(&host), ["review-3/run"], "the agent finished a turn, and the run begins");
    // The run fails, and the agent finishes another turn, in the same look.
    host.look = Some(Look::Failed("review-3/run ended with code 2".into()));
    host.turned = vec!["build/lead".into()];
    engine.step(T0 + 12, &mut host);
    assert_eq!(engine.take_switched_off(), ["review"], "three failures of its own in a row");
    assert_eq!(names(&host), ["review-3/run"], "the turn that came with the failure starts nothing: {:?}", engine.runs());
}

// ---- what a host keeps ---------------------------------------------------------------------------

#[test]
fn what_a_pane_said_while_no_automation_waited_for_it_is_not_news_to_one_that_is_switched_on_later() {
    let entries = |more: &str| {
        let (done, failed) = (entry("review", "on agent_done \"build/lead\"", more), entry("rescue", "on agent_failed \"build/lead\"", more));
        format!("{}{done}{failed}", entry("clock", "every 100h", ""))
    };
    let mut engine = engine_of(&entries("enabled = false"));
    let mut host = Fake::default();
    engine.run_now("clock", T0 + 10, &mut host).expect("a run by hand, so that the panes are looked at");
    // An agent finishes a turn and another turn of it fails while the two Automations that wait for it are off: that is told to nobody.
    host.turned = vec!["build/lead".into()];
    host.failed = vec!["build/lead".into()];
    engine.step(T0 + 12, &mut host);
    engine.reload(config(&entries("")), T0 + 20);
    engine.step(T0 + 22, &mut host);
    assert_eq!(names(&host), ["clock-1/run"], "a turn and a failure of the past start nothing that is switched on after them");
}

#[test]
fn a_seat_that_is_gone_while_the_reason_it_failed_is_still_to_be_told_is_not_one_that_is_done() {
    let mut live = Live::new(Config::default(), PathBuf::from("/nonexistent/cursio.sock"));
    // The thread that could not say the prompt closed the pane, put down why, and let go of the run: the next look finds no pane.
    live.listed.insert(String::new(), Vec::new());
    let seat = Seat { pane: 7, name: "agent-1/run".into(), machine: None, watch: true };
    lock(&live.told).push((1, "the prompt was not said: agent-1/run: the program did not come up (is it installed?)".to_string()));
    assert_eq!(live.look(1, std::slice::from_ref(&seat), 30), [Look::Working], "what ends the run, and says why, is the failure that waits: the pane is not what tells");
    assert_eq!(live.look(2, std::slice::from_ref(&seat), 30), [Look::Done], "a pane that is gone, and has nothing waiting to be told, is one that the person closed");
    assert_eq!(live.notes().len(), 1, "looking does not take what is to be told");
}

// ---- what is gone while a run goes on ---------------------------------------------------------------

#[test]
fn an_automation_that_is_taken_out_of_the_config_while_it_runs_drops_what_waited_and_its_run_goes_on_to_its_own_end() {
    let mut engine = engine_of(&entry("deep", "every 10m", "on_overlap = \"queue\"\nmax_minutes = 480"));
    let mut host = Fake::default();
    engine.step(T0 + 600, &mut host);
    engine.step(T0 + 1200, &mut host);
    engine.reload(Config::default(), T0 + 1300);
    // An hour and more on, the hour that an Automation with no limit of its own has is not the end of a run that was given eight.
    engine.step(T0 + 600 + 61 * 60, &mut host);
    assert_eq!(states(&engine), [(1, Status::Running)], "the run goes on within the limit it began with");
    host.look = Some(Look::Done);
    engine.step(T0 + 600 + 62 * 60, &mut host);
    assert_eq!(states(&engine), [(1, Status::Done)]);
    assert_eq!(names(&host), ["deep-1/run"], "the start that waited was dropped with its Automation");
    assert_eq!(engine.wanted(), 0, "nothing keeps the server up for it");
}

#[test]
fn a_start_that_waited_finds_its_project_gone_and_fails_that_run_only() {
    let mut engine = engine_of(&entry("tests", "every 10m", "on_overlap = \"queue\""));
    let mut host = Fake::default();
    engine.step(T0 + 600, &mut host);
    engine.step(T0 + 1200, &mut host);
    // The folder of the project is taken away while the second start waits: the run that goes on ends, and the start that waited cannot be made.
    host.refuse = Some("tests-2/run: /tmp/gone is not a folder".into());
    host.look = Some(Look::Done);
    engine.step(T0 + 1202, &mut host);
    assert_eq!(states(&engine), [(1, Status::Done), (2, Status::Failed)]);
    assert_eq!(engine.runs()[1].note.as_deref(), Some("tests-2/run: /tmp/gone is not a folder"), "the run says why, and no pane was made for it");
    assert_eq!(names(&host), ["tests-1/run"]);
    // The folder is back by the next time, and the Automation goes on as if nothing had happened.
    host.refuse = None;
    engine.step(T0 + 1800, &mut host);
    assert_eq!(names(&host), ["tests-1/run", "tests-3/run"]);
    assert!(engine.take_switched_off().is_empty(), "one failure is not three");
}

#[test]
fn a_project_that_is_gone_fails_the_start_before_a_server_is_asked_and_keeps_no_prompt_waiting() {
    let mut live = Live::new(Config::default(), PathBuf::from("/nonexistent/cursio.sock"));
    let job = Job { run: 4, name: "tests-4/run".into(), cwd: Some("/nonexistent/project-4f1c".into()), command: "claude".into(), prompt: Some("go".into()), machine: None };
    let error = live.start(&job).expect_err("a folder that is gone is no place to start in");
    assert!(error.contains("/nonexistent/project-4f1c"), "the reason names the folder: {error}");
    assert!(lock(&live.pending).is_empty(), "no run is held back for a prompt that will not be said");
}

#[test]
fn the_panes_that_are_closed_at_the_time_limit_are_the_seats_of_that_run_and_no_other() {
    let two = format!("{}{}", entry("one", "every 100h", "max_minutes = 10"), entry("two", "every 100h", "max_minutes = 10"));
    let mut engine = engine_of(&two);
    let mut host = Fake::default();
    engine.run_now("one", T0, &mut host).unwrap();
    engine.run_now("two", T0 + 60, &mut host).unwrap();
    // The person closes the Thread of the first run: it is done, and its pane is no way to reach another.
    host.gone = vec![110];
    engine.step(T0 + 62, &mut host);
    assert_eq!(states(&engine), [(1, Status::Done), (2, Status::Running)]);
    engine.step(T0 + 20 * 60, &mut host);
    assert_eq!(host.closed, [110], "the time of the first run closes the seat of the first run");
    engine.step(T0 + 60 + 20 * 60, &mut host);
    assert_eq!(host.closed, [110, 120]);
}

// ---- what comes late -----------------------------------------------------------------------------

#[test]
fn a_run_that_is_done_stays_done_when_its_pane_or_a_thread_of_it_says_more_later() {
    let mut engine = engine_of(&entry("tests", "every 100h", ""));
    let mut host = Fake::default();
    engine.run_now("tests", T0 + 10, &mut host).unwrap();
    host.gone = vec![110];
    engine.step(T0 + 12, &mut host);
    assert_eq!(states(&engine), [(1, Status::Done)], "the person closed its Thread");
    engine.take_changed();
    // Late: a thread of the run tells that its prompt was not said, and a pane that fails in the name of the seat is read again.
    host.told = vec![(1, "the prompt was not said: tests-1/run: the pane is gone".into())];
    host.look = Some(Look::Failed("tests-1/run ended with code 1".into()));
    host.gone.clear();
    for later in 1..=3 {
        engine.step(T0 + 12 + 2 * later, &mut host);
    }
    assert_eq!(states(&engine), [(1, Status::Done)], "it ended once, and that is how the history has it");
    assert_eq!(last(&engine).note, None);
    assert!(engine.take_changed().is_empty(), "nothing of it changed after it ended");
    assert_eq!(host.looked, [1], "a run that is over is looked at no more");
}

#[test]
fn a_run_that_timed_out_stays_timed_out_when_its_agent_finishes_later_and_its_pane_is_still_closed_at_twice_the_time() {
    let mut engine = engine_of(&entry("tests", "every 100h", "max_minutes = 10"));
    let mut host = Fake::default();
    engine.run_now("tests", T0, &mut host).unwrap();
    engine.step(T0 + 600, &mut host);
    assert_eq!(last(&engine).status, Status::TimedOut);
    let note = last(&engine).note.clone();
    // The agent finishes after all: that is no end that the history takes in place of the one it has.
    host.look = Some(Look::Done);
    engine.step(T0 + 700, &mut host);
    engine.step(T0 + 702, &mut host);
    assert_eq!((last(&engine).status, last(&engine).note.clone()), (Status::TimedOut, note));
    assert!(host.closed.is_empty());
    engine.step(T0 + 1200, &mut host);
    assert_eq!(host.closed, [110], "and its pane goes at twice the time, finished or not");
}

// ---- a restart --------------------------------------------------------------------------------------

#[test]
fn a_run_that_the_server_left_going_is_failed_and_the_time_that_came_meanwhile_is_made_up_once() {
    let mut left = old_run(1, "tests", T0 - 900, Status::Running, "schedule", None);
    left.seats = vec![Seat { pane: 110, name: "tests-1/run".into(), machine: None, watch: true }];
    let (mut engine, recovered) = Engine::new(config(&entry("tests", "every 10m", "")), vec![left], T0);
    assert_eq!(recovered.len(), 1);
    assert_eq!((recovered[0].status, recovered[0].finished), (Status::Failed, Some(T0)), "its pane died with the server");
    let mut host = Fake::default();
    engine.step(T0, &mut host);
    assert_eq!(names(&host), ["tests-2/run"], "its time came while the server was off: it is made up");
    assert_eq!(engine.runs()[1].why, "catch-up");
    engine.step(T0 + 2, &mut host);
    engine.step(T0 + 4, &mut host);
    assert_eq!(names(&host), ["tests-2/run"], "and once");
    assert!(host.looked.iter().all(|run| *run == 2), "nothing is asked of the pane of a life that is over: its number may be another's now");
}

#[test]
fn what_a_former_life_left_going_is_never_looked_at_or_closed_and_keeps_nothing_waiting() {
    let seat = |pane: u32, machine: Option<&str>| Seat { pane, name: format!("tests-{pane}/run"), machine: machine.map(str::to_string), watch: true };
    let mut going = old_run(1, "tests", T0 - 3600, Status::Running, "schedule", None);
    going.seats = vec![seat(110, Some("devbox"))];
    let mut asking = old_run(2, "tests", T0 - 1800, Status::NeedsYou, "schedule", Some("Allow edits?"));
    asking.seats = vec![seat(120, None)];
    let (mut engine, recovered) = Engine::new(config(&entry("tests", "every 100h", "")), vec![going, asking], T0);
    assert!(recovered.iter().all(|run| run.status == Status::Failed), "{recovered:?}");
    assert_eq!(engine.wanted(), 1, "the Automation, and no run");
    let mut host = Fake::default();
    // Long after the time at which their panes would have been closed, had they been the runs of this life.
    for hours in 1..=5 {
        engine.step(T0 + hours * 3600, &mut host);
    }
    assert!(host.looked.is_empty() && host.closed.is_empty(), "looked at {:?}, closed {:?}", host.looked, host.closed);
}

#[test]
fn a_failure_of_the_network_is_not_tried_again_by_itself_and_the_next_time_starts_as_if_nothing_had_happened() {
    let mut engine = engine_of(&entry("tests", "every 10m", ""));
    let mut host = Fake::default();
    engine.step(T0 + 600, &mut host);
    host.look = Some(Look::Failed("fetch failed: ECONNRESET".into()));
    engine.step(T0 + 602, &mut host);
    assert_eq!(states(&engine), [(1, Status::Failed)]);
    engine.step(T0 + 604, &mut host);
    engine.step(T0 + 900, &mut host);
    assert_eq!(names(&host), ["tests-1/run"], "nothing is tried again between two times");
    host.look = None;
    engine.step(T0 + 1200, &mut host);
    assert_eq!(names(&host), ["tests-1/run", "tests-2/run"], "the next time is the next try, and it is not held back by the failure");
    assert_eq!(last(&engine).why, "schedule");
    assert!(engine.take_switched_off().is_empty());
}
