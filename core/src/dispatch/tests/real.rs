//! The world as it is, against stand-ins: the settings read as the person wrote them, a folder judged by what git says of it, a start made by a program of its own that records how it was
//! called, and another Computer that answers (or does not) through a link that a test holds. Nothing here runs an agent, reads an account or reaches a Computer.

use super::super::drive::{Ask, Computers, Sent};
use super::super::facts::{AgentFacts, Doing, Facts, Seen, Standing, Worker};
use super::super::ledger::{Order, Sending, Store};
use super::super::real::{self, Link, Ran, World};
use super::super::ACK_WAIT;
use crate::config::Config;
use crate::far::{Question, Told};
use crate::testkit::small::{git_ok, status};
use crate::wire::{AgentState, PaneInfo, PaneStatus};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn order_in(folder: &str) -> Order {
    Order {
        words: words(&["claude", "--model", "x"]),
        name: Some("rev".to_string()),
        prompt: Some("Do it".to_string()),
        model: Some("fast".to_string()),
        notify: Some("stuck".to_string()),
        same_folder: true,
        terminal: false,
        folder: folder.to_string(),
    }
}

/// A project of one commit in a folder of the test's own, and its path. What is in the commit says the test's name, so that two projects made in the same second are not one commit.
fn project(name: &str) -> PathBuf {
    let repo = crate::testkit::scratch::fresh(&format!("dispatch-{name}")).join("app");
    std::fs::create_dir_all(&repo).unwrap();
    git_ok(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), format!("one of {name}")).unwrap();
    git_ok(&repo, &["add", "a.txt"]);
    git_ok(&repo, &["commit", "-q", "-m", &format!("first of {name}")]);
    repo
}

fn has_pair(args: &[String], first: &str, second: &str) -> bool {
    args.windows(2).any(|pair| pair[0] == first && pair[1] == second)
}

fn head_of(repo: &Path) -> String {
    git_ok(repo, &["rev-parse", "HEAD"])
}

// ---- what the person allowed -------------------------------------------------------------------------------------------------

#[test]
fn the_computers_that_the_person_listed_are_allowed_in_the_order_written_once_each() {
    let config = Config::parse(
        r#"
[[orchestration.computer]]
name = " devbox "
workers = 2
folders = ["/work/app", "  "]

[[orchestration.computer]]
name = "devbox"
workers = 9

[[orchestration.computer]]
name = "  "

[[orchestration.computer]]
name = "mini"
"#,
    )
    .unwrap();
    let allowed = real::allowances(&config);
    let names: Vec<&str> = allowed.iter().map(|allowance| allowance.name.as_str()).collect();
    assert_eq!(names, ["devbox", "mini"], "the first of a name counts, and one with no name is not a Computer");
    assert_eq!((allowed[0].workers, allowed[0].folders.clone()), (2, vec!["/work/app".to_string()]));
    assert_eq!((allowed[1].workers, allowed[1].folders.len()), (1, 0), "a Computer that does not say how many takes one");
}

#[test]
fn one_machine_written_with_other_capitals_is_one_computer_with_the_limit_that_came_first() {
    let config = Config::parse(
        r#"
[[orchestration.computer]]
name = "Mini"
workers = 1

[[orchestration.computer]]
name = "mini"
workers = 5

[[orchestration.computer]]
name = "minimal"
"#,
    )
    .unwrap();
    let allowed: Vec<(String, u32)> = real::allowances(&config).into_iter().map(|allowance| (allowance.name, allowance.workers)).collect();
    assert_eq!(allowed, [("Mini".to_string(), 1), ("minimal".to_string(), 1)], "the settings find one machine for both, and a name that only begins like it is another");
}

#[test]
fn a_config_that_lists_no_computer_allows_none() {
    assert!(real::allowances(&Config::default()).is_empty());
    assert!(real::allowances(&Config::parse("[orchestration]\nmax_children = 3\n").unwrap()).is_empty());
}

#[test]
fn a_computer_that_is_taken_back_with_no_workers_stays_in_the_file_and_is_allowed_none() {
    let config = Config::parse("[[orchestration.computer]]\nname = \"devbox\"\nworkers = 0\n").unwrap();
    let allowed = real::allowances(&config);
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].workers, 0);
}

// ---- what a folder is --------------------------------------------------------------------------------------------------------

