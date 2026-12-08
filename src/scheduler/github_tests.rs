//! Automations that wait for something on GitHub (`on github pr_opened`): what the engine asks of the host, how a pull request that is news starts a run, what the agent of that run is told, and what is said when
//! GitHub cannot be asked. The host is a stand-in that is told what GitHub said; no `gh`, no network and no real agent.

use super::github::{Heard, Listening, Watch, pull_request_of, why_of};
use super::*;
use crate::gitops::{LookTrouble, PrEvent, said_in_tests};

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

/// A host whose seats are over the next time they are looked at (while `working` is not set), and that is told by the test what GitHub said.
#[derive(Default)]
struct Hub {
    started: Vec<Job>,
    working: bool,
    /// What the engine asked GitHub, each time it asked.
    asked: Vec<Vec<Watch>>,
    /// What GitHub will have said by the next step.
    heard: Vec<Heard>,
}

impl Host for Hub {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| if self.working { Look::Working } else { Look::Done }).collect()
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

    fn github_ask(&mut self, watches: &[Watch]) {
        self.asked.push(watches.to_vec());
    }

    fn github_heard(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.heard)
    }
}

/// An Automation that waits for `event` on GitHub in `project`, and starts what `more` says.
fn on_github_in(name: &str, event: &str, project: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"on github {event}\"\ntz = \"UTC\"\nproject = \"{project}\"\n{more}\n")
}

/// The same in `/tmp`.
fn on_github(name: &str, event: &str, more: &str) -> String {
    on_github_in(name, event, "/tmp", more)
}

const REVIEWER: &str = "agent = \"claude\"\nprompt = \"Review the pull request.\"";

fn engine(text: &str) -> Engine {
    let config = Config::parse(text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), T0).0
}

fn heard(event: PrEvent, outcome: Result<Vec<u64>, LookTrouble>) -> Heard {
    Heard { folder: "/tmp".to_string(), event, outcome }
}

fn trouble(kind: &'static str, words: &str) -> LookTrouble {
    LookTrouble { kind, words: words.to_string() }
}

fn skipped(engine: &Engine) -> Vec<Run> {
    engine.runs().iter().filter(|run| run.status == Status::Skipped).cloned().collect()
}

#[test]
fn a_pull_request_that_is_news_starts_a_run_and_the_agent_is_told_its_number_and_nothing_else() {
    let mut engine = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub::default();
    engine.step(T0, &mut host);
    assert_eq!(host.asked, vec![vec![Watch { folder: "/tmp".to_string(), event: PrEvent::Opened }]], "GitHub is asked at once, for what the Automation waits for in its project");
    assert!(host.started.is_empty(), "asking starts nothing");
    host.heard = vec![heard(PrEvent::Opened, Ok(vec![12]))];
    engine.step(T0 + 1, &mut host);
    assert_eq!(host.started.len(), 1);
    let job = &host.started[0];
    assert_eq!(job.prompt.as_deref(), Some("Review the pull request.\n\nGitHub: pull request #12 was opened in this project's repository."));
    assert_eq!((job.command.as_str(), job.cwd.as_deref()), ("claude", Some("/tmp")));
    let made = engine.runs().iter().find(|run| run.status != Status::Skipped).expect("a run");
    assert_eq!(made.why, "github pr_opened #12", "the history says which pull request, and what happened to it");
}

#[test]
fn an_agent_that_is_asked_nothing_is_told_the_event_alone_and_each_event_has_its_own_words() {
    let table = [
        ("pr_opened", PrEvent::Opened, "GitHub: pull request #7 was opened in this project's repository."),
        ("review_requested", PrEvent::ReviewRequested, "GitHub: a review of pull request #7 was asked of you."),
        ("checks_failed", PrEvent::ChecksFailed, "GitHub: the checks of your pull request #7 failed."),
    ];
    for (word, event, told) in table {
        let mut engine = engine(&on_github("watch", word, "agent = \"codex\""));
        let mut host = Hub::default();
        engine.step(T0, &mut host);
        host.heard = vec![heard(event, Ok(vec![7]))];
        engine.step(T0 + 1, &mut host);
        assert_eq!(host.started.len(), 1, "{word}");
        assert_eq!(host.started[0].prompt.as_deref(), Some(told), "{word}");
    }
}

#[test]
fn a_command_is_never_given_a_line_to_type_for_it_would_go_into_a_shell() {
    let mut engine = engine(&on_github("tests", "checks_failed", "command = \"cargo test\""));
    let mut host = Hub::default();
    engine.step(T0, &mut host);
    host.heard = vec![heard(PrEvent::ChecksFailed, Ok(vec![3]))];
    engine.step(T0 + 1, &mut host);
    assert_eq!(host.started.len(), 1);
    assert_eq!(host.started[0].prompt, None, "nothing is added to a command");
    assert_eq!(host.started[0].command, "cargo test; exit", "and the command is what the person wrote");
}

