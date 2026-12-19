//! A computer with two copies of one agent: the question about its plan goes to the selected copy, an answer that comes after another copy was selected is not the selected copy's and is let go of with
//! nothing said of it, and what the selected copy says, its refusal and its figures when it is asked again, is taken as its own. The copy is read by the rule that the Agents page reads the version by.
//! The programs are stand-ins that do nothing and are never run (`ask` answers what the test said), the shell is never asked (`shell_runs` says what it said), and no account, agent, network or window
//! is used.

use super::*;
#[cfg(unix)]
use crate::vendors::VendorId;

const NOW: i64 = 1_790_000_000;

/// What an agent told at `NOW`: the 5 hours reset in three, the week in three days.
fn told(five: f32, week: f32) -> Limits {
    let window = |used: f32, resets_in: i64| Some(Window { used, resets_at: NOW + resets_in });
    Limits { five_hour: window(five, 3 * 3600), week: window(week, 3 * 86_400), month: None, seen_at: NOW, plan: Some("pro".to_string()) }
}

/// The 5 hours that an answer says were used.
fn used(told: Option<Limits>) -> Option<f32> {
    told?.five_hour.map(|window| window.used)
}

/// The program `binary` in the two places of a computer that has two copies of it: the one that was selected when a question went out, and the one that is selected when its answer comes.
fn two(binary: &str) -> (PathBuf, PathBuf) {
    (PathBuf::from("/first/copy").join(binary), PathBuf::from("/second/copy").join(binary))
}

fn codex_refusal() -> codex_ask::Failure {
    codex_ask::Failure::Refused("no such method".to_string())
}

fn refusal() -> antigravity_ask::Failure {
    antigravity_ask::Failure::Refused("no such method".to_string())
}

/// Whether what the card says in the head of a failure is what the agent refused with.
fn said_refusal(ask: Ask) -> bool {
    matches!(ask, Ask::Failed(words) if words.contains("no such method"))
}

fn could(name: &str) -> bool {
    matches!(at_hand::outcome_of(name), Some(at_hand::Outcome::Could(_)))
}

#[test]
fn a_late_answer_of_the_copy_of_codex_that_went_out_first_is_let_go_of_and_what_was_told_before_stands() {
    let (first, second) = two("codex");
    let moves = source::moves_in_test(&[first.clone(), second.clone()]);
    let _answering = codex_ask::answer_in_test(Ok(told(61.0, 20.0)));
    // A reading from an earlier question is the account's, and no copy is the account.
    codex_ask::settle(Ok(told(40.0, 10.0)), NOW, OWN_LOGIN);
    assert_eq!(at_hand::outcome_of("Codex"), Some(at_hand::Outcome::Told));
    // The question went to the first copy, and the second is the selected one when its answer comes.
    assert!(codex_ask::ask_now("Codex"));
    assert_eq!(used(codex_ask::asked(NOW)), Some(40.0), "what the first copy said late is not taken");
    assert_eq!(at_hand::outcome_of("Codex"), None, "and what came of the question is not said of the copy that is selected now");
    assert_eq!(codex_ask::ask_state(), Ask::Idle, "no question is out any more, so a press asks the selected copy");
    // A refusal that comes late is let go of in the same way, and the failure is not put on the card.
    let _answering = codex_ask::answer_in_test(Err(codex_refusal()));
    moves.set(&[first, second]);
    assert!(codex_ask::ask_now("Codex"));
    assert_eq!(codex_ask::ask_state(), Ask::Idle, "the refusal of the first copy is not the second's");
    assert_eq!(at_hand::outcome_of("Codex"), None);
    assert_eq!(used(codex_ask::asked(NOW)), Some(40.0), "and the figures of the account stand");
}

#[test]
fn the_second_copy_of_codex_is_heard_in_its_own_words_when_it_refuses_and_when_it_is_asked_again() {
    let (_, second) = two("codex");
    let _moves = source::moves_in_test(&[second]);
    let _answering = codex_ask::answer_in_test(Err(codex_refusal()));
    assert!(codex_ask::ask_now("Codex"));
    assert!(said_refusal(codex_ask::ask_state()), "what the selected copy refused with is said");
    assert!(could("Codex"), "and is what came of the question");
    assert_eq!(codex_ask::asked(NOW), None, "nothing was told");
    // Asked again, the same copy answers: the failure goes, and its figures are what is shown.
    let _answering = codex_ask::answer_in_test(Ok(told(15.0, 5.0)));
    assert!(codex_ask::ask_now("Codex"));
    assert_eq!(codex_ask::ask_state(), Ask::Idle);
    assert_eq!(at_hand::outcome_of("Codex"), Some(at_hand::Outcome::Told));
    assert_eq!(used(codex_ask::asked(NOW)), Some(15.0));
}