#[test]
fn a_folder_is_known_by_the_commit_its_history_begins_with_and_not_by_its_name() {
    let repo = project("seen");
    let first = head_of(&repo);
    assert_eq!(real::seen_of(&repo), Seen::Repo { first: first.clone(), head: first.clone(), dirty: false });
    // A clone is the same project, wherever it is and whatever it is called.
    let there = repo.parent().unwrap().join("copy");
    git_ok(repo.parent().unwrap(), &["clone", "-q", repo.to_str().unwrap(), there.to_str().unwrap()]);
    assert_eq!(real::seen_of(&there), real::seen_of(&repo));
    // Another project in a folder of the same name is not it.
    let other = project("seen-other");
    let Seen::Repo { first: other_first, .. } = real::seen_of(&other) else { panic!("{:?}", real::seen_of(&other)) };
    assert_eq!(other.file_name(), repo.file_name(), "the same name");
    assert_ne!(other_first, first, "and another project");
}

#[test]
fn a_folder_that_moved_on_or_has_changes_says_so() {
    let repo = project("moved");
    let first = head_of(&repo);
    std::fs::write(repo.join("a.txt"), "two").unwrap();
    git_ok(&repo, &["commit", "-q", "-a", "-m", "second"]);
    let head = head_of(&repo);
    assert_ne!(head, first);
    assert_eq!(real::seen_of(&repo), Seen::Repo { first: first.clone(), head: head.clone(), dirty: false }, "the history begins where it did");
    std::fs::write(repo.join("a.txt"), "three").unwrap();
    assert_eq!(real::seen_of(&repo), Seen::Repo { first, head, dirty: true });
}

#[test]
fn a_folder_that_is_not_there_or_is_no_project_is_told_as_that() {
    let root = crate::testkit::scratch::fresh("dispatch-not-a-project");
    assert_eq!(real::seen_of(&root.join("nothing")), Seen::Missing);
    assert_eq!(real::seen_of(&root), Seen::NotRepo);
    std::fs::write(root.join("file"), "x").unwrap();
    assert_eq!(real::seen_of(&root.join("file")), Seen::NotRepo);
}

#[test]
fn what_new_work_asks_is_read_from_the_folder_of_the_manager() {
    let repo = project("need");
    let first = head_of(&repo);
    let need = real::need_of(&order_in(repo.to_str().unwrap()));
    assert_eq!(need.agent, "claude");
    assert_eq!(need.model.as_deref(), Some("fast"));
    let project = need.project.expect("a git folder is a project");
    assert_eq!((project.name.as_str(), project.first.as_str(), project.head.as_str(), project.dirty), ("app", first.as_str(), first.as_str(), false));
    // A folder that is no project asks for none: no other Computer can be shown to hold it.
    assert!(real::need_of(&order_in("/nowhere/at/all")).project.is_none());
}

#[test]
fn a_program_is_named_by_its_first_word_without_its_folder_or_extension() {
    assert_eq!(real::program_of(&words(&["/usr/local/bin/claude", "--x"])), "claude");
    assert_eq!(real::program_of(&words(&["omp"])), "omp");
    assert_eq!(real::program_of(&words(&["claude.exe", "-p"])), "claude");
    assert_eq!(real::program_of(&[]), "");
}

#[test]
fn a_command_that_is_one_word_is_the_command_line_and_the_program_is_the_first_word_of_that_line() {
    // A Manager's tool gives the command as one text, as it is typed in a terminal (`agents::command_line` runs it as such): the agent that a Computer must have is its program.
    assert_eq!(real::program_of(&words(&["claude --verbose"])), "claude");
    assert_eq!(real::program_of(&words(&["codex --model x --add-dir /tmp/y"])), "codex");
    assert_eq!(real::program_of(&words(&["FOO=1 aider -v"])), "aider", "a setting that comes before the program is not the program");
    assert_eq!(real::program_of(&words(&["/usr/local/bin/claude --resume"])), "claude");
    assert_eq!(real::program_of(&words(&["  "])), "");
    // Several words are the program and what it is given, one word each: the first is the program, whatever it holds.
    assert_eq!(real::program_of(&words(&["claude", "--model", "x y"])), "claude");
}

