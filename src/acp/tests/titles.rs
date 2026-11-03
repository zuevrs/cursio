//! What an agent's title does (b586, pack_acp_turns). `session_info_update` with a `title` names the Thread (the screen's own title and the event the window shows)
//! and is told to the server as the pane's name, in a `Told` that carries it as `task`. The server counts a `Told` for news by its state: a second `Done` or `Error`
//! after one is the same end told again (`Server::apply_said`: same end and not a better message) and rings nothing, and a `Waiting` is told to a person from the
//! queue of questions, once for each question, whatever the status says (`shell.rs`, `WorkspaceEvent::Notify`). So what a title may NOT do is make a turn ring a second
//! time, whenever it comes: in the middle of a turn, after the turn's end (once, or twice with another name), while a question is open, or in a turn that fails. That
//! is walked through the window by `titles_end_gui.sh`; here is the half of it that the engine owns: what it tells the server, in which state and with which words.
//! Each stand-in is a list of messages in the order a real agent sends them (never a real agent): one that never sends a title, one that sends it in the middle of the
//! turn (Claude Code's adapter asks for it as soon as the prompt is sent), and one that sends it after the end, twice (its stored summary at the turn's end and the
//! generated title later). A title that comes AFTER the end is shown in the Thread and on the tab, but the server keeps what it said of the turn (it is the same end),
//! so the rail's task line keeps the person's words until the next turn: that is what keeps `Finished` from ringing again, and it is pinned as it is told here.
//! The places where a title DID make the window say `Finished` were a new session named before its first turn (scene D of the script) and a session that was
//! loaded, resumed or forked and named after its load (b638): both are told with no state now, and the last test and `agent_pipes` say so.
//! A title in the middle of a turn is told ALONE since `fix179` t9 (b637): it carried the turn's state again, and a word with a state and a task is, for the
//! server, the beginning of a turn (it forgot the steps and the helpers and began the clock again); the pane keeps its state, its question and its helpers by
//! the server's own rule (`server_title_tests.rs`), and the tests at the end of this file say what the engine tells.

use super::hostile::{at_work, ends_turn};
use super::*;
use crate::server::better_end_message;
use crate::wire::AgentState;

/// How many of the tells are an end of a turn that a person is told of, as the server counts them: the first `Done` or `Error` after anything else is news (the
/// window rings), a second end after an end with the same words is the same end again, and one with better words than the first is told again (the very rule of
/// `Server::apply_said`, which has its own tests). A tell with no state forgets what was said.
fn rings(told: &[Told]) -> usize {
    let mut news = 0;
    let mut last: Option<&Told> = None;
    for now in told {
        let Some(state) = now.state else {
            last = None;
            continue;
        };
        let is_end = matches!(state, AgentState::Done | AgentState::Error);
        let before_was_end = last.and_then(|before| before.state).is_some_and(|before| matches!(before, AgentState::Done | AgentState::Error));
        let upgrade = last.is_some_and(|before| better_end_message(before.message.as_deref(), now.message.as_deref()));
        if is_end && (!before_was_end || upgrade) {
            news += 1;
        }
        last = Some(now);
    }
    news
}

fn tasks(told: &[Told]) -> Vec<String> {
    told.iter().filter_map(|told| told.task.clone()).collect()
}

fn titles_told(events: &[chat::Event]) -> Vec<Option<String>> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::Titled { title } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

/// A turn whose agent answered and ended it, with no title.
fn answered_and_ended() -> Talk {
    let mut talk = at_work();
    talk.update(said("Fixed the parser."));
    ends_turn(&mut talk, 3);
    talk
}

