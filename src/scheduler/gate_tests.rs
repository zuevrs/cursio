//! The free check before a run (`only_if`): an Automation that has one asks it before a run that comes by itself, and its agent is woken only when the check says something. A run whose check printed
//! nothing is a quiet run: it starts nothing and spends no request, it is no news, and it is no failure. The host is a stand-in that answers each check as it is told and starts no program of its own;
//! no real agent, no real check.

use super::*;

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

#[derive(Default)]
struct Gated {
    /// What the checks say, one answer for each time one is asked; the last answer stays when they run out. None says that it spoke.
    answers: Vec<Checked>,
    /// The checks that were asked: the program, and the folder.
    asked: Vec<(String, Option<String>)>,
    started: usize,
    /// What every seat is doing; working until it is said.
    look: Option<Look>,
    /// Whether the files that an event watches have changed.
    changing: bool,
}

impl Gated {
    fn saying(answers: Vec<Checked>) -> Gated {
        Gated { answers, ..Gated::default() }
    }
}

impl Host for Gated {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| self.look.clone().unwrap_or(Look::Working)).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        self.started += 1;
        Ok(vec![Seat { pane: 100 + job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, _: &[Seat]) {}

    fn changed(&mut self, _: &str) -> bool {
        self.changing
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }

    fn check(&mut self, command: &str, cwd: Option<&str>) -> Checked {
        let at = self.asked.len().min(self.answers.len().saturating_sub(1));
        self.asked.push((command.to_string(), cwd.map(str::to_string)));
        self.answers.get(at).cloned().unwrap_or(Checked::Said)
    }
}

/// An Automation called `tests` that is due every ten minutes in `/tmp`, with `more` lines in its entry.
fn engine_for(when: &str, more: &str) -> Engine {
    let text = format!("[[schedule]]\nname = \"tests\"\nwhen = '{when}'\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), T0).0
}

fn engine(more: &str) -> Engine {
    engine_for("every 10m", more)
}

fn kinds(engine: &Engine) -> Vec<(Status, &str)> {
    engine.runs().iter().map(|run| (run.status, run.why.as_str())).collect()
}

#[test]
fn a_check_can_report_findings_without_changing_the_launch_or_guessing_from_words() {
    use crate::runs::summary::{Period, Summary};
    use crate::schedule_check::verdict;
    let mut host = Gated::saying(vec![
        verdict("CURSIO_FINDINGS=3\r\n", "", Some(0)),
        verdict("CURSIO_FINDINGS=0", "", Some(0)),
        verdict("found 5 problems", "", Some(0)),
    ]);
    let mut engine = engine("only_if = 'check'");
    for tick in 1..=3 {
        engine.step(T0 + tick * 600, &mut host);
        host.look = Some(Look::Done);
        engine.step(T0 + tick * 600 + 2, &mut host);
    }
    assert_eq!(host.started, 3);
    let bytes = serde_json::to_vec(engine.runs()).unwrap();
    let history: Vec<Run> = serde_json::from_slice(&bytes).unwrap();
    let findings = Summary::of(&history, "tests", Period::All, T0 + 1803).findings;
    assert_eq!((findings.found, findings.none, findings.unknown), (1, 1, 1));
    for text in ["CURSIO_FINDINGS=", "CURSIO_FINDINGS=-1", "CURSIO_FINDINGS=3\nextra", "CURSIO_FINDINGS=18446744073709551616"] {
        assert_eq!(verdict(text, "", Some(0)), Checked::Said);
    }
    assert_eq!(verdict("CURSIO_FINDINGS=1", "", Some(1)), Checked::Said);
    assert_eq!(verdict("CURSIO_FINDINGS=1", "error", Some(0)), Checked::Said);
}

#[test]
fn a_check_that_prints_nothing_is_a_quiet_run_that_starts_nothing() {
    let mut host = Gated::saying(vec![Checked::Quiet]);
    let mut engine = engine("only_if = \"git status --short\"");
    engine.step(T0 + 600, &mut host);
    assert_eq!(host.started, 0, "no agent was woken and no pane came up");
    assert_eq!(host.asked, [("git status --short".to_string(), Some("/tmp".to_string()))], "asked once, in the folder of the Automation");
    let run = &engine.runs()[0];
    assert_eq!((run.status, run.why.as_str(), run.finished, run.read), (Status::Quiet, "schedule", Some(T0 + 600), true));
    assert!(run.seats.is_empty() && run.note.is_some(), "it has no pane and says why");
    assert!(!runs::is_news(run), "it is no news");
    assert_eq!(engine.wanted(), 1, "the Automation is still on");
    let changed = engine.take_changed();
    assert_eq!(changed.iter().map(|run| run.status).collect::<Vec<_>>(), [Status::Quiet], "and the history is told of it");
    // It asks again at its next time, and the quiet run before it is no run that goes on.
    engine.step(T0 + 1200, &mut host);
    assert_eq!((host.asked.len(), host.started), (2, 0));
    assert_eq!(kinds(&engine), [(Status::Quiet, "schedule"), (Status::Quiet, "schedule")]);
}

#[test]
fn a_check_that_prints_something_lets_the_run_go_on_and_is_asked_again_for_the_next() {
    let mut host = Gated::saying(vec![Checked::Said]);
    let mut engine = engine("only_if = \"git status --short\"");
    engine.step(T0 + 600, &mut host);
    assert_eq!((host.started, host.asked.len()), (1, 1));
    let run = &engine.runs()[0];
    assert_eq!((run.status, run.seats.len(), run.read), (Status::Running, 1, false));
    host.look = Some(Look::Done);
    engine.step(T0 + 602, &mut host);
    assert_eq!(engine.runs()[0].status, Status::Done);
    engine.step(T0 + 1200, &mut host);
    assert_eq!((host.started, host.asked.len()), (2, 2), "each run asks its own");
}

#[test]
fn an_automation_with_no_check_never_asks_one_and_a_blank_check_is_none() {
    for more in ["", "only_if = \"\"", "only_if = \"   \""] {
        let mut host = Gated::saying(vec![Checked::Quiet]);
        let mut engine = engine(more);
        engine.step(T0 + 600, &mut host);
        assert!(host.asked.is_empty(), "{more:?}");
        assert_eq!((host.started, engine.runs()[0].status), (1, Status::Running), "{more:?}");
    }
}

#[test]
fn a_run_that_a_person_asks_for_never_asks_the_check() {
    let mut host = Gated::saying(vec![Checked::Quiet]);
    let mut engine = engine("only_if = \"false\"");
    let run = engine.run_now("tests", T0 + 5, &mut host).unwrap();
    assert_eq!((run.status, run.why.as_str(), run.seats.len()), (Status::Running, "manual", 1));
    assert!(host.asked.is_empty(), "the person asked, and nothing is asked of a program first");
}

#[test]
fn a_check_that_cannot_run_fails_the_run_and_three_of_them_switch_the_automation_off() {
    let mut host = Gated::saying(vec![Checked::Failed("sh: gitt: command not found".into())]);
    let mut engine = engine("only_if = \"gitt status\"");
    engine.step(T0 + 600, &mut host);
    let run = &engine.runs()[0];
    assert_eq!((run.status, run.read, run.finished), (Status::Failed, false, Some(T0 + 600)), "a failure is news");
    assert!(run.note.as_deref().is_some_and(|note| note.contains("gitt: command not found")), "it says what the check said: {:?}", run.note);
    assert_eq!(host.started, 0, "nothing started");
    for round in 2..=3 {
        engine.step(T0 + 600 * round, &mut host);
    }
    assert_eq!(engine.take_switched_off(), ["tests"], "a check that never runs is no quiet one, and the guard has it");
}

#[test]
fn a_quiet_run_ends_the_count_of_failures_and_does_not_hold_the_next_one() {
    let broken = Checked::Failed("no network".into());
    let mut host = Gated::saying(vec![broken.clone(), broken.clone(), Checked::Quiet, broken.clone(), broken, Checked::Said]);
    let mut engine = engine("only_if = \"git fetch\"");
    for round in 1..=5 {
        engine.step(T0 + 600 * round, &mut host);
    }
    assert!(engine.take_switched_off().is_empty(), "two failures, a quiet run and two failures are not three in a row: {:?}", kinds(&engine));
    engine.step(T0 + 3600, &mut host);
    assert_eq!((host.started, engine.runs().last().map(|run| run.status)), (1, Some(Status::Running)), "the sixth was asked and went on");
}

#[test]
fn an_event_that_starts_an_automation_asks_the_check_too() {
    let mut host = Gated::saying(vec![Checked::Quiet, Checked::Said]);
    let mut engine = engine_for("on file_changed \"src/**/*.rs\" debounce 5s", "only_if = \"git diff --stat\"");
    host.changing = true;
    engine.step(T0 + 5, &mut host);
    host.changing = false;
    engine.step(T0 + 10, &mut host);
    assert_eq!(kinds(&engine), [(Status::Quiet, "file_changed")], "{:?}", host.asked);
    assert_eq!(host.started, 0);
    host.changing = true;
    engine.step(T0 + 15, &mut host);
    host.changing = false;
    engine.step(T0 + 20, &mut host);
    assert_eq!((host.started, engine.runs().last().map(|run| run.status)), (1, Some(Status::Running)), "{:?}", kinds(&engine));
}

#[test]
fn a_full_history_forgets_the_oldest_quiet_run_first_and_keeps_the_one_just_made() {
    let old = |id: u64, status: Status| Run {
        id,
        schedule: "other".into(),
        started: T0 - 100_000 + id as i64,
        finished: Some(T0 - 100_000 + id as i64 + 1),
        status,
        why: "manual".into(),
        seats: Vec::new(),
        note: None,
        read: true,
        finding: None,
        spent: None,
    };
    let text = "[[schedule]]\nname = \"tests\"\nwhen = \"every 10m\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\nonly_if = \"true\"\n";
    let started = |history: Vec<Run>| {
        let mut host = Gated::saying(vec![Checked::Quiet]);
        let mut engine = Engine::new(Config::parse(text).unwrap(), history, T0).0;
        engine.step(T0 + 600, &mut host);
        engine
    };
    // A full history of runs that mattered, and one quiet run among them: that one goes.
    let engine = started((1..=runs::MOST_RUNS as u64).map(|id| old(id, if id == 7 { Status::Quiet } else { Status::Done })).collect());
    assert_eq!(engine.runs().len(), runs::MOST_RUNS);
    assert!(engine.runs().iter().all(|run| run.id != 7), "the old quiet run went");
    assert_eq!((engine.runs()[0].id, engine.runs().last().map(|run| run.status)), (1, Some(Status::Quiet)), "and nothing that mattered did");
    // None of them quiet: the oldest goes, and the quiet run just made stays, for whoever made it asks for it by its number.
    let engine = started((1..=runs::MOST_RUNS as u64).map(|id| old(id, Status::Done)).collect());
    assert_eq!(engine.runs().len(), runs::MOST_RUNS);
    assert_eq!((engine.runs()[0].id, engine.runs().last().map(|run| run.status)), (2, Some(Status::Quiet)));
}