#[test]
fn an_agent_that_is_not_there_has_no_account_and_nothing_to_spend() {
    let home = crate::testkit::scratch::fresh("dispatch-no-agent");
    let there = real::agent_facts_in("claude", None, &|_| true, &home, 1_000);
    assert!(there.found && !there.spent && there.models.is_none(), "{there:?}");
    let not_there = real::agent_facts_in("claude", None, &|_| false, &home, 1_000);
    assert_eq!(not_there, AgentFacts { found: false, account: None, spent: false, models: None });
}

#[test]
fn panes_stand_as_the_computer_says_and_a_pane_that_is_gone_is_in_no_list() {
    let ended = PaneInfo { exited: Some(0), ..crate::wire::pane_info_for_test(8) };
    let done = PaneInfo { status: Some(status(AgentState::Done)), ..crate::wire::pane_info_for_test(9) };
    let working = PaneInfo { status: Some(status(AgentState::Working)), ..crate::wire::pane_info_for_test(7) };
    let panes = vec![working, ended, done];
    let standing = real::standing_among(&panes, &[7, 8, 9, 10]);
    assert_eq!(standing, vec![(7, Standing::AtWork), (8, Standing::Over), (9, Standing::Over)]);
}

// ---- the start ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_start_here_is_the_usual_start_with_the_key_of_the_assignment_and_the_wake_of_its_manager() {
    let sending = Sending { id: "dsp-1".to_string(), computer: None, folder: None, manager: 7, order: order_in("/home/me/app") };
    assert_eq!(
        real::start_args(&sending),
        words(&[
            "agent", "start", "--json", "--idem", "dsp-1", "--name", "rev", "--cwd", "/home/me/app", "--model", "fast", "--prompt", "Do it", "--notify", "stuck", "--same-folder", "--",
            "claude", "--model", "x"
        ])
    );
}

#[test]
fn a_start_on_another_computer_names_it_and_its_folder_and_leaves_the_wake_to_its_own_manager() {
    let sending = Sending { id: "dsp-1".to_string(), computer: Some("devbox".to_string()), folder: Some("/work/app".to_string()), manager: 7, order: order_in("/home/me/app") };
    let args = real::start_args(&sending);
    assert_eq!(args[..7], words(&["agent", "start", "--json", "--idem", "dsp-1", "--machine", "devbox"])[..]);
    assert!(has_pair(&args, "--cwd", "/work/app"), "the folder there, not the one here: {args:?}");
    assert!(!args.iter().any(|word| word == "--notify"), "a pane there has no Manager here to wake: {args:?}");
    assert!(!args.iter().any(|word| word == "/home/me/app"), "{args:?}");
}

#[test]
fn what_the_work_says_after_the_dashes_stays_text_whatever_it_looks_like() {
    let mut order = order_in("/home/me/app");
    order.words = words(&["claude", "--machine", "elsewhere", "--anywhere"]);
    order.prompt = Some("--help".to_string());
    let args = real::start_args(&Sending { id: "dsp-1".to_string(), computer: None, folder: None, manager: 0, order });
    let dashes = args.iter().position(|word| word == "--").expect("the dashes");
    assert_eq!(args[dashes + 1..], words(&["claude", "--machine", "elsewhere", "--anywhere"])[..]);
    assert!(has_pair(&args[..dashes], "--prompt", "--help"));
}

#[test]
fn how_a_start_ended_says_what_it_came_to_and_only_a_clean_no_is_a_refusal() {
    let ended = |code: Option<i32>, out: &str, err: &str| Ran::Ended { code, out: out.to_string(), err: err.to_string() };
    assert_eq!(real::sent_from(ended(Some(0), "{\"pane\": 7}\n", "")), Sent::Pane(7));
    assert_eq!(real::sent_from(ended(Some(0), "note: Worktree made\n12\n", "")), Sent::Pane(12), "the pane number alone, as a plain start prints it");
    assert_eq!(real::sent_from(ended(Some(5), "", "cursio: refused: a worker may not start workers\n")), Sent::Refused("refused: a worker may not start workers".to_string()));
    assert!(matches!(real::sent_from(Ran::NotStarted("no such file".to_string())), Sent::Refused(why) if why.contains("no such file")), "nothing was started: a clean no");
    // Everything else may have been made before it ended: it is held, not retried.
    assert!(matches!(real::sent_from(ended(Some(0), "", "cursio: odd")), Sent::Lost(why) if why.contains("no pane") && why.contains("odd")));
    assert!(matches!(real::sent_from(ended(Some(1), "", "cursio: the link broke")), Sent::Lost(why) if why.contains("1") && why.contains("the link broke")));
    assert!(matches!(real::sent_from(ended(None, "", "")), Sent::Lost(why) if why.contains("signal")));
    assert!(matches!(real::sent_from(Ran::TimedOut), Sent::Lost(why) if why.contains("90")));
}