#[test]
fn an_agent_that_never_sends_a_title_names_nothing_and_tells_its_task_and_its_end_once() {
    let mut talk = answered_and_ended();
    assert!(titles_of(&talk.screen).is_empty(), "{:?}", talk.screen);
    assert_eq!(titles_told(&talk.heard()), Vec::<Option<String>>::new());
    // The only name the pane has is the person's own words, told when the turn began; and the turn ended once.
    assert_eq!(tasks(&talk.told), ["go"]);
    assert_eq!(talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
    assert_eq!(rings(&talk.told), 1);
}

#[test]
fn a_title_in_the_middle_of_a_turn_names_the_thread_once_and_the_turn_ends_as_it_did() {
    let mut talk = at_work();
    talk.update(call("c1", "Run cargo test", "execute", "in_progress"));
    talk.update(titled(json!("Fix the parser")));
    assert_eq!(titles_of(&talk.screen), ["Fix the parser"]);
    // Told to the server while the agent works: it is the name of the pane, and it says nothing of an end. Mended to the new fact (fix179 t9, b637): it was told
    // in the state the agent had, which for the server began the turn again; it is told alone now, with no state, and the server keeps the turn as it was.
    let named: Vec<&Told> = talk.told.iter().filter(|told| told.task.as_deref() == Some("Fix the parser")).collect();
    assert_eq!(named.len(), 1, "{:?}", talk.told);
    assert_eq!(named[0].state, None, "{:?}", named[0]);
    // An agent that says the same title again (a session that is loaded says it once more) names nothing again.
    let told_before = talk.told.len();
    talk.update(titled(json!("Fix the parser")));
    assert_eq!(titles_of(&talk.screen), ["Fix the parser"], "the same title is not a new name");
    assert_eq!(talk.told.len(), told_before, "{:?}", talk.told);
    talk.update(said("Fixed the parser."));
    ends_turn(&mut talk, 3);
    assert_eq!(titles_told(&talk.heard()), [Some("Fix the parser".to_string())], "the window is told once");
    let end = talk.told.last().expect("the end is told");
    assert_eq!((end.state, end.task.as_deref()), (Some(AgentState::Done), None), "{end:?}");
    assert_eq!(rings(&talk.told), 1);
}

#[test]
fn a_title_after_the_end_is_told_as_the_same_end_so_that_it_does_not_ring_again_and_a_second_name_does_not_either() {
    let mut talk = answered_and_ended();
    let end = talk.told.last().cloned().expect("the end is told");
    assert_eq!(end.state, Some(AgentState::Done));
    let rang = rings(&talk.told);
    assert_eq!(rang, 1);
    talk.update(titled(json!("Parser fix")));
    talk.update(titled(json!("Parser fix, second try")));
    assert_eq!(titles_of(&talk.screen), ["Parser fix", "Parser fix, second try"], "each name is shown, in order");
    // Both are told with the end's own state and words: for the server that is the same end told again, and for the window nothing new.
    let after = &talk.told[talk.told.len() - 2..];
    assert_eq!(tasks(after), ["Parser fix", "Parser fix, second try"], "{after:?}");
    for told in after {
        assert_eq!((told.state, told.message.as_deref()), (end.state, end.message.as_deref()), "{told:?}");
        assert!(!better_end_message(end.message.as_deref(), told.message.as_deref()), "{told:?} would be told as a better end");
    }
    assert_eq!(rings(&talk.told), rang, "the names rang again: {:?}", talk.told);
}

#[test]
fn a_title_while_a_question_is_open_is_told_alone_so_that_the_question_stays_as_it_was_and_asks_nothing_again() {
    let mut talk = at_work();
    talk.hears(permission_request(77, "c1", &ALLOW_OR_NOT));
    let asked = talk.told.last().cloned().expect("the question is told");
    assert_eq!(asked.state, Some(AgentState::Waiting), "{asked:?}");
    talk.heard();
    talk.update(titled(json!("Run the tests")));
    // The pane keeps saying that it waits, in the words of the question, under its new name (the rail reads `Needs you`, `Permission: ...`). Mended to the new
    // fact (fix179 t9, b637): the name used to carry the question's state and words again; it is told alone now, and the server keeps the question and its
    // number as it was (`server_title_tests.rs`, the second test).
    let named = talk.told.last().cloned().expect("told");
    assert_eq!((named.state, named.message.as_deref(), named.task.as_deref()), (None, None, Some("Run the tests")), "{named:?}");
    // And it is one question: the window is told of no second card, so no second ask goes to the person.
    let told = talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count(), 0, "{told:?}");
    assert_eq!(titles_of(&talk.screen), ["Run the tests"]);
}

#[test]
fn a_turn_that_fails_after_its_title_ends_once_as_the_error_and_a_title_after_it_does_not_ring_again() {
    let mut talk = at_work();
    talk.update(titled(json!("Broken turn")));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": "the model is overloaded", "data": {"details": "try later"}}}));
    let end = talk.told.last().cloned().expect("the failure is told");
    assert_eq!(end.state, Some(AgentState::Error), "{end:?}");
    assert!(end.message.is_some(), "{end:?}");
    let rang = rings(&talk.told);
    assert_eq!(rang, 1, "{:?}", talk.told);
    talk.update(titled(json!("Broken turn, renamed")));
    let late = talk.told.last().expect("told");
    assert_eq!((late.state, late.message.as_deref(), late.task.as_deref()), (Some(AgentState::Error), end.message.as_deref(), Some("Broken turn, renamed")));
    assert_eq!(rings(&talk.told), rang, "{:?}", talk.told);
}

