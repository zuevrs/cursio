//! The questions that an agent asks and does not wait for (`air_later`) are of the turn that asked them: they are released with it, when it ends or is stopped
//! (b2831). They used to stay until the agent took them back, and each one that stayed counted against `MOST_WAITING_ASKS` as a card does, so an agent that took
//! none back filled the places that every later ask needs. Every frame is made by hand; no real agent is run.

use super::hostile::{answers_to, ends_turn};
use super::*;

const CODEX: &str = "codex-acp";

/// What Codex's bridge sends for `request_user_input_async`: a form that it does not wait for.
fn async_form(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A detail would help.",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "Which environment?", "oneOf": [{"const": "Staging", "title": "Staging"}, {"const": "Production", "title": "Production"}]},
        }},
        "_meta": {"codex": {"delivery": "async"}},
    }})
}

/// A Thread of Codex's bridge in the middle of a turn (the request with the id 3), with a window.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { command: vec![CODEX.into()], ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1, "agentInfo": {"name": CODEX, "version": "1"}, "agentCapabilities": {}, "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "go".into(), files: Vec::new() });
    talk.heard();
    talk
}

#[test]
fn the_questions_that_are_not_waited_for_are_released_when_the_turn_ends_and_hold_no_place_after_it() {
    let mut talk = at_work();
    let held = MOST_WAITING_ASKS - 1;
    for n in 0..held as u64 {
        talk.hears(async_form(1000 + n));
    }
    talk.heard();
    assert_eq!(talk.engine.later.len(), held, "each question that is not waited for is held as a capsule while its turn is at work");

    ends_turn(&mut talk, 3);
    let told = talk.heard();

    assert!(talk.engine.later.is_empty(), "the turn is over, and {} of its capsules are still held against the places that asks wait in", talk.engine.later.len());
    for n in 0..held as u64 {
        let id = json!(1000 + n);
        assert_eq!(answers_to(&talk, &id), 1, "the question {id} is answered once, as given up, for an agent that may be waiting still");
    }
    let gone = told.iter().filter(|event| matches!(event, chat::Event::LaterGone { .. })).count();
    assert_eq!(gone, held, "the window is told that each capsule is gone: {told:?}");

    // The next turn asks as the first did: its question is a capsule, and no place of the turn before is taken.
    talk.says(chat::Input::Say { text: "again".into(), files: Vec::new() });
    talk.heard();
    talk.hears(async_form(2000));
    assert_eq!(talk.engine.later.len(), 1, "a question of the next turn is held as the first of it");
    assert_eq!(answers_to(&talk, &json!(2000)), 0, "and is not refused");
}
