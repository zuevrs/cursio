//! What the server's word about a pane does to the pane (`fix179_switch_followups`): the naming of a session in the head's grey line of an agent's own
//! screen (t3, b696) and the folder that a look at the pane's program does not know (t6, b699). The pane alone: nothing is started, and the server says
//! what the tests say it says, as the tests of `terminal_across_tests` do.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// The server's word on what is in front in the pane, and where, with the agent's report.
fn info(cx: &mut TestAppContext, terminal: &Entity<Terminal>, process: &str, cwd: Option<&str>, status: Option<PaneStatus>) {
    let incoming = Incoming::Info { process: process.to_string(), cwd: cwd.map(str::to_string), status, ports: Vec::new(), password: false };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
    cx.run_until_parked();
}

/// What the agent's hooks have made of the pane: the state, the words that the turn was asked and the last words of the answer.
fn told(state: AgentState, serial: u64, task: Option<&str>, message: Option<&str>) -> PaneStatus {
    PaneStatus {
        state,
        message: message.map(str::to_string),
        serial,
        task: task.map(str::to_string),
        activity: None,
        agent: Some("Codex".to_string()),
        subagents: Vec::new(),
        session: Some("info-test".to_string()),
        doing: None,
    }
}

fn message_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<String> {
    cx.update(|cx| terminal.read(cx).status.as_ref().and_then(|status| status.message.clone()))
}

// ---- t3: a person's own object with a title, in the agent's own screen --------------------------------------------------------------------

/// What Codex's hidden naming turn is asked: it is told what to say, and so it speaks of a title and of an object as a person's request for one does.
const NAMING_PROMPT: &str = "Generate a short title for this conversation. Reply with a JSON object with a title key and nothing else";

#[gpui_kit::test]
fn a_person_who_asked_for_an_object_with_a_title_in_the_agents_own_screen_sees_it_in_the_head(cx: &mut TestAppContext) {
    // The pane has no Thread: the agent's hooks are all that the window hears, and the turn began with the prompt that the person typed.
    let (_session, terminal) = pane(7400, cx);
    let asked = "Reply with a JSON object with a title key and nothing else";
    let object = r#"{"title":"Release notes"}"#;
    info(cx, &terminal, "codex", None, Some(told(AgentState::Working, 1, Some(asked), None)));
    info(cx, &terminal, "codex", None, Some(told(AgentState::Done, 2, Some(asked), Some(object))));
    assert_eq!(message_of(cx, &terminal).as_deref(), Some(object), "the person asked for the object: it is the answer, and the head says it");
}

