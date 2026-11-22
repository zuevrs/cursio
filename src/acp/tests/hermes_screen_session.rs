//! The Thread that the switch from a Hermes screen opens goes back to the screen's session by its WHOLE id.
//!
//! A hook of a screen run tells the session as `local-` and 64 hex characters, and the banner of the screen shows only the first eight of them (`Session: 68caf3ca`): the eight are what finds the pane,
//! and they are no id to go back by. The chain that this test holds together: the payload of a hook of a screen, the session that the server keeps for the pane from it, the line that a Thread is
//! started with for that session, and the first words that the Thread says to the agent. No Hermes runs; the payload has the shape of the recorded ones with `platform` `cli` (`FACTS_2.md` point 8).

use super::*;
use crate::vendors::VendorHooks;

/// The id of a session of the screen, 70 characters: the banner shows the first eight hex characters after `local-`.
fn full() -> String {
    format!("local-68caf3ca{}", "b2ec".repeat(14))
}

/// What a hook of the screen is told when a turn begins.
fn payload(session: &str) -> Value {
    json!({"hook_event_name": "pre_llm_call", "tool_name": null, "tool_input": null, "session_id": session, "cwd": "/opt/hermes", "profile": "default", "extra": {"platform": "cli", "user_message": "hello"}})
}

/// Hermes Agent as a Thread starts it: the card's own start line.
fn hermes() -> Options {
    Options { command: vec!["hermes".into(), "acp".into()], ..chatty() }
}

/// The first lines of the capture of Hermes's handshake (`traces/hermes`, a stand-in's, as `hermes_wire.rs` says).
fn handshake() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/vendors/traces/hermes/hermes_read.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the capture {}: {why}", path.display()));
    let line = raw.lines().find(|line| !line.trim().is_empty()).expect("a first line");
    serde_json::from_str(line).expect("a line of JSON")
}

#[test]
fn the_thread_that_the_switch_opens_asks_the_agent_to_load_the_whole_session_that_the_screens_hook_told_and_never_the_eight_characters_of_the_banner() {
    let session = full();
    assert_eq!((session.len(), session.strip_prefix("local-").map(str::len)), (70, Some(64)));
    // The hook of the screen: what finds its pane is the banner's eight, and the session that the server keeps for the pane is the whole id.
    let mark = crate::vendors::hermes_hooks::HOOKS.screen_mark(&payload(&session)).expect("a report of a screen finds its pane");
    assert_eq!(mark.mark.as_deref(), Some("Session: 68caf3ca"));
    assert_eq!(mark.session, session);
    // The line that a Thread is started with for that session.
    let line = crate::sessions::Product::Hermes.chat(Some(&mark.session)).expect("a Thread of Hermes goes back to a session");
    assert!(line.ends_with(&format!(" --resume {session} -- hermes acp")), "{line}");
    assert!(!line.contains("--resume 68caf3ca"), "{line}");
    // The Thread asks the agent for exactly that session, and for no other word of it.
    let mut talk = Talk::new(Options { resume: Some(session.clone()), ..hermes() });
    talk.ev(Ev::Start);
    talk.hears(handshake());
    let load = talk.sent[1].clone();
    assert_eq!(load["method"], "session/load", "{:?}", talk.sent_methods());
    assert_eq!(load["params"]["sessionId"], session);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
}