#[test]
fn a_late_answer_of_the_first_copy_of_antigravity_is_let_go_of_and_the_second_is_heard_after_it() {
    let (first, second) = two("agy");
    let _moves = source::moves_in_test(&[first, second]);
    let _answering = antigravity_ask::answer_in_test(Ok(told(61.0, 20.0)));
    assert!(antigravity_ask::ask_now("Antigravity"));
    assert_eq!(antigravity_ask::asked(NOW), None, "what the first copy said late is not taken");
    assert_eq!(at_hand::outcome_of("Antigravity"), None);
    assert_eq!(antigravity_ask::ask_state(), Ask::Idle);
    // The second copy is the selected one on both looks now: its refusal is its own, and so are its figures when it is asked again.
    let _answering = antigravity_ask::answer_in_test(Err(refusal()));
    assert!(antigravity_ask::ask_now("Antigravity"));
    assert!(said_refusal(antigravity_ask::ask_state()));
    assert!(could("Antigravity"));
    let _answering = antigravity_ask::answer_in_test(Ok(told(15.0, 5.0)));
    assert!(antigravity_ask::ask_now("Antigravity"));
    assert_eq!(antigravity_ask::ask_state(), Ask::Idle);
    assert_eq!(at_hand::outcome_of("Antigravity"), Some(at_hand::Outcome::Told));
    assert_eq!(used(antigravity_ask::asked(NOW)), Some(15.0));
}

#[test]
fn a_late_answer_of_the_first_copy_of_cursor_agent_is_let_go_of_and_the_second_is_heard_after_it() {
    let (first, second) = two("cursor-agent");
    let _moves = source::moves_in_test(&[first, second]);
    let _here = cursor_ask::present_in_test();
    let _answering = cursor_ask::answer_in_test(Ok(told(61.0, 20.0)));
    assert!(cursor_ask::ask_now("Cursor Agent"));
    assert_eq!(cursor_ask::asked(NOW), None, "what the first copy said late is not taken");
    assert_eq!(at_hand::outcome_of("Cursor Agent"), None);
    assert_eq!(cursor_ask::ask_state(), Ask::Idle);
    let _answering = cursor_ask::answer_in_test(Err(refusal()));
    assert!(cursor_ask::ask_now("Cursor Agent"));
    assert!(said_refusal(cursor_ask::ask_state()));
    assert!(could("Cursor Agent"));
    let _answering = cursor_ask::answer_in_test(Ok(told(15.0, 5.0)));
    assert!(cursor_ask::ask_now("Cursor Agent"));
    assert_eq!(cursor_ask::ask_state(), Ask::Idle);
    assert_eq!(at_hand::outcome_of("Cursor Agent"), Some(at_hand::Outcome::Told));
    assert_eq!(used(cursor_ask::asked(NOW)), Some(15.0));
}

#[test]
fn a_late_answer_of_the_first_copy_of_omp_is_let_go_of_and_the_selected_one_is_asked_at_once_and_not_ten_minutes_later() {
    let omp = usage_ask::Which::Omp;
    let (first, second) = two("omp");
    let _moves = source::moves_in_test(&[first, second]);
    let _here = usage_ask::present_in_test(omp);
    let _answering = usage_ask::answer_in_test(omp, Ok(told(61.0, 20.0)));
    assert!(usage_ask::ask_now("omp"), "a press put the question to the first copy");
    assert_eq!(usage_ask::asked(omp, NOW), None, "what the first copy said late is not taken");
    assert_eq!(at_hand::outcome_of("omp"), None);
    assert_eq!(usage_ask::ask_state_for("omp"), Ask::Idle);
    // The end of that question was not counted: the window's own asking does not wait out `KEPT` for a copy that has not been asked.
    assert!(usage_ask::ask_if_due("omp"), "the selected copy is asked at the next tick");
    assert_eq!(used(usage_ask::asked(omp, NOW)), Some(61.0), "and what it says is taken");
    assert!(!usage_ask::ask_if_due("omp"), "and then it is waited for as any answer is");
    // The selected copy refuses when a press asks it again: its own refusal is said, and its figures replace it when it is asked once more.
    let _answering = usage_ask::answer_in_test(omp, Err(refusal()));
    assert!(usage_ask::ask_now("omp"));
    assert!(said_refusal(usage_ask::ask_state_for("omp")));
    assert!(could("omp"));
    let _answering = usage_ask::answer_in_test(omp, Ok(told(15.0, 5.0)));
    assert!(usage_ask::ask_now("omp"));
    assert_eq!(usage_ask::ask_state_for("omp"), Ask::Idle);
    assert_eq!(at_hand::outcome_of("omp"), Some(at_hand::Outcome::Told));
    assert_eq!(used(usage_ask::asked(omp, NOW)), Some(15.0));
}