#[test]
fn an_agent_that_names_a_new_session_before_any_turn_names_the_pane_and_tells_no_state() {
    // Nothing is finished in a Thread that has run no turn, so the name that its agent gives it is only a name. Told as a `Done` it rang the pane, said
    // `Finished` in a banner and marked the tab of an empty Thread (`titles_end_gui.sh`, scene D). A session that was loaded, resumed or forked is the
    // same since b638 (it said `Done` here before, and `agent_pipes`' `a_title_that_comes_after_the_load_names_the_pane_and_is_told_with_no_state`, which
    // was the pin of that, says the new fact): its work was done before this window looked at it, and the name is only a name.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.told.clear();
    talk.update(titled(json!("Fresh Thread")));
    assert_eq!(titles_of(&talk.screen), ["Fresh Thread"], "the pane is still called by the name");
    assert_eq!(titles_told(&talk.heard()), [Some("Fresh Thread".to_string())]);
    let named = talk.told.last().cloned().expect("the name is told");
    assert_eq!((named.state, named.task.as_deref()), (None, Some("Fresh Thread")), "{named:?}");
    assert_eq!(rings(&talk.told), 0, "{:?}", talk.told);
    // The first turn is still news, once, and the name does not spoil it.
    talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
    let id = last_id(&talk);
    talk.heard();
    talk.update(said("Fixed the parser."));
    ends_turn(&mut talk, id);
    assert_eq!(rings(&talk.told), 1, "{:?}", talk.told);
    assert_eq!(talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
}

// ---- b637 (fix179, t9): a name in the middle of a turn is told alone

/// A helper of the agent begins: the engine tells it as a word of a helper alone, with no state of its own.
fn helper_spawned(id: &str, task: &str) -> Value {
    json!({"sessionUpdate": "subagent_spawned", "subagentSessionId": id, "name": "Explore", "task": task})
}

/// What is told when an agent names the session in the middle of a turn: the name and nothing else. A word with a state AND a task is, for the server, the
/// beginning of a turn (it forgets the steps and the helpers and begins the clock again), and a word with no state at all is "nothing is going on".
fn is_a_name_alone(told: &Told, title: &str) -> bool {
    told.state.is_none() && told.message.is_none() && told.activity.is_none() && told.subagent.is_none() && told.act.is_none() && told.task.as_deref() == Some(title)
}

#[test]
fn a_title_in_the_middle_of_a_turn_is_told_as_a_name_alone_and_never_as_the_state_of_the_turn() {
    let mut talk = at_work();
    talk.update(call("c1", "Run cargo test", "execute", "in_progress"));
    let step = talk.told.last().cloned().expect("the step is told");
    assert_eq!(step.state, Some(AgentState::Working), "{step:?}");
    talk.update(titled(json!("Fix the parser")));
    let named = talk.told.last().cloned().expect("the name is told");
    assert!(is_a_name_alone(&named, "Fix the parser"), "a name that carries the state of the turn begins the turn again at the server: {named:?}");
    // The turn goes on in its own words and ends once.
    talk.update(said("Fixed the parser."));
    ends_turn(&mut talk, 3);
    assert_eq!(rings(&talk.told), 1, "{:?}", talk.told);
    assert_eq!(talk.told.last().and_then(|told| told.state), Some(AgentState::Done));
}

#[test]
fn a_title_that_comes_after_helpers_began_is_told_as_a_name_alone_and_the_next_step_in_the_state_of_the_turn() {
    let mut talk = at_work();
    talk.update(helper_spawned("s1:subagent:a1", "Read the parser"));
    talk.update(helper_spawned("s1:subagent:a2", "Read the lexer"));
    assert_eq!(talk.told.iter().filter(|told| told.subagent.is_some()).count(), 2, "{:?}", talk.told);
    talk.update(titled(json!("Fix the parser")));
    let named = talk.told.last().cloned().expect("the name is told");
    assert!(is_a_name_alone(&named, "Fix the parser"), "{named:?}");
    // What the agent does next is told in the state of the turn, as it was before the name.
    talk.update(call("c1", "Run cargo test", "execute", "in_progress"));
    let step = talk.told.last().cloned().expect("the step is told");
    assert_eq!(step.state, Some(AgentState::Working), "{step:?}");
}