#[test]
fn what_is_run_by_hand_is_run_as_the_person_wrote_it_with_no_pull_request_in_it() {
    let mut engine = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub::default();
    let run = engine.run_now("review", T0, &mut host).unwrap();
    assert_eq!(run.why, "manual");
    assert_eq!(host.started[0].prompt.as_deref(), Some("Review the pull request."));
}

#[test]
fn news_that_no_automation_waits_for_starts_nothing() {
    let text = format!(
        "{}{}{}",
        on_github("mine", "review_requested", REVIEWER),
        on_github("off", "pr_opened", &format!("{REVIEWER}\nenabled = false")),
        on_github_in("elsewhere", "checks_failed", "/var", REVIEWER)
    );
    let mut engine = engine(&text);
    let mut host = Hub::default();
    engine.step(T0, &mut host);
    let watched: Vec<(String, PrEvent)> = host.asked[0].iter().map(|watch| (watch.folder.clone(), watch.event)).collect();
    assert_eq!(
        watched,
        [("/tmp".to_string(), PrEvent::ReviewRequested), ("/var".to_string(), PrEvent::ChecksFailed)],
        "what is switched off is not asked for, and each folder is asked for its own event"
    );
    // News of another event in the folder, news in a folder that nobody waits on, and news for the Automation that is off.
    host.heard = vec![
        heard(PrEvent::Opened, Ok(vec![1])),
        heard(PrEvent::ChecksFailed, Ok(vec![2])),
        Heard { folder: "/nowhere".to_string(), event: PrEvent::ReviewRequested, outcome: Ok(vec![3]) },
    ];
    engine.step(T0 + 1, &mut host);
    assert!(host.started.is_empty(), "{:?}", host.started.iter().map(|job| &job.name).collect::<Vec<_>>());
    assert!(engine.runs().is_empty(), "and nothing is said in the history either");
    // The news that is waited for, in the folder it is waited for in.
    host.heard = vec![Heard { folder: "/var".to_string(), event: PrEvent::ChecksFailed, outcome: Ok(vec![2]) }, heard(PrEvent::ReviewRequested, Ok(vec![5]))];
    engine.step(T0 + 2, &mut host);
    let names: Vec<&str> = host.started.iter().map(|job| job.name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0].starts_with("elsewhere-") && names[1].starts_with("mine-"), "{names:?}");
}

#[test]
fn a_second_pull_request_waits_or_is_skipped_as_the_automation_says_and_the_one_that_waited_still_has_its_number() {
    // Skipped (the default): the one that comes while a run goes on is in the history, with its number.
    let mut engine_skip = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub { working: true, ..Hub::default() };
    engine_skip.step(T0, &mut host);
    host.heard = vec![heard(PrEvent::Opened, Ok(vec![12, 15]))];
    engine_skip.step(T0 + 1, &mut host);
    assert_eq!(host.started.len(), 1);
    let refused = skipped(&engine_skip);
    assert_eq!(refused.len(), 1);
    assert_eq!((refused[0].why.as_str(), refused[0].note.as_deref()), ("github pr_opened #15", Some("run 1 was still going")));
    // Waiting: the second begins after the first, and is told its own number.
    let mut engine_queue = engine(&on_github("review", "pr_opened", &format!("{REVIEWER}\non_overlap = \"queue\"")));
    let mut host = Hub { working: true, ..Hub::default() };
    engine_queue.step(T0, &mut host);
    host.heard = vec![heard(PrEvent::Opened, Ok(vec![12, 15]))];
    engine_queue.step(T0 + 10, &mut host);
    assert_eq!(host.started.len(), 1, "the second waits for the first");
    host.working = false;
    engine_queue.step(T0 + 13, &mut host);
    engine_queue.step(T0 + 16, &mut host);
    assert_eq!(host.started.len(), 2);
    assert!(host.started[0].prompt.as_deref().is_some_and(|prompt| prompt.ends_with("pull request #12 was opened in this project's repository.")), "{:?}", host.started[0].prompt);
    assert!(host.started[1].prompt.as_deref().is_some_and(|prompt| prompt.ends_with("pull request #15 was opened in this project's repository.")), "{:?}", host.started[1].prompt);
    assert!(skipped(&engine_queue).is_empty());
}

