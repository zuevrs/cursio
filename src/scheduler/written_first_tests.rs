//! A run goes onto the history before its pane is asked for (`Engine::write_ahead`), so a server that ends between the start of a pane and the write that follows its step does not give the same work to a
//! second agent when it starts again. The computer sleeps over the time of an Automation, the first step after it makes that time up once, and the server ends before the turn that would write what the step
//! made: the next start finds the run, ends it as one that the server left going, goes on from its time, and the work was asked for once. A time that a longer sleep passed over is told as missed once, whether or
//! not the line that told it was written, and what the agents used is told of the runs that it is known of, a run that a restart ended not being a zero. The history is a list of lines in memory, the clock is
//! told, and the host is a stand-in with no pane, no agent and no socket. No file is made: the last test builds the thread on a history that nothing is ever written to, and only looks that it gives its
//! engine the way to write a run down early.

use super::thread_tests::old_run;
use super::*;
use crate::runs::summary::{Period, Summary};

/// Nine o'clock UTC on the morning of 2025-10-09.
const NINE: Unix = 1_760_000_400;
const DAY: i64 = 86_400;

/// The history as a program that can end at any moment leaves it: the lines that were written, oldest first, of which the last line of a run is the run (`runs::load`).
type Disk = Arc<Mutex<Vec<Run>>>;

fn disk_of(lines: Vec<Run>) -> Disk {
    Arc::new(Mutex::new(lines))
}

/// What a start of the server reads from the lines: each run as its last line has it, by number.
fn read(disk: &Disk) -> Vec<Run> {
    let mut last: BTreeMap<u64, Run> = BTreeMap::new();
    for line in disk.lock().unwrap().iter() {
        last.insert(line.id, line.clone());
    }
    last.into_values().collect()
}

fn config(text: &str) -> Config {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    config
}

/// An Automation that gives an agent its work at `when`.
fn agent_entry(when: &str) -> String {
    format!("[[schedule]]\nname = \"digest\"\nwhen = \"{when}\"\ntz = \"UTC\"\nagent = \"claude\"\nprompt = \"look at the diff\"\nproject = \"/tmp\"\n")
}

/// A start of the server at `now` on what `disk` holds, as the thread makes one: the runs that were going are ended and written, and the engine writes each run into `disk` before it asks for its pane.
fn start(text: &str, disk: &Disk, now: Unix) -> (Engine, Vec<Run>) {
    let (mut engine, recovered) = Engine::new(config(text), read(disk), now);
    disk.lock().unwrap().extend(recovered.iter().cloned());
    let ahead = disk.clone();
    engine.write_ahead(move |run| ahead.lock().unwrap().push(run.clone()));
    (engine, recovered)
}

/// The turn after a step, which writes the runs that the step changed.
fn save(engine: &mut Engine, disk: &Disk) {
    let changed = engine.take_changed();
    disk.lock().unwrap().extend(changed);
}

fn last(engine: &Engine) -> Run {
    engine.runs().last().cloned().unwrap()
}

/// A host whose panes are made when it is asked and exist in nothing but what it says. When it is asked for a pane it notes whether `disk` already had a line of that run, going and with no seat.
struct Seen {
    disk: Disk,
    started: Vec<Job>,
    written_first: Vec<bool>,
    refuse: Option<String>,
    look: Look,
    spent: Option<runs::Spent>,
}

impl Seen {
    fn new(disk: &Disk) -> Seen {
        Seen { disk: disk.clone(), started: Vec::new(), written_first: Vec::new(), refuse: None, look: Look::Working, spent: None }
    }
}

impl Host for Seen {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| self.look.clone()).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        let held = self.disk.lock().unwrap().iter().any(|line| line.id == job.run && line.status == Status::Running && line.seats.is_empty());
        self.written_first.push(held);
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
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

    fn spent(&mut self, _: &str, _: &[Seat]) -> Option<runs::Spent> {
        self.spent
    }
}

/// The names of the panes that the host was asked for, in order.
fn names(host: &Seen) -> Vec<String> {
    host.started.iter().map(|job| job.name.clone()).collect()
}

