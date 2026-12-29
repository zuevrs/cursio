//! An agent that echoes the id of a request as text (`"2"` where `2` was sent) answers it all the same: the request of that number is the one that the answer is for
//! (`Engine::answered_id`), as it is when the id comes back as the number. No known agent does it; a stand-in agent answers here.

use super::*;

/// The answer of a stand-in agent to `initialize`, under `id`.
fn hello(id: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": {},
        "authMethods": [],
    }})
}

#[test]
fn an_agent_that_echoes_every_id_as_text_is_heard_through_a_start_and_a_turn() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent_methods(), ["initialize"]);
    talk.hears(hello(json!("1")));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the text 1 is the answer to the request 1");
    talk.hears(json!({"jsonrpc": "2.0", "id": "2", "result": {"sessionId": "s1"}}));
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"), "the session was opened by an answer under a text id");
    talk.hears(json!({"jsonrpc": "2.0", "id": "3", "result": {"stopReason": "end_turn"}}));
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Done), "{:?}", talk.told);
    assert_eq!(talk.exit, None);
}

#[test]
fn a_failure_under_a_text_id_is_the_failure_of_that_request() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": "1", "error": {"code": -32603, "message": "it could not begin"}}));
    assert!(talk.plain().contains("it could not begin"), "{}", talk.plain());
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn a_text_that_is_no_number_this_program_sent_is_no_answer_as_before() {
    let mut talk = Talk::new(options(false));
    talk.ev(Ev::Start);
    // Only the request 1 was sent: text that is not that number as it is written, and numbers that were never sent, answer nothing.
    for said in ["01", "+1", " 1", "1 ", "1.0", "0x1", "x", "", "2", "99"] {
        talk.hears(hello(json!(said)));
        assert_eq!(talk.sent_methods(), ["initialize"], "{said:?} is no id of ours");
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": "99", "error": {"code": -32603, "message": "not ours"}}));
    assert_eq!(talk.exit, None);
    assert!(!talk.told.iter().any(|told| told.state == Some(AgentState::Error)), "{:?}", talk.told);
    // The start goes on: the answer that is the request's own is what the Thread waits for.
    talk.hears(hello(json!("1")));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
}