#[test]
fn a_look_that_finds_a_flood_starts_few_runs_and_says_so_once() {
    let mut engine = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub::default();
    engine.step(T0, &mut host);
    host.heard = vec![heard(PrEvent::Opened, Ok((1..=40).collect()))];
    engine.step(T0 + 1, &mut host);
    assert_eq!(host.started.len(), 1, "one run is going, and the others of the first five were skipped by the rule of overlap");
    let told = skipped(&engine);
    assert_eq!(told.len(), 5, "four that came while it went on, and one line for all the rest: {:?}", told.iter().map(|run| (&run.why, &run.note)).collect::<Vec<_>>());
    let rest: Vec<&Run> = told.iter().filter(|run| run.why == "github").collect();
    assert_eq!(rest.len(), 1);
    assert!(rest[0].note.as_deref().is_some_and(|note| note.starts_with("35 more pull requests")), "{:?}", rest[0].note);
    assert!(engine.runs().len() <= 6, "the history is not filled by one look: {}", engine.runs().len());
}

#[test]
fn a_gh_that_cannot_answer_is_told_in_the_history_once_and_again_when_the_cause_changes_or_it_went_well_between() {
    let mut engine = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub::default();
    engine.step(T0, &mut host);
    let signed_out = || heard(PrEvent::Opened, Err(trouble("gh_signed_out", "gh is not signed in: run gh auth login")));
    for at in [1, 61, 121] {
        host.heard = vec![signed_out()];
        engine.step(T0 + at, &mut host);
    }
    let told = skipped(&engine);
    assert_eq!(told.len(), 1, "the same cause at each look is told once: {:?}", told.iter().map(|run| &run.note).collect::<Vec<_>>());
    assert_eq!((told[0].why.as_str(), told[0].note.as_deref()), ("github", Some("gh is not signed in: run gh auth login")));
    // Another cause is told too.
    host.heard = vec![heard(PrEvent::Opened, Err(trouble("gh_unreachable", "cannot reach GitHub")))];
    engine.step(T0 + 181, &mut host);
    assert_eq!(skipped(&engine).len(), 2);
    // A look that went well clears it: the same cause after it is told again.
    host.heard = vec![heard(PrEvent::Opened, Ok(vec![]))];
    engine.step(T0 + 241, &mut host);
    host.heard = vec![heard(PrEvent::Opened, Err(trouble("gh_unreachable", "cannot reach GitHub")))];
    engine.step(T0 + 301, &mut host);
    assert_eq!(skipped(&engine).len(), 3);
    assert!(host.started.is_empty(), "a trouble starts no run");
}

#[test]
fn github_is_asked_once_a_minute_and_the_host_lets_go_of_what_it_knew_when_nothing_is_waited_for() {
    let mut engine = engine(&on_github("review", "pr_opened", REVIEWER));
    let mut host = Hub::default();
    for at in [0, 1, 30, 59] {
        engine.step(T0 + at, &mut host);
    }
    assert_eq!(host.asked.len(), 1, "asked once in the first minute");
    engine.step(T0 + 60, &mut host);
    assert_eq!(host.asked.len(), 2);
    engine.step(T0 + 119, &mut host);
    assert_eq!(host.asked.len(), 2);
    // The Automation is taken out of the file: the next time it is asked, there is nothing to wait for, and the host is told so.
    engine.reload(Config::parse("").unwrap(), T0 + 120);
    engine.step(T0 + 121, &mut host);
    assert_eq!(host.asked.len(), 3);
    assert_eq!(host.asked[2], Vec::<Watch>::new());
    // A clock that is set back asks again at once.
    engine.step(T0 - 3600, &mut host);
    assert_eq!(host.asked.len(), 4);
}

#[test]
fn an_entry_that_waits_for_github_needs_a_project_here_and_is_refused_without_one() {
    let table = [
        ("when = \"on github pr_opened\"\nagent = \"claude\"\ntz = \"UTC\"", "project"),
        ("when = \"on github pr_opened\"\nagent = \"claude\"\nproject = \"  \"\ntz = \"UTC\"", "project"),
        ("when = \"on github review_requested\"\nagent = \"claude\"\nproject = \"/tmp\"\nmachine = \"build\"\ntz = \"UTC\"", "another one"),
    ];
    for (body, said) in table {
        let config = Config::parse(&format!("[[schedule]]\nname = \"review\"\n{body}\n")).unwrap();
        assert!(config.schedules.list.is_empty(), "{body}");
        assert_eq!(config.schedules.problems.len(), 1, "{body}: {:?}", config.schedules.problems);
        assert!(config.schedules.problems[0].contains(said), "{:?}", config.schedules.problems);
    }
    // A time needs no project, as it did not: only what waits for GitHub does.
    let config = Config::parse("[[schedule]]\nname = \"clock\"\nwhen = \"every 1h\"\nagent = \"claude\"\ntz = \"UTC\"\n").unwrap();
    assert_eq!((config.schedules.list.len(), config.schedules.problems.len()), (1, 0));
}

