//! The Fork of a Hermes Agent session as it REALLY went over its protocol (b5360): the Thread that a row's Fork starts, fed with what a real Hermes Agent 0.23.2 wrote when it was asked to fork a session that had finished a turn.
//!
//! `src/vendors/traces/hermes/hermes_fork.jsonl` is that run's output, 49 lines: the handshake, a session that read `notes.txt`, the answer to `session/fork` (the new `sessionId`, the options, the models and the modes of `session/new`,
//! and `_meta.hermes.sessionProvenance`, which names the session it was made of as its parent), the commands of the new session, two late updates that still name the OLD session (its title and its options), and a turn in the fork that
//! was asked which line had been asked about before and answered from the earlier turn with no tool: the fork KNOWS what was said before it. The card says `ForkOnScreen::Acp` since then, which is what lets a row of a finished Hermes
//! session offer Fork at all (`vendors/hermes_tests/door.rs`), and `hermes_fork.rs` holds how the Thread meets the answer with ids that are typed (an empty one too). This file holds the real one: the id it names is the session that
//! is gone back to, what Hermes still says of the old session is not the Thread's, and what is said next goes to the fork. What the recording does not have is Hermes's answer to `session/load` of the fork (the run never went back
//! to it), so that one is typed here, as it is in `hermes_fork.rs`; the screen's own fork is not claimed. No Hermes runs.

use super::dialect_helpers::{say, state_of};
use super::hermes_fork::{bad_notes, from_the_row};
use super::*;
use crate::wire::AgentState;

/// The lines of the recording, one JSON object each.
fn recording() -> Vec<Value> {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces/hermes/hermes_fork.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the recording {}: {why}", path.display()));
    raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// Where the recording answers `session/fork`: the answer to the request numbered 4 (the handshake, `session/new` and one prompt went before it).
fn forked_at(lines: &[Value]) -> usize {
    lines.iter().position(|line| line["id"] == 4 && line.get("result").is_some()).expect("the answer to session/fork")
}

/// The id of the session that the recording began, and the id of the one that the fork made.
fn sessions(lines: &[Value]) -> (String, String) {
    let id = |value: &Value| value["sessionId"].as_str().expect("a session id").to_string();
    (id(&lines[1]["result"]), id(&lines[forked_at(lines)]["result"]))
}

/// The pieces of what a kind of update said, joined, from a stretch of the recording.
fn joined(lines: &[Value], kind: &str) -> String {
    lines
        .iter()
        .filter(|line| line.pointer("/params/update/sessionUpdate").and_then(Value::as_str) == Some(kind))
        .filter_map(|line| line.pointer("/params/update/content/text").and_then(Value::as_str))
        .collect()
}

#[test]
fn the_recording_has_the_facts_that_the_test_below_stands_on() {
    let lines = recording();
    let (source, made) = sessions(&lines);
    let at = forked_at(&lines);
    assert_ne!(source, made);
    // Hermes names what it made of what: the same id as the fork's, and the old session as its parent.
    let provenance = &lines[at]["result"]["_meta"]["hermes"]["sessionProvenance"];
    assert_eq!((provenance["acpSessionId"].as_str(), provenance["parentHermesSessionId"].as_str()), (Some(made.as_str()), Some(source.as_str())));
    // The answer has what `session/new` has: the options, the models and the modes of the session.
    for key in ["configOptions", "models", "modes"] {
        assert!(lines[at]["result"].get(key).is_some(), "the answer has `{key}`");
    }
    // The handshake that comes first says that Hermes forks.
    assert!(lines[0]["result"]["agentCapabilities"]["sessionCapabilities"].get("fork").is_some(), "the handshake says fork");
    // After the answer: the commands of the new session, two updates that name the OLD one, then the turn of the fork, which names the new one.
    let named = |index: usize| lines[index]["params"]["sessionId"].as_str().unwrap_or_default();
    assert_eq!(
        [named(at + 1), named(at + 2), named(at + 3), named(at + 4), named(lines.len() - 2)],
        [made.as_str(), source.as_str(), source.as_str(), made.as_str(), made.as_str()]
    );
    // The fork was asked about the earlier turn and answered from it: that is what `fork` is for.
    assert_eq!(joined(&lines[at..], "agent_message_chunk"), "You asked about the second line, which read \"beta line\".");
}

#[test]
fn a_thread_that_forks_a_hermes_session_goes_to_the_session_that_the_real_answer_names_and_what_is_said_next_goes_to_it() {
    let lines = recording();
    let (source, made) = sessions(&lines);
    let at = forked_at(&lines);
    let mut talk = Talk::new(from_the_row(&source, None));
    talk.ev(Ev::Start);
    talk.hears(lines[0].clone());
    // The fork is asked for by the id of the session, with nothing begun before it.
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork"]);
    let fork = talk.sent[1].clone();
    assert_eq!((&fork["params"]["sessionId"], &fork["params"]["cwd"]), (&json!(source), &json!("/work/project")));
    // The answer of the recording is for the request that the recording made (number 4); the Thread's request has its own number, so the answer is put under that and is Hermes's own in everything else.
    talk.hears(json!({"jsonrpc": "2.0", "id": fork["id"], "result": lines[at]["result"]}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/fork", "session/load"]);
    assert_eq!(talk.sent[2]["params"]["sessionId"], json!(made), "the session that Hermes made is gone back to, not the one it was made of");
    // What Hermes sent after the answer: the commands of the fork, and two updates (the title and the options) of the session that it was made of, which came late.
    talk.heard();
    for line in &lines[at + 1..at + 4] {
        talk.hears(line.clone());
    }
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "result": {}}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(id), .. } if *id == made)), "the Thread is up on the fork: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{told:?}");
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    let commands = commands_told(&told).expect("the commands of the fork are told");
    assert!(commands.iter().any(|command| command.name.trim_start_matches('/') == "help"), "Hermes's own commands: {commands:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Titled { .. })), "the title of the old session is not the Thread's: {told:?}");
    // What is said next goes to the fork, and the old session is neither stopped nor closed.
    say(&mut talk, "which line did I ask about before?");
    let prompt = talk.sent.last().unwrap().clone();
    assert_eq!((&prompt["method"], &prompt["params"]["sessionId"]), (&json!("session/prompt"), &json!(made)));
    assert!(talk.sent_methods().iter().all(|method| method != "session/cancel" && method != "session/close"), "{:?}", talk.sent_methods());
    // The turn of the fork, as recorded, is told as it was said: the thought and the reply that comes from the earlier turn, and the turn ends.
    let (end, turn) = lines[at + 4..].split_last().expect("the end of the turn");
    for line in turn {
        talk.hears(line.clone());
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt["id"], "result": end["result"]}));
    let told = talk.heard();
    let said: String = told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.as_str()) } else { None }).collect();
    let thought: String = told.iter().filter_map(|event| if let chat::Event::Thought { text } = event { Some(text.as_str()) } else { None }).collect();
    assert_eq!(said, "You asked about the second line, which read \"beta line\".");
    assert_eq!(thought, "Recall from prior context \u{2014} no tool needed.");
    assert!(bad_notes(&told).is_empty(), "{told:?}");
    assert_ne!(state_of(&talk), Some(AgentState::Working), "the turn is over");
}
