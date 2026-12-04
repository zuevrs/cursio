//! Cursio's tools for an agent that takes tool servers at an address and no program (`dsh --profile acp`, build88 h3): the engine opens a
//! door for the Thread (`mcp_http`) and says its address and its key in the request that begins the session, in place of the program that
//! every other agent is told to start. What was said before of an agent that takes none stays as it was.

use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration as Wait;

/// A Thread of dsh with tools at the level `panes`, as the window starts it (`cursio acp --tools panes`).
pub(super) fn dsh() -> Options {
    Options { name: Some("dsh".into()), tools: crate::config::ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() }
}

/// What dsh says in `initialize` of how it takes tool servers.
pub(super) fn takes_an_address() -> Value {
    json!({"mcpCapabilities": {"http": true}})
}

/// The tool servers of the request that was sent after `initialize`.
pub(super) fn servers_of(talk: &Talk) -> Vec<Value> {
    talk.sent[1]["params"]["mcpServers"].as_array().expect("a list of tool servers").clone()
}

/// One POST to a door, as an agent's client makes it: what the door said, as its status and its body.
pub(super) fn knock(url: &str, bearer: Option<&str>, message: &Value) -> (u16, String) {
    let address = url.strip_prefix("http://").and_then(|rest| rest.split('/').next()).expect("an address");
    let mut stream = TcpStream::connect(address).expect("the door is there");
    stream.set_read_timeout(Some(Wait::from_secs(10))).unwrap();
    let body = message.to_string();
    let key = bearer.map(|key| format!("Authorization: Bearer {key}\r\n")).unwrap_or_default();
    let head = format!("POST /mcp HTTP/1.1\r\nHost: {address}\r\n{key}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    let status = answer.split_whitespace().nth(1).and_then(|word| word.parse().ok()).unwrap_or(0);
    (status, answer.split_once("\r\n\r\n").map(|(_, body)| body.to_string()).unwrap_or_default())
}

pub(super) fn key_of(server: &Value) -> String {
    server["headers"][0]["value"].as_str().expect("a header").strip_prefix("Bearer ").expect("a bearer").to_string()
}

pub(super) fn url_of(server: &Value) -> String {
    server["url"].as_str().expect("an address").to_string()
}

#[test]
fn dsh_is_given_the_tools_as_an_address_with_a_key_and_not_as_a_program() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 1, "{servers:?}");
    let server = &servers[0];
    assert_eq!((&server["type"], &server["name"]), (&json!("http"), &json!("cursio")));
    let url = url_of(server);
    assert!(url.starts_with("http://127.0.0.1:") && url.ends_with("/mcp"), "{url}");
    assert_eq!(server["headers"].as_array().map(Vec::len), Some(1), "{server}");
    assert_eq!(server["headers"][0]["name"], "Authorization");
    let key = key_of(server);
    assert_eq!(key.len(), 64, "32 random bytes in hex");
    // No program, no argument, no variable: nothing of how Cursio would have been started is told to an agent that cannot start it.
    for field in ["command", "args", "env"] {
        assert!(server.get(field).is_none(), "{field} in {server}");
    }
}

#[test]
fn the_address_that_was_given_answers_with_the_key_and_the_tools_of_the_level_and_to_nobody_else() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let server = servers_of(&talk).remove(0);
    let (url, key) = (url_of(&server), key_of(&server));
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let (status, body) = knock(&url, Some(&key), &list);
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    let names: Vec<&str> = said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str()).collect();
    assert!(names.contains(&"pane_list"), "the tools of the level `panes`: {names:?}");
    // Anybody else that reaches the port is told no: the key is what tells the agent of this Thread from the rest.
    assert_eq!(knock(&url, None, &list).0, 401);
    assert_eq!(knock(&url, Some(&"0".repeat(64)), &list).0, 401);
}