#[test]
fn what_is_waited_for_is_asked_by_folder_once_and_what_is_asked_already_is_not_asked_again() {
    let at = |folder: &str, event| Watch { folder: folder.to_string(), event };
    let watches = [at("/a", PrEvent::Opened), at("/b", PrEvent::Opened), at("/a", PrEvent::ChecksFailed), at("/a", PrEvent::Opened)];
    let mut listening = Listening::default();
    assert_eq!(
        listening.begin(&watches, T0),
        vec![("/a".to_string(), vec![PrEvent::Opened, PrEvent::ChecksFailed]), ("/b".to_string(), vec![PrEvent::Opened])],
        "one question for each folder, with each event once"
    );
    assert_eq!(listening.begin(&watches, T0 + 60), vec![], "a folder that has not answered is not asked again");
    listening.end("/a", vec![said_in_tests(PrEvent::Opened, "[]"), said_in_tests(PrEvent::ChecksFailed, "[]")]);
    assert_eq!(listening.begin(&watches, T0 + 120), vec![("/a".to_string(), vec![PrEvent::Opened, PrEvent::ChecksFailed])], "the one that answered is asked again, and the other is still out");
    // A thread that never answered does not keep a folder from being asked for ever: `/b` was asked at T0, `/a` at T0 + 120.
    assert_eq!(listening.begin(&watches, T0 + 610), vec![("/b".to_string(), vec![PrEvent::Opened])], "/b, after ten minutes, and not /a, which was asked 490 seconds ago");
    // A look that could not be started frees the folder at once.
    listening.abandon("/a");
    assert_eq!(listening.begin(&watches, T0 + 611), vec![("/a".to_string(), vec![PrEvent::Opened, PrEvent::ChecksFailed])]);
}

#[test]
fn what_gh_said_is_news_by_the_look_before_it_and_what_is_not_waited_for_any_more_is_forgotten() {
    let at = |event| Watch { folder: "/a".to_string(), event };
    let mut listening = Listening::default();
    let heard_after = |listening: &mut Listening, printed: &str| {
        listening.end("/a", vec![said_in_tests(PrEvent::Opened, printed)]);
        listening.take()
    };
    listening.begin(&[at(PrEvent::Opened)], T0);
    assert_eq!(heard_after(&mut listening, r#"[{"number":1}]"#), vec![Heard { folder: "/a".to_string(), event: PrEvent::Opened, outcome: Ok(vec![]) }], "the first look is only what is there");
    listening.begin(&[at(PrEvent::Opened)], T0 + 60);
    assert_eq!(heard_after(&mut listening, r#"[{"number":2},{"number":1}]"#)[0].outcome, Ok(vec![2]));
    assert!(listening.take().is_empty(), "what was taken is gone");
    // Nobody waits for it for one round: it is forgotten, and when it is waited for again the first look is only what is there.
    listening.begin(&[], T0 + 120);
    listening.begin(&[at(PrEvent::Opened)], T0 + 180);
    assert_eq!(heard_after(&mut listening, r#"[{"number":3},{"number":2},{"number":1}]"#)[0].outcome, Ok(vec![]));
}

#[test]
fn the_name_of_a_run_that_a_pull_request_started_is_read_back_and_nothing_else_is_taken_for_one() {
    for event in PrEvent::ALL {
        for number in [1, 12, 99_999, u64::MAX] {
            assert_eq!(pull_request_of(&why_of(event, number)), Some((event, number)));
        }
    }
    for why in [
        "",
        "github",
        "github ",
        "github pr_opened",
        "github pr_opened #",
        "github pr_opened #x",
        "github pr_opened #-1",
        "github pr_opened #1 #2",
        "github pr_opened #1 && rm -rf ~",
        "github pr_opened #99999999999999999999",
        "github  pr_opened #1",
        "github pr_closed #1",
        "GITHUB pr_opened #1",
        "schedule",
        "file_changed",
        "agent_done",
        "manual",
    ] {
        assert_eq!(pull_request_of(why), None, "{why:?}");
    }
}

#[test]
fn a_name_that_is_no_pull_request_adds_nothing_to_what_the_agent_is_told() {
    let config = Config::parse(&on_github("review", "pr_opened", REVIEWER)).unwrap();
    let schedule = &config.schedules.list[0];
    for why in ["schedule", "manual", "github", "github pr_opened #1 && rm -rf ~", "github pr_opened #-1"] {
        let job = super::github::with_event(job_for(schedule, 1).unwrap(), schedule, why);
        assert_eq!(job.prompt.as_deref(), Some("Review the pull request."), "{why:?}");
    }
}