#[test]
fn a_start_that_is_given_longer_than_the_ledger_waits_would_be_held_while_it_is_still_made() {
    assert!(Duration::from_secs(ACK_WAIT) > real::SEND_WITHIN, "the program that makes a start has its answer or its end before the ledger holds the start for the person");
}

#[cfg(unix)]
mod programs {
    use super::*;
    use crate::testkit::computers::Stand;

    /// A world whose Cursio is the stand-in `script`: it runs where a real start would, and no Computer is reached.
    fn world_with(stand: &Stand, script: &str) -> World {
        let program = stand.program("cursio", script);
        World::with(PathBuf::from(program), Store::at(crate::testkit::scratch::fresh("dispatch-world").join("assignments.json")), Box::new(Silent))
    }

    /// A link to nowhere: every Computer is out of reach.
    struct Silent;

    impl Link for Silent {
        fn ask(&self, _: &str, _: Question) -> Result<Told, String> {
            Err("it does not answer".to_string())
        }

        fn panes(&self, _: &str) -> Option<Vec<PaneInfo>> {
            None
        }
    }

    #[test]
    fn a_start_runs_the_program_with_the_words_of_the_start_and_the_pane_of_its_manager() {
        let stand = Stand::new("dispatch-send");
        let log = crate::testkit::scratch::fresh("dispatch-send-log").join("log");
        let script = format!("printf '%s\\n' \"${{CURSIO_PANE-unset}}\" \"$@\" > {}\necho '{{\"pane\": 7}}'", log.display());
        let world = world_with(&stand, &script);
        let sending = Sending { id: "dsp-1".to_string(), computer: None, folder: None, manager: 4, order: order_in("/home/me/app") };
        assert_eq!(world.send(&sending), Sent::Pane(7));
        let said = std::fs::read_to_string(&log).unwrap();
        let said: Vec<&str> = said.lines().collect();
        assert_eq!(said[0], "4", "the start is made for the Manager's pane, so that its caps and its power are the ones that judge it");
        assert_eq!(said[1..], real::start_args(&sending).iter().map(String::as_str).collect::<Vec<_>>()[..]);
        // A caller with no pane is no Manager's: the program is not told one, whatever this process has.
        assert_eq!(world.send(&Sending { manager: 0, ..sending }), Sent::Pane(7));
        assert_eq!(std::fs::read_to_string(&log).unwrap().lines().next(), Some("unset"));
    }

    #[test]
    fn a_start_that_the_program_refuses_is_a_clean_no_and_one_that_it_breaks_in_is_held() {
        let stand = Stand::new("dispatch-refused");
        let sending = Sending { id: "dsp-2".to_string(), computer: None, folder: None, manager: 4, order: order_in("/home/me/app") };
        let refusing = world_with(&stand, "echo 'cursio: refused: six workers are at work' 1>&2\nexit 5");
        assert_eq!(refusing.send(&sending), Sent::Refused("refused: six workers are at work".to_string()));
        let breaking = world_with(&stand, "echo 'cursio: the connection broke' 1>&2\nexit 1");
        assert!(matches!(breaking.send(&sending), Sent::Lost(why) if why.contains("the connection broke")));
    }

    #[test]
    fn a_start_that_cannot_be_run_at_all_is_a_clean_no() {
        let world = World::with(PathBuf::from("/nonexistent/cursio"), Store::at(crate::testkit::scratch::fresh("dispatch-nowhere").join("assignments.json")), Box::new(Silent));
        let sending = Sending { id: "dsp-3".to_string(), computer: None, folder: None, manager: 4, order: order_in("/home/me/app") };
        assert!(matches!(world.send(&sending), Sent::Refused(why) if why.contains("could not be run")));
    }

    #[test]
    fn a_command_that_takes_too_long_is_ended_and_said_so() {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "sleep 30"]);
        let began = std::time::Instant::now();
        assert!(matches!(real::run_child(command, Duration::from_millis(300)), Ran::TimedOut));
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "it was ended, not waited for");
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "echo out; echo err 1>&2; exit 3"]);
        assert!(matches!(real::run_child(command, Duration::from_secs(30)), Ran::Ended { code: Some(3), out, err } if out == "out\n" && err == "err\n"));
    }
}

