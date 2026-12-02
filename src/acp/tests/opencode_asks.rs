//! OpenCode asks the person with Cursio's own question tool (b4733). `opencode acp` is started with OpenCode's own question tool switched off (`cli::agent_env`: ACP cannot
//! answer one, and the agent would wait for ever), so a Thread of it had no way to put a question with options to the person. Its card says now that it lacks one and takes its
//! tools at an address (`vendors/opencode.rs`), so the Thread's door lists Cursio's, a call of the tool is the card that the questions of every other agent are, and the person's
//! choice goes back to the agent as the result of its call and never as a line of its own. An OpenCode that says it takes no address is given the program as it ever was.
//!
//! No OpenCode is started. What it says in `initialize` is the recorded handshake of 1.2.15 (`vendors/traces/opencode`), which has no word of how it takes tool servers, and the same with
//! `mcpCapabilities` added where a test needs an OpenCode that takes an address: a real one has not said it yet.

use super::tool_ask::{Thread, colour, the_ask};
use super::tools_door::{key_of, knock, servers_of, url_of};
use super::*;
use std::sync::mpsc;

/// What the recorded OpenCode said in `initialize`: `loadSession` and what its prompt takes, and nothing of how it takes tool servers.
fn recorded_says() -> Value {
    let first = include_str!("../../vendors/traces/opencode/opencode_bash.jsonl").lines().next().expect("the answer to initialize");
    let record: Value = serde_json::from_str(first).expect("JSON");
    record["result"]["agentCapabilities"].clone()
}

/// An OpenCode that takes tool servers at an address: what was recorded, with the word that says so.
fn says_it_takes_an_address() -> Value {
    let mut said = recorded_says();
    said["mcpCapabilities"] = json!({"http": true, "sse": true});
    said
}

/// A Thread of OpenCode with the tools at the level `panes` and these tool servers, as the window starts it.
fn opencode_with(servers: Vec<McpServerSpec>) -> Options {
    Options { name: Some("opencode".into()), tools: crate::config::ChatTools::Panes, mcp_servers: servers, ..chatty() }
}

/// A Thread of OpenCode that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh.
fn opencode_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(opencode_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, says_it_takes_an_address());
    let server = servers_of(&talk).remove(0);
    assert_eq!(server["type"], "http", "OpenCode says it takes an address, and its card gives it its tools there: {server}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

/// What the window was told when the session came up: the notes and the footer's words, and the screen's line.
fn up_told(talk: &mut Talk) -> Vec<chat::Event> {
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    told
}

fn notes_in(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect()
}

/// The names of the tools that the address lists.
fn tools_at(url: &str, key: &str) -> Vec<String> {
    let (status, body) = knock(url, Some(key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn opencode_that_says_it_takes_an_address_is_given_the_tools_at_one_with_the_question_tool_and_the_programs_of_the_library_beside_it() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(opencode_with(vec![cursio_server(&["mcp"]), db.clone()]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, says_it_takes_an_address());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let servers = servers_of(&talk);
    assert_eq!(servers.len(), 2, "{servers:?}");
    assert_eq!((&servers[0]["type"], &servers[0]["name"]), (&json!("http"), &json!("cursio")), "Cursio's own tools are the Thread's address, first: {servers:?}");
    assert_eq!(servers[1], db.to_json(), "the person's own program goes beside the address, as every agent that starts programs is given it");
    // `cursio mcp` is not named in the address: not as a command, not by its arguments, not by a variable of the pane.
    for field in ["command", "args", "env"] {
        assert!(servers[0].get(field).is_none(), "{field} in {}", servers[0]);
    }
    // The address lists the tools of the level, then the tool that asks and the tool that asks for a secret.
    let names = tools_at(&url_of(&servers[0]), &key_of(&servers[0]));
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    let last_two: Vec<&str> = names.iter().rev().take(2).map(String::as_str).collect();
    assert_eq!(last_two, ["request_secret", "ask_user_question"], "{names:?}");
}

#[test]
fn a_question_that_opencode_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call() {
    let mut thread = opencode_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    // The card is the one that the questions of every agent are: whose it is in its head, then the agent's own header; the rows are its labels, each with what it means.
    let head = shape.head.clone().unwrap_or_default();
    assert!(head.to_lowercase().starts_with("opencode asks") && head.ends_with("\u{b7} Colour"), "{head}");
    assert_eq!(offers, ["Green: the calm one", "Red: the loud one"]);
    assert!(!shape.multi && shape.step.is_none() && shape.free.is_some(), "{shape:?}");
    // The person picks the second row: the call is answered with its label, as the result of the tool.
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    // Nothing of it went to the agent as a line of its own: the call was the tool's, and the answer is the tool's result.
    let sent = &thread.talk.sent[sent_before..];
    assert!(sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{sent:?}");
    assert!(thread.talk.chat.iter().any(|event| matches!(event, chat::Event::Answered { id, label: Some(label), ok: true } if *id == ask && label.contains("Red"))));
}

#[test]
fn an_opencode_that_says_nothing_of_an_address_is_given_the_program_as_it_ever_was_and_the_thread_says_once_that_it_cannot_ask_with_a_card() {
    // The recorded OpenCode (1.2.15) says nothing of how it takes tool servers, and another could say that it takes no address.
    for said in [recorded_says(), json!({"mcpCapabilities": {"http": false, "sse": true}})] {
        let mut talk = Talk::new(opencode_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let told = up_told(&mut talk);
        let notes: Vec<&str> = notes_in(&told).into_iter().filter(|note| note.contains("question card")).collect();
        assert_eq!(notes.len(), 1, "{:?}", notes_in(&told));
        // The plain sentence first, with the agent as its card names it, and the reason under it, in words that say `address` and never `door` or `HTTP`.
        assert!(notes[0].starts_with("OpenCode cannot use Cursio's question card, so where it needs an answer it asks in words.\n"), "{}", notes[0]);
        assert!(notes[0].ends_with("OpenCode does not take tools at an address, so Cursio cannot give it its tool that asks you with a card."), "{}", notes[0]);
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
        // Its tools are there: the footer does not say `No tools`.
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Quiet { key: chat::QuietKey::ToolsHttp | chat::QuietKey::Tools, .. })), "{told:?}");
    }
}