#[test]
fn a_run_is_on_the_history_when_its_pane_is_asked_for_and_a_start_that_fails_ends_that_line() {
    let text = agent_entry("daily 09:00");
    let disk = disk_of(vec![old_run(4, "digest", NINE - DAY)]);
    let (mut engine, _) = start(&text, &disk, NINE - 3600);
    let mut host = Seen::new(&disk);
    // Its time comes: the run is on the history, going and with no seat, when its pane is asked for.
    engine.step(NINE, &mut host);
    assert_eq!(host.written_first, [true]);
    save(&mut engine, &disk);
    // The agent is done. A run by hand is then asked for with a pane that cannot be had: the line that was written ends as the run does, and is not left going.
    host.look = Look::Done;
    engine.step(NINE + 4, &mut host);
    save(&mut engine, &disk);
    host.refuse = Some("no seat came up".to_string());
    let failed = engine.run_now("digest", NINE + 10, &mut host).unwrap();
    assert_eq!((failed.id, failed.status), (6, Status::Failed));
    assert_eq!(host.written_first, [true, true], "a run by hand is written first as well");
    save(&mut engine, &disk);
    let history: Vec<(u64, Status)> = read(&disk).iter().map(|run| (run.id, run.status)).collect();
    assert_eq!(history, [(4, Status::Done), (5, Status::Done), (6, Status::Failed)]);
    // A start of the server after that has no run to end.
    let (_, recovered) = start(&text, &disk, NINE + 60);
    assert!(recovered.is_empty(), "{recovered:?}");
}

#[test]
fn a_server_that_ends_after_it_started_a_run_and_before_the_turn_that_writes_it_does_not_start_it_again() {
    let text = agent_entry("daily 09:00");
    let disk = disk_of(vec![old_run(4, "digest", NINE - DAY)]);
    // The computer sleeps through nine o'clock and wakes at twenty past: the one step that finds the time behind it makes it up, once, and the agent is given its work.
    let (mut before, _) = start(&text, &disk, NINE - 3600);
    let mut host = Seen::new(&disk);
    before.step(NINE + 20 * 60, &mut host);
    let first = names(&host);
    assert_eq!(first, ["digest-5/run"]);
    assert_eq!(last(&before).why, "catch-up");
    // The server ends here, before the turn that writes what the step made. What the history has of the run is the line that was written before its pane was asked for.
    drop(before);
    let left: Vec<(u64, Status, usize)> = read(&disk).iter().map(|run| (run.id, run.status, run.seats.len())).collect();
    assert_eq!(left, [(4, Status::Done, 0), (5, Status::Running, 0)]);
    // It starts again a minute later: the run is ended as one that the server left going, and the time is not made up a second time.
    let (mut after, recovered) = start(&text, &disk, NINE + 21 * 60);
    assert_eq!(recovered.iter().map(|run| (run.id, run.status)).collect::<Vec<_>>(), [(5, Status::Failed)]);
    let mut host = Seen::new(&disk);
    after.step(NINE + 21 * 60, &mut host);
    after.step(NINE + DAY - 1, &mut host);
    assert!(host.started.is_empty(), "the time was made up again: {:?}", names(&host));
    // The next time comes once and has the next number, so the pane of the first run was asked for once and no pane was asked for by the number of a run that already was.
    after.step(NINE + DAY, &mut host);
    assert_eq!([first, names(&host)].concat(), ["digest-5/run", "digest-6/run"]);
    let kept: Vec<(u64, &str)> = after.runs().iter().map(|run| (run.id, run.why.as_str())).collect();
    assert_eq!(kept, [(4, "schedule"), (5, "catch-up"), (6, "schedule")]);
}

