//! An agent that cannot read WHICH request it was given answers an error with `"id": null` (JSON-RPC 2.0: a line it could not parse, a request it found invalid). The answer names none of the
//! Thread's requests, and the one it was about waited for its timer to end it, with none of the agent's words said. A stand-in agent answers here; no real one runs.

use super::*;

/// What an agent writes when it could not read the request it was given: the error of a line that it could not parse, under no id.
fn unreadable() -> Value {
    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error: expected value at line 1"}})
}

/// The answer of a stand-in agent to `initialize`.
fn hello() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }})
}

#[test]
fn a_start_that_is_answered_with_an_error_of_no_id_ends_at_once_with_the_agents_words() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    // No time passes: it is not the timer of the start that ends it.
    talk.hears(unreadable());
    assert!(talk.plain().contains("Parse error: expected value at line 1"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, Some(1));
    // What was said is the agent's own error, and not the words of the timer that used to end it.
    assert!(!talk.plain().contains("did not answer when Cursio started it"), "{}", talk.plain());
}

#[test]
fn the_opening_of_the_session_that_is_answered_with_an_error_of_no_id_ends_at_once_too() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(hello());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(unreadable());
    assert!(talk.plain().contains("Parse error: expected value at line 1"), "{}", talk.plain());
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Error));
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn an_error_of_no_id_does_not_end_a_turn_that_goes_on() {
    // A turn has no timer and a Stop of its own, and an agent that does not know a notice of ours says so under no id: the turn it is working on is not the one that failed.
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"));
    talk.hears(unreadable());
    assert!(!talk.told.iter().any(|told| told.state == Some(AgentState::Error)), "{:?}", talk.told);
    assert_eq!(talk.exit, None);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done));
}

#[test]
fn an_answer_of_no_id_that_is_no_error_and_an_error_of_an_id_that_nobody_asked_change_nothing() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": null, "result": {}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 99, "error": {"code": -32603, "message": "not ours"}}));
    assert_eq!(talk.exit, None);
    assert!(!talk.told.iter().any(|told| told.state == Some(AgentState::Error)), "{:?}", talk.told);
    // The start goes on: the agent's own answer to it is what the Thread waits for.
    talk.hears(hello());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
}
