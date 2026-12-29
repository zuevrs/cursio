//! A door that the agent could not take (build90 q5). dsh fails a session at its start when it cannot reach a tool server that the request named
//! (`failOnStartupError`), and says so in words that name no `mcpServers`. The Thread does not end for that: the session is asked for again with no
//! tool server, it starts without Cursio's tools, says so in ONE quiet line, and the footer says `No tools` with the agent's own words under it.
//! A request that carried no door, a sign-in and a session held by another program are not about the door and are not asked for again.

use super::tools_door::{dsh, servers_of, takes_an_address, url_of};
use super::*;
use std::net::TcpStream;
use std::time::Duration as Wait;

/// What dsh says when it cannot reach the address of a tool server at the start of a session: an error that names no `mcpServers`.
fn cannot_reach(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error",
        "data": {"details": "could not reach the tool server cursio at its address: connection refused"}}})
}

fn session(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1"}})
}

const SAID: &str = "dsh could not reach Cursio's tools, so this Thread has none";

/// What a Thread was told from its start to the session being up, after the agent refused the door once.
fn told_after_a_refused_door() -> (Talk, Vec<chat::Event>) {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let mut told = talk.heard();
    talk.hears(cannot_reach(2));
    told.extend(talk.heard());
    talk.hears(session(3));
    told.extend(talk.heard());
    (talk, told)
}

#[test]
fn a_door_that_the_agent_could_not_reach_is_given_up_and_the_session_is_asked_for_again_with_no_tool_server() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 1, "the first request carried the door: {servers:?}");
    let url = url_of(&servers[0]);
    talk.hears(cannot_reach(2));
    assert_eq!(talk.exit, None, "the Thread does not end for a door that could not be reached: {}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]), "the second request carries no tool server");
    talk.hears(session(3));
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "and it is asked for no third time");
    // The door that nobody can reach is shut, not left open for a Thread that has no use for it.
    let address = url.strip_prefix("http://").and_then(|rest| rest.split('/').next()).expect("an address").to_string();
    let began = std::time::Instant::now();
    while TcpStream::connect(&address).is_ok() {
        assert!(began.elapsed() < crate::testkit::slack_for(Wait::from_secs(10)), "the door is still open after the agent refused it");
        std::thread::sleep(Wait::from_millis(50));
    }
}

#[test]
fn the_thread_says_once_that_it_has_no_tools() {
    let (talk, told) = told_after_a_refused_door();
    let notes: Vec<&String> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text), _ => None }).collect();
    assert_eq!(notes.iter().filter(|text| text.as_str() == SAID).count(), 1, "one quiet line in the Thread, not a failure: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert_eq!(talk.plain().matches(SAID).count(), 1, "and one line on the screen of a Terminal form: {}", talk.plain());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is up: {told:?}");
}

#[test]
fn the_footer_says_no_tools_and_why_and_has_the_agents_own_words_under_details() {
    let (talk, told) = told_after_a_refused_door();
    let up = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("up");
    let said = told.iter().position(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(_) }));
    assert!(said > Some(up), "said once the Thread is up, and not before: {told:?}");
    let quiet = told
        .iter()
        .find_map(|event| match event {
            chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } => Some(quiet.clone()),
            _ => None,
        })
        .expect("the word of a Thread that has no tools");
    assert_eq!(quiet.word, "No tools");
    // fix125: the word is `address` now (a person has never heard of a door of the tools).
    assert_eq!(quiet.reason, "dsh could not reach the address that Cursio opened for its tools, so this Thread has none.");
    assert_eq!(quiet.what_to_do, "Start a new Thread to try again.");
    assert!(quiet.details.contains("connection refused"), "the agent's own words: {quiet:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp, .. })), "it does not say that it has its tools: {told:?}");
    // Plain words: not the address, not the key, and none of the code's own words for it.
    for words in [&quiet.word, &quiet.reason, &quiet.what_to_do, &talk.plain()] {
        assert!(!words.contains("127.0.0.1") && !words.contains("Bearer"), "{words}");
        assert!(!words.to_lowercase().contains("door") && !words.contains("HTTP"), "fix125: a person reads `address`, not the code's words: {words}");
    }
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.quiet_of(chat::QuietKey::Tools).map(|quiet| quiet.word.as_str()), Some("No tools"), "{:?}", log.describe());
}

#[test]
fn a_request_that_is_refused_again_with_no_door_is_a_failure_like_any_other() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    talk.hears(cannot_reach(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    talk.hears(cannot_reach(3));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"], "no third way");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert!(talk.plain().contains("no session: Internal error"), "{}", talk.plain());
}

#[test]
fn a_request_that_carried_no_door_is_not_asked_for_again() {
    let mut talk = Talk::new(Options { mcp_servers: Vec::new(), tools: crate::config::ChatTools::None, ..dsh() });
    up_with(&mut talk, takes_an_address());
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
    talk.hears(cannot_reach(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "nothing was refused for a door");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
}

#[test]
fn a_sign_in_that_is_wanted_is_not_taken_for_a_door_that_could_not_be_reached() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the door is not what it refused");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert!(!talk.plain().contains("could not reach Cursio's tools"), "{}", talk.plain());
}

#[test]
fn a_session_that_another_program_holds_is_not_taken_for_a_door_that_could_not_be_reached() {
    let mut talk = Talk::new(Options { resume: Some("s0".into()), ..dsh() });
    up_with(&mut talk, json!({"loadSession": true, "mcpCapabilities": {"http": true}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    let said = crate::acp::engine::HELD_SESSION_PHRASES[0];
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": said}}}));
    assert!(!talk.plain().contains("could not reach Cursio's tools"), "{}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "it waits for the other program to let go, with the door it had");
}

#[test]
fn the_agent_that_took_the_door_has_the_words_it_had() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    talk.hears(session(2));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::Tools, .. })), "{told:?}");
    assert!(!talk.plain().contains("could not reach Cursio's tools"), "{}", talk.plain());
}