#[test]
fn an_agent_that_a_card_says_takes_programs_is_given_the_program_whatever_it_says_of_an_address() {
    // fix188 t2: Codex is not in this list any more: its card says `Http` since the flip, and `acp::tests::doors` has its own tests.
    // Mended to the new fact (2026-11-19): Cursor Agent is not in it either. Its card says `Http` too, and the same file of `doors` has its tests.
    // Mended to the new fact (b4733): OpenCode is not in it either. Its card says `Http` too, and `opencode_asks` has its tests.
    // Mended to the new fact (Gemini CLI's question tool): Gemini CLI is not in it either. It lacks a question tool of its own and its real handshake allows an address, so its card says `Http` too, and `gemini_question_tool` has its tests.
    for name in ["claude", "grok", "omp", "pi"] {
        let mut talk = Talk::new(Options { name: Some(name.into()), ..dsh() });
        up_with(&mut talk, takes_an_address());
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{name}: the entry is the program's, as it ever was");
    }
}

#[test]
fn an_agent_with_no_card_that_refuses_the_program_and_said_it_takes_an_address_is_asked_once_more_that_way() {
    let mut talk = Talk::new(Options { name: None, ..dsh() });
    up_with(&mut talk, takes_an_address());
    // Asked as every agent is: with the program.
    assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()]);
    talk.hears(refuses_servers(2));
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    let again = talk.sent.last().unwrap()["params"]["mcpServers"].as_array().unwrap().clone();
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!((&again[0]["type"], &again[0]["name"]), (&json!("http"), &json!("cursio")));
    // Refused that way too: it takes neither, and is asked once more with none, as an agent that takes none always was, with the words that say so.
    talk.hears(refuses_servers(3));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new", "session/new"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]));
    assert_eq!(talk.plain().matches("does not take tools").count(), 1, "{}", talk.plain());
    // And the same refusal once more is the end of it: no fourth way.
    talk.hears(refuses_servers(4));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new", "session/new"]);
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn an_agent_that_says_nothing_of_an_address_and_refuses_the_program_is_not_given_a_door() {
    let mut talk = Talk::new(Options { name: None, ..dsh() });
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(talk.sent.last().unwrap()["params"]["mcpServers"], json!([]));
    assert_eq!(talk.plain().matches("does not take tools").count(), 1, "{}", talk.plain());
}

#[test]
fn a_thread_that_has_no_tools_is_given_no_door() {
    let mut talk = Talk::new(Options { mcp_servers: Vec::new(), tools: crate::config::ChatTools::None, ..dsh() });
    up_with(&mut talk, takes_an_address());
    assert_eq!(talk.sent[1]["params"]["mcpServers"], json!([]));
}

#[test]
fn a_session_that_is_gone_back_to_is_given_the_door_too() {
    for (capabilities, method) in [
        (json!({"loadSession": true, "mcpCapabilities": {"http": true}}), "session/load"),
        (json!({"sessionCapabilities": {"resume": {}}, "mcpCapabilities": {"http": true}}), "session/resume"),
    ] {
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..dsh() });
        up_with(&mut talk, capabilities);
        assert_eq!(talk.sent[1]["method"], method);
        assert_eq!(talk.sent[1]["params"]["sessionId"], "sess-9");
        let servers = servers_of(&talk);
        assert_eq!((servers.len(), &servers[0]["type"]), (1, &json!("http")), "{method}");
    }
}

#[test]
fn the_door_is_shut_when_the_agent_ends() {
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let url = url_of(&servers_of(&talk)[0]);
    let address = url.strip_prefix("http://").and_then(|rest| rest.split('/').next()).unwrap().to_string();
    assert!(TcpStream::connect(&address).is_ok(), "the door is open while the agent is");
    talk.ev(Ev::Gone(Some(1)));
    let began = std::time::Instant::now();
    while TcpStream::connect(&address).is_ok() {
        assert!(began.elapsed() < crate::testkit::slack_for(Wait::from_secs(10)), "the door is still open after the agent ended");
        std::thread::sleep(Wait::from_millis(50));
    }
}

#[test]
fn the_programs_of_the_library_and_of_the_folder_are_left_out_for_an_agent_that_takes_an_address_only_and_it_is_said_once() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec![], env: vec![] };
    let mut talk = Talk::new(Options { mcp_servers: vec![cursio_server(&["mcp"]), db], ..dsh() });
    up_with(&mut talk, takes_an_address());
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 1, "only Cursio's own, as an address: {servers:?}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    let told = talk.heard();
    let notes: Vec<&String> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text), _ => None }).collect();
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(notes[0].contains("db") && notes[0].contains("address"), "{}", notes[0]);
}