// ---- another Computer --------------------------------------------------------------------------------------------------------

/// A link that answers as it was told, and keeps what it was asked.
struct Canned {
    told: Result<Told, String>,
    panes: Option<Vec<PaneInfo>>,
    asked: Mutex<Vec<(String, Question)>>,
    panes_asked: Mutex<u32>,
}

impl Canned {
    fn new(told: Result<Told, String>, panes: Option<Vec<PaneInfo>>) -> Canned {
        Canned { told, panes, asked: Mutex::new(Vec::new()), panes_asked: Mutex::new(0) }
    }
}

impl Link for std::sync::Arc<Canned> {
    fn ask(&self, computer: &str, question: Question) -> Result<Told, String> {
        self.asked.lock().unwrap().push((computer.to_string(), question));
        self.told.clone()
    }

    fn panes(&self, _: &str) -> Option<Vec<PaneInfo>> {
        *self.panes_asked.lock().unwrap() += 1;
        self.panes.clone()
    }
}

fn world_over(link: &std::sync::Arc<Canned>) -> World {
    World::with(PathBuf::from("/nonexistent/cursio"), Store::at(crate::testkit::scratch::fresh("dispatch-link").join("assignments.json")), Box::new(link.clone()))
}

fn said(fit: Facts) -> Result<Told, String> {
    Ok(Told { fit: Some(fit), ..Told::default() })
}

#[test]
fn another_computer_is_asked_the_fit_question_with_the_folders_and_the_agent_and_nothing_else() {
    let link = std::sync::Arc::new(Canned::new(said(Facts { working: Some(0), limit: Some(2), ..Facts::default() }), None));
    let world = world_over(&link);
    let folders = words(&["/work/app"]);
    let facts = world.look(Some("devbox"), &Ask { folders: &folders, agent: "claude", panes: &[] });
    assert_eq!((facts.working, facts.limit, facts.down), (Some(0), Some(2), None));
    let asked = link.asked.lock().unwrap().clone();
    assert_eq!(asked, vec![("devbox".to_string(), Question::Fit { dirs: folders, agent: "claude".to_string() })]);
    assert_eq!(*link.panes_asked.lock().unwrap(), 0, "its panes are looked at only when some are asked about");
}

#[test]
fn a_computer_that_does_not_answer_is_down_and_never_room() {
    let link = std::sync::Arc::new(Canned::new(Err("timed out".to_string()), None));
    let facts = world_over(&link).look(Some("devbox"), &Ask { folders: &[], agent: "claude", panes: &[] });
    assert!(facts.down.as_deref().is_some_and(|why| why.contains("timed out")), "{facts:?}");
    assert_eq!((facts.working, facts.limit), (None, None));
}

#[test]
fn a_computer_of_an_older_cursio_says_it_cannot_be_asked_and_is_not_taken_for_free() {
    let told = Told { error: Some("unknown op `fit`".to_string()), ..Told::default() };
    let link = std::sync::Arc::new(Canned::new(Ok(told), None));
    let facts = world_over(&link).look(Some("devbox"), &Ask { folders: &[], agent: "claude", panes: &[] });
    assert!(facts.down.as_deref().is_some_and(|why| why.contains("newer Cursio") && why.contains("unknown op")), "{facts:?}");
}

#[test]
fn the_panes_of_another_computer_are_asked_for_when_workers_there_are_counted() {
    let working = PaneInfo { status: Some(status(AgentState::Working)), ..crate::wire::pane_info_for_test(7) };
    let link = std::sync::Arc::new(Canned::new(said(Facts { working: Some(1), limit: Some(2), ..Facts::default() }), Some(vec![working])));
    let facts = world_over(&link).look(Some("devbox"), &Ask { folders: &[], agent: "", panes: &[7, 8] });
    assert_eq!(facts.panes, Some(vec![(7, Standing::AtWork)]), "pane 8 is gone and is in no list");
    assert_eq!(*link.panes_asked.lock().unwrap(), 1);
    // A Computer whose session server cannot be asked does not say how its panes stand: none of its workers is taken for over.
    let silent = std::sync::Arc::new(Canned::new(said(Facts::default()), None));
    assert_eq!(world_over(&silent).look(Some("devbox"), &Ask { folders: &[], agent: "", panes: &[7] }).panes, None);
}