#[gpui_kit::test]
fn the_naming_turn_of_codex_stays_out_of_the_head_beside_it_even_where_it_speaks_of_a_title(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7401, cx);
    let asked = "Work out 17 times 23";
    info(cx, &terminal, "codex", None, Some(told(AgentState::Working, 1, Some(asked), None)));
    info(cx, &terminal, "codex", None, Some(told(AgentState::Done, 2, Some(asked), Some("391"))));
    assert_eq!(message_of(cx, &terminal).as_deref(), Some("391"));
    // Codex runs a hidden turn to name the session and its notify program tells that turn's words: the prompt of the turn is the naming's own, which
    // speaks of a title and of an object, and no person typed it.
    info(cx, &terminal, "codex", None, Some(told(AgentState::Done, 3, Some(NAMING_PROMPT), Some(r#"{"title":"Arithmetic"}"#))));
    assert_eq!(message_of(cx, &terminal), None, "the naming is no answer: nobody asked for it");
    // The next real turn is the person's again, and what it answers is shown.
    info(cx, &terminal, "codex", None, Some(told(AgentState::Working, 4, Some("And 17 times 29?"), None)));
    info(cx, &terminal, "codex", None, Some(told(AgentState::Done, 5, Some("And 17 times 29?"), Some("493"))));
    assert_eq!(message_of(cx, &terminal).as_deref(), Some("493"));
}

#[gpui_kit::test]
fn a_pane_that_heard_no_prompt_has_the_naming_left_out_as_it_always_did(cx: &mut TestAppContext) {
    // A window opened over a pane that is already done: no turn began here, so nothing says that anybody asked for an object with a title.
    let (_session, terminal) = pane(7402, cx);
    info(cx, &terminal, "codex", None, Some(told(AgentState::Done, 1, Some(NAMING_PROMPT), Some(r#"{"title":"Parser work"}"#))));
    assert_eq!(message_of(cx, &terminal), None);
}

// ---- t6: a look that cannot tell the folder ------------------------------------------------------------------------------------------------

fn folder_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<std::path::PathBuf> {
    cx.update(|cx| terminal.read(cx).cwd.clone())
}

#[gpui_kit::test]
fn a_look_that_cannot_tell_where_the_program_works_leaves_the_folder_the_pane_had(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7410, cx);
    info(cx, &terminal, "zsh", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/app".into()));
    // `project::cwd_of` says none for a process that is gone or is not ours: that is no word about where the pane is.
    info(cx, &terminal, "zsh", None, None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/app".into()), "the same program, looked at once with no folder");
    info(cx, &terminal, "vim", None, None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/app".into()), "another program, looked at with no folder");
    // A look that says another folder still wins, and the one after it that says none leaves that one.
    info(cx, &terminal, "vim", Some("/work/other"), None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/other".into()));
    info(cx, &terminal, "zsh", None, None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/other".into()));
}

#[gpui_kit::test]
fn a_pane_that_never_had_a_folder_has_none_and_takes_the_first_one_that_is_said(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7411, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = None));
    info(cx, &terminal, "zsh", None, None);
    assert_eq!(folder_of(cx, &terminal), None);
    info(cx, &terminal, "zsh", Some("/work/app"), None);
    assert_eq!(folder_of(cx, &terminal), Some("/work/app".into()));
}

// ---- t9: a name that the agent gives its session while it works --------------------------------------------------------------------------

#[gpui_kit::test]
fn a_name_that_the_server_puts_on_a_pane_at_work_changes_its_task_and_keeps_its_helpers_and_its_clock(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(7412, cx);
    let helper = |id: &str| crate::wire::Subagent { id: id.to_string(), name: "Explore".to_string(), task: Some("Read".to_string()), activity: None, done: false };
    let at_work = |task: &str| PaneStatus { subagents: vec![helper("a1"), helper("a2")], ..told(AgentState::Working, 1, Some(task), None) };
    info(cx, &terminal, "omp", None, Some(at_work("review it")));
    let since = cx.update(|cx| terminal.read(cx).status_since).expect("the clock of the turn runs");
    // What the server says of a name that came alone: the same status, with the same number, and the name for the task.
    info(cx, &terminal, "omp", None, Some(at_work("Review the parser")));
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        let status = terminal.status.as_ref().expect("the pane is still at work");
        assert_eq!((status.task.as_deref(), status.subagents.len(), status.state), (Some("Review the parser"), 2, AgentState::Working), "{status:?}");
        assert_eq!(terminal.status_since, Some(since), "a name does not set the clock of the turn again");
    });
}

// ---- a pane that the window found at its state --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_pane_taken_up_at_its_stop_was_found_there_and_a_change_of_state_that_is_heard_makes_its_clock_the_states_own(cx: &mut TestAppContext) {
    // As when Cursio is started again with the server's pane still at the stop of its limit: the window takes the pane up with the status it had.
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let said = "Rate limit reached. Try again in 2h";
    let mut made = pane_info_for_test(7413);
    made.status = Some(told(AgentState::Error, 1, Some("run it"), Some(said)));
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &made, palette, cx)));
    session.unregister(7413);
    let found = |cx: &mut TestAppContext| cx.update(|cx| terminal.read(cx).status_found());
    assert!(found(cx), "how long the agent had stood at its stop is not known to a window that took the pane up after it");
    assert!(cx.update(|cx| terminal.read(cx).status_age()).is_some(), "the clock of the state runs from the moment the pane was taken up, which is the window's and not the state's");
    // A step or a word that adds to the same state does not tell when that state began.
    info(cx, &terminal, "codex", None, Some(PaneStatus { activity: Some("reading".to_string()), ..told(AgentState::Error, 2, Some("run it"), Some(said)) }));
    assert!(found(cx), "the same state, said again with more");
    // The agent goes on and stops again while the window looks: that stop was seen to begin, and its age is its own.
    info(cx, &terminal, "codex", None, Some(told(AgentState::Working, 3, Some("run it"), None)));
    assert!(!found(cx), "a change of state was heard here");
    info(cx, &terminal, "codex", None, Some(told(AgentState::Error, 4, Some("run it"), Some(said))));
    assert!(!found(cx), "and a stop that came here is not one that was found");
    // A pane that is taken up with no status has none to be found at.
    let (_session, bare) = pane(7414, cx);
    assert!(!cx.update(|cx| bare.read(cx).status_found()));
}
