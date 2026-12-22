//! Two sessions of the session server, one after the other, and the one history file between them. The second goes on from where the first stopped (its runs are numbered after the first's, and the runs that were
//! going when the first stopped are ended, once), and a run of the one is never taken for a run of the other, though the second numbers its panes from the same place as the first did. The engine is the real
//! one, with a stand-in for its host (no pane, no clock and no socket), and what it did is written down the way the thread of the scheduler writes it. Two files are two places, and what is kept between the asks
//! of a window for one is never given for the other.

use super::*;
use crate::config::Config;
use crate::scheduler::{Engine, Host, Job, Look};
use std::time::{Duration, SystemTime};

const T0: i64 = 1_760_000_000;

/// The panes of one session: numbered from the same place at each start, as the server numbers its own, and every seat goes on. A start that is refused says why.
struct Panes {
    next: u32,
    refuse: Option<String>,
}

impl Panes {
    fn new() -> Panes {
        Panes { next: 1_048_580, refuse: None }
    }
}

impl Host for Panes {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| Look::Working).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
        let pane = self.next;
        self.next += 1;
        Ok(vec![Seat { pane, name: job.name.clone(), machine: job.machine.clone(), watch: true }])
    }

    fn close(&mut self, _: &[Seat]) {}

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }
}

/// Two Automations that are never due in these tests (they are started by hand), under names that no other test of the process uses.
fn config() -> Config {
    let text: String = ["recorded-nightly", "recorded-weekly"]
        .iter()
        .map(|name| format!("[[schedule]]\nname = \"{name}\"\nwhen = \"every 30m\"\ntz = \"UTC\"\ncommand = \"cargo test\"\n"))
        .collect();
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    config
}

fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-sessions-{name}")).join("history.jsonl")
}

fn ids(runs: &[Run]) -> Vec<u64> {
    runs.iter().map(|run| run.id).collect()
}

/// What the thread of the scheduler does after each step: a line for every run that changed.
fn write_down(path: &Path, engine: &mut Engine) {
    for run in engine.take_changed() {
        record(path, &run).unwrap();
    }
}

/// The file is said to have been written `ago` ago: what a file that has stood for a while has.
fn written_ago(path: &Path, ago: Duration) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - ago).unwrap();
}