#[test]
fn the_fit_question_and_its_answer_cross_the_wire_and_an_older_answer_has_no_fit() {
    let asked = Question::Fit { dirs: words(&["/work/app"]), agent: "claude".to_string() };
    let wire = serde_json::to_string(&asked).unwrap();
    assert!(wire.contains("\"op\":\"fit\""), "{wire}");
    assert_eq!(serde_json::from_str::<Question>(&wire).unwrap(), asked);
    let facts = Facts {
        at: 0,
        down: None,
        working: Some(1),
        limit: Some(2),
        folders: vec![super::super::facts::Folder { path: "/work/app".to_string(), seen: Seen::Repo { first: "a".to_string(), head: "b".to_string(), dirty: false } }],
        agent: Some(AgentFacts { found: true, account: Some("work".to_string()), spent: false, models: None }),
        panes: None,
        server: None,
        workers: None,
        agent_in_folders: vec![("/work/app".to_string(), AgentFacts { found: true, account: Some("work".to_string()), spent: false, models: None })],
    };
    let told = Told { id: 3, fit: Some(facts), ..Told::default() };
    assert_eq!(serde_json::from_str::<Told>(&serde_json::to_string(&told).unwrap()).unwrap(), told);
    let older: Told = serde_json::from_str("{\"id\":3,\"error\":\"unknown op\"}").unwrap();
    assert!(older.fit.is_none());
    // The agent for each folder is a field that an older Cursio does not know and one that it does not say: neither stops the other from reading, and nothing is added to what it reads when nothing is said.
    let said_before: Facts = serde_json::from_str("{\"at\":0,\"folders\":[],\"agent\":{\"found\":true}}").unwrap();
    assert!(said_before.agent_in_folders.is_empty() && said_before.agent.is_some());
    assert!(!serde_json::to_string(&Facts::default()).unwrap().contains("agent_in_folders"));
}

#[test]
fn the_agent_is_said_for_each_folder_that_holds_a_project_and_the_first_of_them_is_the_agent_of_the_computer() {
    let folder = |path: &str, seen: Seen| super::super::facts::Folder { path: path.to_string(), seen };
    let repo = |first: &str| Seen::Repo { first: first.to_string(), head: "h".to_string(), dirty: false };
    let folders = vec![folder("/gone", Seen::Missing), folder("/plain", Seen::NotRepo), folder("/a", repo("1")), folder("/b", repo("2"))];
    let said = |path: Option<&Path>| AgentFacts { found: true, account: path.map(|path| format!("acct{}", path.display())), spent: false, models: None };
    let (first, by_folder) = super::super::facts::agents_by_folder(&folders, &said);
    let accounts: Vec<(&str, Option<&str>)> = by_folder.iter().map(|(path, agent)| (path.as_str(), agent.account.as_deref())).collect();
    assert_eq!(accounts, [("/a", Some("acct/a")), ("/b", Some("acct/b"))], "a folder that holds no project has none of its own");
    assert_eq!(first.account.as_deref(), Some("acct/a"), "what an older Cursio reads is the first folder's");
    // With no project among the folders, the agent is said for no folder.
    let (none, empty) = super::super::facts::agents_by_folder(&folders[..2], &said);
    assert!(empty.is_empty());
    assert_eq!(none.account, None);
}

/// A link that lists its panes with the run of the session server that listed them, or without a run.
struct Sighted {
    run: Option<u64>,
    panes: Vec<PaneInfo>,
}

impl Link for Sighted {
    fn ask(&self, _: &str, _: Question) -> Result<Told, String> {
        said(Facts::default())
    }

    fn panes(&self, _: &str) -> Option<Vec<PaneInfo>> {
        Some(self.panes.clone())
    }

    fn sight(&self, _: &str) -> Option<(Option<u64>, Vec<PaneInfo>)> {
        Some((self.run, self.panes.clone()))
    }
}

fn saying(state: AgentState, message: Option<&str>) -> PaneInfo {
    PaneInfo { status: Some(PaneStatus { message: message.map(str::to_string), serial: 3, ..status(state) }), pid: 4321, ..crate::wire::pane_info_for_test(7) }
}