/// The agents whose plan is asked of their own program.
#[cfg(unix)]
const ASKED: [VendorId; 5] = [VendorId::Codex, VendorId::Antigravity, VendorId::Cursor, VendorId::Grok, VendorId::Omp];

/// A computer with two copies of each of the programs that are asked, each in a folder of its own, and no other folder: where the shell has said nothing, the first of the folders has the copy that is
/// found.
#[cfg(unix)]
struct Copies {
    _alone: crate::testkit::programs_first::Alone,
    shells: crate::testkit::programs_first::First,
    folders: crate::testkit::programs_first::First,
}

#[cfg(unix)]
impl Copies {
    fn new() -> Copies {
        let names: Vec<&str> = ASKED.iter().map(|agent| agent.spec().tui_binary).collect();
        let alone = crate::testkit::programs_first::alone();
        // The folder that is made last is the first one that is looked in.
        let shells = crate::testkit::programs_first::with(&names);
        let folders = crate::testkit::programs_first::with(&names);
        Copies { _alone: alone, shells, folders }
    }

    /// The copy of `agent` in the first folder: what is found where the shell has said nothing.
    fn first_in_order(&self, agent: VendorId) -> PathBuf {
        self.folders.folder().join(agent.spec().tui_binary)
    }

    /// The copy of `agent` that a test says the shell runs.
    fn run_by_the_shell(&self, agent: VendorId) -> PathBuf {
        self.shells.folder().join(agent.spec().tui_binary)
    }
}

#[cfg(unix)]
#[test]
fn a_question_goes_to_the_copy_that_the_agents_page_reads_the_version_of_whichever_copy_the_shell_runs() {
    let copies = Copies::new();
    let page = |agent: VendorId| crate::agents::find(agent.spec().tui_binary, &crate::agents::search_dirs_within());
    for agent in ASKED {
        let binary = agent.spec().tui_binary;
        assert_eq!(source::selected(agent), copies.first_in_order(agent), "{binary}: the shell has said nothing, so the first folder's copy");
        assert_eq!(page(agent), Some(source::selected(agent)), "{binary}: the page reads the version of the copy that the question goes to");
    }
    let runs: Vec<(&str, PathBuf)> = ASKED.iter().map(|agent| (agent.spec().tui_binary, copies.run_by_the_shell(*agent))).collect();
    let ways: Vec<(&str, &Path)> = runs.iter().map(|(binary, way)| (*binary, way.as_path())).collect();
    let _says = crate::testkit::fake_update::shell_runs(&ways);
    for agent in ASKED {
        let binary = agent.spec().tui_binary;
        assert_eq!(source::selected(agent), copies.run_by_the_shell(agent), "{binary}: the shell runs the other copy, and the question follows it");
        assert_eq!(page(agent), Some(source::selected(agent)), "{binary}: and so does the page");
        assert_ne!(copies.first_in_order(agent), copies.run_by_the_shell(agent), "{binary}: the two copies are two files");
    }
}

#[cfg(unix)]
#[test]
fn a_refusal_that_came_before_the_shell_said_which_copy_it_runs_is_not_said_of_that_copy() {
    let copies = Copies::new();
    let codex = VendorId::Codex;
    // The window began and the shell has not answered: the question goes to the first copy of the folders.
    let asked = source::selected(codex);
    assert_eq!(asked, copies.first_in_order(codex));
    // The shell answers while the question is out: the copy that it runs is the other one.
    let _says = crate::testkit::fake_update::shell_runs(&[("codex", copies.run_by_the_shell(codex).as_path())]);
    codex_ask::finish(Err(codex_refusal()), NOW, OWN_LOGIN, &asked);
    assert_eq!(codex_ask::ask_state(), Ask::Idle, "the refusal of the first copy is not said of the copy that is selected");
    assert_eq!(at_hand::outcome_of("Codex"), None);
    // The question that goes to the selected copy is its own: what it refuses is said, and what it tells when it is asked again is taken.
    let asked = source::selected(codex);
    assert_eq!(asked, copies.run_by_the_shell(codex));
    codex_ask::finish(Err(codex_refusal()), NOW, OWN_LOGIN, &asked);
    assert!(said_refusal(codex_ask::ask_state()));
    codex_ask::finish(Ok(told(15.0, 5.0)), NOW, OWN_LOGIN, &asked);
    assert_eq!(codex_ask::ask_state(), Ask::Idle);
    assert_eq!(at_hand::outcome_of("Codex"), Some(at_hand::Outcome::Told));
    assert_eq!(used(codex_ask::asked(NOW)), Some(15.0));
}