fn seated(id: u64, schedule: &str) -> Run {
    Run {
        id,
        schedule: schedule.to_string(),
        started: T0 + id as i64,
        finished: Some(T0 + id as i64 + 30),
        status: Status::Done,
        why: "schedule".to_string(),
        seats: vec![Seat { pane: 1_048_580, name: format!("{schedule}-{id}/run"), machine: None, watch: true }],
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

#[test]
fn a_session_that_follows_another_goes_on_from_its_history_and_ends_only_the_runs_that_were_going() {
    let path = file("follow");
    // The first session starts two runs, and the server stops with both of them going.
    let mut panes = Panes::new();
    let (mut engine, recovered) = Engine::new(config(), load(&path), T0);
    assert!(recovered.is_empty(), "no file, no runs to find");
    let nightly = engine.run_now("recorded-nightly", T0 + 10, &mut panes).unwrap();
    let weekly = engine.run_now("recorded-weekly", T0 + 20, &mut panes).unwrap();
    write_down(&path, &mut engine);
    assert_eq!((nightly.id, weekly.id), (1, 2));
    drop(engine);

    // The second begins. The runs that were going were ended by the stop of the server that ran them, and it says so; its own panes are numbered from the same place as the first's were.
    let mut panes = Panes::new();
    let (mut engine, recovered) = Engine::new(config(), load(&path), T0 + 3600);
    assert_eq!(ids(&recovered), [1, 2]);
    for run in &recovered {
        record(&path, run).unwrap();
    }
    let third = engine.run_now("recorded-nightly", T0 + 3700, &mut panes).unwrap();
    write_down(&path, &mut engine);
    drop(engine);
    assert_eq!(third.id, 3, "numbered after the runs of the session before it, and not from 1");
    assert_eq!(third.seats[0].pane, nightly.seats[0].pane, "the pane has the number that a pane of the first session had");

    let history = load(&path);
    assert_eq!(ids(&history), [1, 2, 3]);
    let (a, b, c) = (&history[0], &history[1], &history[2]);
    assert_eq!((a.schedule.as_str(), a.started, a.status), ("recorded-nightly", T0 + 10, Status::Failed));
    assert_eq!((b.schedule.as_str(), b.started, b.status), ("recorded-weekly", T0 + 20, Status::Failed));
    assert_eq!((c.schedule.as_str(), c.started, c.status), ("recorded-nightly", T0 + 3700, Status::Running));
    assert_eq!((a.finished, b.finished), (Some(T0 + 3600), Some(T0 + 3600)), "ended when the second session found them");
    // The panes that have one number in both sessions are told apart by their names: the run that began each is the run whose name it has.
    let (new, old) = (&third.seats[0], &nightly.seats[0]);
    assert_eq!(began_by(&history, new.pane, &new.name, None).map(|run| run.id), Some(3));
    assert_eq!(began_by(&history, old.pane, &old.name, None).map(|run| run.id), Some(1));

    // A third session ends what was going when the second stopped, and not what the second ended for the first: the runs of that are as the second left them.
    let (_, recovered) = Engine::new(config(), load(&path), T0 + 7200);
    assert_eq!(ids(&recovered), [3]);
    assert_eq!(load(&path), history, "finding them changes nothing until they are written");
}

#[test]
fn what_a_run_that_could_not_start_was_told_is_still_its_last_word_after_a_stop_and_a_start() {
    let path = file("refused");
    let mut panes = Panes::new();
    panes.refuse = Some("no seat came up: caf\u{e9} \u{1f980}\r\nsecond line".to_string());
    let (mut engine, _) = Engine::new(config(), load(&path), T0);
    let refused = engine.run_now("recorded-nightly", T0 + 5, &mut panes).unwrap();
    assert_eq!((refused.id, refused.status), (1, Status::Failed));
    write_down(&path, &mut engine);
    drop(engine);
    // A second session finds the run as it ended, and ends nothing; the run that it starts is numbered after it.
    let (mut engine, recovered) = Engine::new(config(), load(&path), T0 + 60);
    assert!(recovered.is_empty());
    let history = load(&path);
    assert_eq!((history.len(), history[0].note.clone()), (1, panes.refuse.clone()), "the words of the refusal, whole");
    assert_eq!(history[0].finished, Some(T0 + 5));
    let next = engine.run_now("recorded-nightly", T0 + 70, &mut Panes::new()).unwrap();
    write_down(&path, &mut engine);
    assert_eq!(next.id, 2);
    assert_eq!(ids(&load(&path)), [1, 2]);
}

#[test]
fn marking_a_run_of_one_session_read_does_not_touch_the_run_of_another_that_has_its_pane_number() {
    let path = file("read");
    let (first, second) = (seated(1, "recorded-nightly"), seated(2, "recorded-nightly"));
    assert_eq!(first.seats[0].pane, second.seats[0].pane);
    record(&path, &first).unwrap();
    record(&path, &second).unwrap();
    assert_eq!(mark_read(&path, &[2]).unwrap(), 1);
    let history = load(&path);
    assert_eq!((history[0].read, history[1].read), (false, true));
    assert_eq!(asked(&path, true).iter().map(|run| run.id).collect::<Vec<_>>(), [1], "what is news is the run that was not read");
}

#[test]
fn the_histories_of_two_places_are_not_mixed_by_what_is_kept_between_asks() {
    let (one, two) = (file("place-one"), file("place-two"));
    // The same number and the same pane in both, as two sessions that began together would have.
    let mut alpha = seated(1, "alpha");
    let beta = seated(1, "beta");
    record(&one, &alpha).unwrap();
    record(&two, &beta).unwrap();
    for path in [&one, &two] {
        written_ago(path, Duration::from_secs(3600));
    }
    for _ in 0..2 {
        assert_eq!(asked(&one, false)[0].schedule, "alpha");
        assert_eq!(asked(&two, false)[0].schedule, "beta");
    }
    // What changes in the one is in the one only, however long the other has stood.
    alpha.note = Some("changed".to_string());
    record(&one, &alpha).unwrap();
    written_ago(&one, Duration::from_secs(3600));
    assert_eq!(asked(&one, false)[0].note.as_deref(), Some("changed"));
    assert_eq!(asked(&two, false)[0].note, None);
    assert_eq!(asked(&two, false)[0].schedule, "beta");
}