#[test]
fn the_footer_says_nothing_of_dshs_tools_while_its_address_is_open_and_never_that_it_has_none() {
    // Mended to the new fact (fix394, his A801 after A754): the empty Thread of dsh is the one of every other agent, so the footer no longer says
    // `Tools: panes` while the address is open and well (the Tools page of Settings says which tools). What it says for an address that did not open or
    // was not reached is `No tools`, as it was (`door_unreached.rs`, and `door.rs` for the one that would not open).
    let mut talk = Talk::new(dsh());
    up_with(&mut talk, takes_an_address());
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is up: {told:?}");
    // No word of tools at all: not the one that said the address was open, and not the one of an agent that has none.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert!(log.quiet.iter().all(|(_, quiet)| !quiet.word.starts_with("Tools:") && quiet.word != "No tools"), "no word of the tools in the footer: {:?}", log.describe());
    assert!(log.quiet_of(chat::QuietKey::ToolsHttp).is_none() && log.quiet_of(chat::QuietKey::Tools).is_none(), "{:?}", log.describe());
    // The address IS open and the agent has its tools: the screen's one line says it (a Terminal form has no footer), and never says that dsh takes none.
    // fix125: the word is `address` (it was `HTTP` and a door, words that a person has never met).
    assert!(talk.plain().contains("takes tools at an address"), "{}", talk.plain());
    assert!(!talk.plain().contains("does not take tools"), "{}", talk.plain());
    // Plain words: not the address, not the key, and none of the code's own words for it.
    let screen = talk.plain();
    assert!(!screen.contains("127.0.0.1") && !screen.contains("Bearer"), "{screen}");
    assert!(!screen.to_lowercase().contains("door") && !screen.contains("HTTP"), "fix125: a person reads `address`, not the code's words: {screen}");
}

#[test]
fn the_level_that_the_person_set_is_the_level_of_the_address_and_the_footer_says_nothing_of_it() {
    for (level, args, word, types_into_panes) in [
        (crate::config::ChatTools::Read, vec!["mcp", "--read-only"], "read", false),
        (crate::config::ChatTools::All, vec!["mcp", "--all"], "all", true),
    ] {
        let mut talk = Talk::new(Options { tools: level, mcp_servers: vec![cursio_server(&args)], ..dsh() });
        up_with(&mut talk, takes_an_address());
        let server = servers_of(&talk).remove(0);
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{word}: {told:?}");
        // The level is the address's own (the tools it lists), and the screen's line says it; the footer does not.
        assert!(talk.plain().contains(&format!("Cursio's tools ({word})")), "{word}: {}", talk.plain());
        let (_, body) = knock(&url_of(&server), Some(&key_of(&server)), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        let said: Value = serde_json::from_str(&body).expect("JSON");
        let names: Vec<&str> = said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str()).collect();
        assert_eq!(names.contains(&"pane_send"), types_into_panes, "{word}: {names:?}");
    }
}

#[test]
fn an_agent_that_takes_none_has_the_same_footer_word_and_reason_as_it_ever_had() {
    // Not dsh, no card, no word of an address: the one that never changed.
    let mut talk = Talk::new(Options { name: None, ..dsh() });
    up_with(&mut talk, json!({}));
    talk.hears(refuses_servers(2));
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    let said = told.iter().find_map(|event| match event {
        chat::Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(quiet) } => Some(quiet.clone()),
        _ => None,
    });
    let quiet = said.unwrap_or_else(|| panic!("the word of an agent that takes none: {told:?}"));
    assert_eq!(quiet.word, "No tools");
    assert_eq!(quiet.reason, "Fake Agent 1.2 does not take tools from other programs, so this Thread has none of Cursio's.");
    assert_eq!(quiet.what_to_do, "Nothing to do: this is how this agent works.");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp, .. })), "{told:?}");
}