#[test]
fn what_a_worker_says_is_listed_only_over_a_link_that_says_which_run_of_the_server_answered() {
    let world = |run| World::with(PathBuf::from("/nonexistent/cursio"), Store::at(crate::testkit::scratch::fresh("dispatch-sight").join("assignments.json")), Box::new(Sighted { run, panes: vec![saying(AgentState::Waiting, Some("Which branch?"))] }));
    let asked = Ask { folders: &[], agent: "", panes: &[7, 8] };
    let sure = world(Some(41)).look(Some("devbox"), &asked);
    assert_eq!(sure.server, Some(41));
    assert_eq!(sure.workers, Some(vec![Worker { pane: 7, pid: 4321, doing: Some(Doing::Asking), serial: 3, said: Some("Which branch?".to_string()), ended: None }]), "pane 8 is gone and is in no list");
    assert_eq!(sure.panes, Some(vec![(7, Standing::AtWork)]));
    let unsure = world(None).look(Some("devbox"), &asked);
    assert_eq!((unsure.server, unsure.workers), (None, None), "a link that does not say its run is not confirmed, and nothing is followed over it");
    assert_eq!(unsure.panes, Some(vec![(7, Standing::AtWork)]), "it still says how the places stand");
}

#[test]
fn a_workers_words_are_one_line_with_the_secrets_taken_out_and_its_state_is_the_one_it_said() {
    let among = |info: PaneInfo| real::workers_among(&[info], &[7]).remove(0);
    assert_eq!(among(saying(AgentState::Working, None)).doing, Some(Doing::Working));
    assert_eq!(among(saying(AgentState::Waiting, None)).doing, Some(Doing::Asking));
    assert_eq!(among(saying(AgentState::Done, None)).doing, Some(Doing::Finished));
    assert_eq!(among(saying(AgentState::Error, None)).doing, Some(Doing::Failed));
    assert_eq!(among(saying(AgentState::Waiting, Some("\n  Which branch?  \nA second line that a Manager does not need."))).said.as_deref(), Some("Which branch?"));
    let secret = among(saying(AgentState::Waiting, Some("May I use Bearer sk-secret0123456789abcdefghijklmnop for it?")));
    assert!(secret.said.as_deref().is_some_and(|said| !said.contains("sk-secret")), "{secret:?}");
    let long = among(saying(AgentState::Waiting, Some(&"\u{e9}".repeat(500))));
    assert!(long.said.as_deref().is_some_and(|said| said.chars().count() <= 200), "cut at a whole character: {long:?}");
    let silent = PaneInfo { status: None, ..crate::wire::pane_info_for_test(7) };
    assert_eq!(among(silent).doing, None, "a pane whose program said nothing is not taken for anything");
    let ended = PaneInfo { exited: Some(3), ..crate::wire::pane_info_for_test(7) };
    assert_eq!(among(ended).ended, Some(3));
    assert!(real::workers_among(&[], &[7]).is_empty(), "a pane that is not listed is gone");
}

#[test]
fn a_line_for_a_manager_is_typed_only_into_a_pane_of_an_agent_and_never_into_a_shell() {
    use super::super::drive::Told as Handed;
    let bare = crate::wire::pane_info_for_test(7);
    assert!(matches!(real::may_be_told(&[], 7), Err(Handed::Gone(_))), "a pane that is closed is nobody to tell");
    assert!(matches!(real::may_be_told(std::slice::from_ref(&bare), 7), Err(Handed::Gone(why)) if why.contains("shell")), "what is typed into a shell runs there");
    assert!(real::may_be_told(&[PaneInfo { thread: true, ..bare.clone() }], 7).is_ok(), "a Thread");
    // Mended to the new fact: the mark of a Manager stays when its agent ends and the shell comes back, so it counts only with a program in front that is no shell (`manager_pane.rs` has the shell).
    assert!(real::may_be_told(&[PaneInfo { manager: true, process: "claude".into(), ..bare.clone() }], 7).is_ok(), "a pane marked as a Manager with its agent in front");
    assert!(real::may_be_told(&[PaneInfo { status: Some(status(AgentState::Working)), ..bare.clone() }], 7).is_ok(), "a program that has said how it stands");
    assert!(matches!(real::may_be_told(&[PaneInfo { thread: true, ..bare }], 8), Err(Handed::Gone(_))), "another number is another pane");
}
