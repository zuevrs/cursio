//! A Thread that holds its first message (`--prompt`, `--prompt-file`) is at work from its start to the end of that turn. A wait for several helpers
//! (`control::classify_wait_state`) calls a pane done when its state says so, and also when no state was told and its screen shows a prompt: the
//! shell's before the line is typed, and the Thread's own box once it is ready. A Thread that was told nothing until its turn began, and that had its
//! state cleared when its session came up, was read as done twice before its first turn began. No agent runs: the frames are the stand-in's.

use super::*;
use crate::control::{WaitState, classify_wait_state};

fn state_now(talk: &Talk) -> Option<AgentState> {
    talk.told.last().and_then(|told| told.state)
}

/// What a wait that looks now makes of the pane when its screen shows the Thread's box (the worst it can show: a prompt).
fn read_by_a_wait(talk: &Talk) -> Option<WaitState> {
    classify_wait_state(None, state_now(talk), None, Some("prompt: \u{203a}"), 0.0, 60.0)
}

fn initialize_result() -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocolVersion": PROTOCOL, "agentInfo": { "name": "omp", "title": "omp" } } })
}

fn session_result() -> Value {
    json!({ "jsonrpc": "2.0", "id": 2, "result": { "sessionId": "sess-1" } })
}

#[test]
fn a_thread_that_holds_its_first_message_is_at_work_from_its_start_to_the_end_of_that_turn() {
    // Every start line of Cursio names the agent (`--name`), so the name that the start is told with is the one the Thread keeps.
    let mut talk = Talk::new(Options { prompt: Some("check the build".into()), name: Some("omp".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(state_now(&talk), Some(AgentState::Working), "told at its start: {:?}", talk.told);
    assert_eq!(talk.told.last().and_then(|told| told.task.as_deref()), Some("check the build"), "and what it is at work on");
    assert_eq!(read_by_a_wait(&talk), None, "a wait keeps waiting for a Thread that is starting");

    talk.hears(initialize_result());
    assert_eq!(read_by_a_wait(&talk), None, "while the agent answers");

    talk.hears(session_result());
    let prompt = talk.sent.iter().find(|sent| sent["method"] == "session/prompt").expect("the first turn begins when the session is up").clone();
    assert_eq!(prompt["params"]["prompt"][0]["text"], "check the build");
    assert_eq!(read_by_a_wait(&talk), None, "when it is ready and its first turn is on the way");
    assert!(
        talk.told.iter().all(|told| told.state == Some(AgentState::Working)),
        "from its start to the end of its turn it was told nothing but at work: {:?}",
        talk.told
    );
    assert_eq!(talk.told.iter().filter(|told| told.task.is_some()).count(), 1, "and its message once, not again when its turn begins: {:?}", talk.told);

    talk.hears(json!({ "jsonrpc": "2.0", "id": prompt["id"].clone(), "result": { "stopReason": "end_turn" } }));
    assert_eq!(state_now(&talk), Some(AgentState::Done), "and done when the turn is over: {:?}", talk.told);
    assert_eq!(read_by_a_wait(&talk), Some(WaitState::Idle));
}

#[test]
fn a_thread_that_holds_no_message_is_not_made_to_look_at_work_and_nor_is_one_whose_message_has_no_words() {
    for prompt in [None, Some("  \n "), Some("")] {
        let mut talk = Talk::new(Options { prompt: prompt.map(str::to_string), ..chatty() });
        talk.ev(Ev::Start);
        talk.hears(initialize_result());
        talk.hears(session_result());
        assert!(talk.told.iter().all(|told| told.state.is_none()), "{prompt:?}: {:?}", talk.told);
        assert!(!talk.sent.iter().any(|sent| sent["method"] == "session/prompt"), "{prompt:?}: nothing is said to the agent");
    }
}

#[test]
fn a_thread_that_holds_a_message_and_cannot_start_ends_in_error_and_not_at_work() {
    let mut talk = Talk::new(Options { prompt: Some("check the build".into()), name: Some("omp".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(state_now(&talk), Some(AgentState::Working));
    talk.hears(json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32000, "message": "not signed in" } }));
    assert_eq!(state_now(&talk), Some(AgentState::Error), "{:?}", talk.told);
    assert_eq!(read_by_a_wait(&talk), Some(WaitState::Blocked), "a wait is told that it needs the person");
    assert!(talk.exit.is_some(), "the program ends");
}

#[test]
fn a_thread_that_was_not_given_a_name_is_told_at_work_with_the_name_the_agent_says_and_its_turn_does_not_tell_it_again() {
    let mut talk = Talk::new(Options { prompt: Some("check the build".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert!(talk.told.is_empty(), "there is no name yet to tell it with: {:?}", talk.told);
    talk.hears(initialize_result());
    assert_eq!(state_now(&talk), Some(AgentState::Working), "told once the agent has said who it is: {:?}", talk.told);
    assert_eq!(talk.told.last().and_then(|told| told.agent.as_deref()), Some("omp"), "with the name it says");
    assert_eq!(read_by_a_wait(&talk), None);
    talk.hears(session_result());
    assert_eq!(talk.told.iter().filter(|told| told.task.is_some()).count(), 1, "and its turn does not tell the same words again: {:?}", talk.told);
}