#[test]
fn a_time_that_a_long_sleep_passed_over_is_told_missed_once_and_no_start_of_the_server_makes_it_up() {
    let text = agent_entry("daily 09:00");
    // The computer sleeps from before nine in the morning until ten at night: thirteen hours, further behind than a time is made up.
    let woke = NINE + 13 * 3600;
    for written in [true, false] {
        let disk = disk_of(vec![old_run(4, "digest", NINE - DAY)]);
        let (mut before, _) = start(&text, &disk, NINE - 3600);
        let mut host = Seen::new(&disk);
        before.step(woke, &mut host);
        assert!(host.started.is_empty(), "a time that is too far behind is not made up");
        let told = last(&before);
        assert_eq!((told.status, told.ending()), (Status::Skipped, runs::Ending::Missed));
        // The server ends after the turn that writes the line that tells it, or before.
        if written {
            save(&mut before, &disk);
        }
        drop(before);
        let (mut after, recovered) = start(&text, &disk, woke + 60);
        assert!(recovered.is_empty(), "{recovered:?}");
        let mut host = Seen::new(&disk);
        after.step(woke + 60, &mut host);
        after.step(NINE + DAY - 1, &mut host);
        assert!(host.started.is_empty(), "the missed time was made up (the line was written: {written})");
        let skipped = after.runs().iter().filter(|run| run.status == Status::Skipped).count();
        assert_eq!(skipped, 1, "the missed time is told once (the line was written: {written})");
        // Its next time comes once, as it always does.
        after.step(NINE + DAY, &mut host);
        assert_eq!(names(&host), ["digest-6/run"], "the line was written: {written}");
    }
}

#[test]
fn what_the_agents_used_is_told_of_the_runs_it_is_known_of_and_a_run_that_a_restart_ended_is_no_zero() {
    let text = agent_entry("daily 09:00");
    // The run of the day before recorded tokens and no cost.
    let mut earlier = old_run(4, "digest", NINE - DAY);
    earlier.spent = Some(runs::Spent { tokens: Some(900), cost_nanos: None });
    let disk = disk_of(vec![earlier]);
    // The run that the sleep made up is started, and the server ends before it can be followed to its end.
    let (mut before, _) = start(&text, &disk, NINE - 3600);
    before.step(NINE + 20 * 60, &mut Seen::new(&disk));
    drop(before);
    let (mut after, recovered) = start(&text, &disk, NINE + 21 * 60);
    assert_eq!(recovered.iter().map(|run| (run.id, run.spent)).collect::<Vec<_>>(), [(5, None)], "nothing was seen of what it used");
    // The next day's run goes to its end, and its agent recorded a cost and no tokens.
    let mut host = Seen::new(&disk);
    host.look = Look::Done;
    host.spent = Some(runs::Spent { tokens: None, cost_nanos: Some(40_000_000) });
    after.step(NINE + DAY, &mut host);
    after.step(NINE + DAY + 4, &mut host);
    save(&mut after, &disk);
    let summary = Summary::of(&read(&disk), "digest", Period::All, NINE + DAY + 60);
    assert_eq!(summary.runs, 3);
    // Each measure is the sum of the runs that it is told of, over the runs that started something: the run that the restart ended adds nothing, and it is not counted as a zero.
    let (tokens, cost) = (summary.usage.tokens, summary.usage.cost);
    assert_eq!((tokens.total, tokens.covered, tokens.of), (Some(900), 1, 3));
    assert_eq!((cost.total, cost.covered, cost.of), (Some(40_000_000), 1, 3));
    assert!(!tokens.is_whole() && !cost.is_whole());
}

#[test]
fn the_thread_gives_its_engine_the_way_to_write_a_run_down_before_its_pane_is_asked_for() {
    // The config is a text and the history is a path that nothing is ever written to: no run is started here, so no file is made.
    let text = agent_entry("daily 09:00");
    let setup = Setup {
        socket: PathBuf::from("no-socket"),
        history: PathBuf::from("no-folder").join("history.jsonl"),
        config: Box::new(move || Ok(config(&text))),
        watched: None,
        tick: Duration::from_secs(1),
        idle_tick: Duration::from_secs(1),
    };
    let (thread, _) = Thread::begin(setup, NINE - 3600);
    assert!(thread.engine.ahead.is_some(), "a run would be written only after its pane is asked for, as it was");
    assert_eq!(thread.engine.slots.len(), 1);
}
