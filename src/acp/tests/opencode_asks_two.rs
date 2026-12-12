//! OpenCode 2 asks its own questions. Its question tool is on without a switch and asks with `elicitation/create` (2.4.4), which the Thread shows as the card of every agent's
//! questions, so a Thread of it is given none of Cursio's: not the tool at the Thread's address (`ask_user_question`), not the briefing's word of it, and not the note that says that
//! the agent cannot ask with a card. OpenCode 1 asks with Cursio's own tool, as it did (`opencode_asks.rs`); which of the two it is comes from what the agent answers to `initialize`
//! (`agentInfo.version`). No OpenCode is started: the answer is written here.

use super::tools_door::{key_of, knock, servers_of, url_of};
use super::*;
use std::sync::mpsc;

/// What OpenCode answers to `initialize`: a program that takes tool servers at an address, of the version that is said.
fn hello(version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": {"promptCapabilities": {"image": true, "embeddedContext": true}, "loadSession": true, "mcpCapabilities": {"http": true, "sse": false}},
        "agentInfo": {"name": "OpenCode", "version": version},
        "authMethods": [],
    })
}

/// A Thread of OpenCode with the tools at the level `panes`, listened to, that has heard `initialize` of the version.
fn up(version: &str) -> Talk {
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(options());
    talk.engine.listen_for_tools(tx);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": hello(version)}));
    talk
}

/// The names of the tools that the Thread's address lists.
fn tools_at_the_address(talk: &Talk) -> Vec<String> {
    let servers = servers_of(talk);
    let server = servers.first().unwrap_or_else(|| panic!("a Thread of OpenCode that takes an address is given one: {servers:?}"));
    assert_eq!(server["type"], "http", "{server}");
    let key = key_of(server);
    let (status, body) = knock(&url_of(server), Some(key.as_str()), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

/// What the window was told while the Thread came up: `initialize` and `session/new` are answered.
fn up_told(talk: &mut Talk) -> Vec<chat::Event> {
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    told
}

fn options() -> Options {
    Options {
        name: Some("opencode".into()),
        command: vec!["opencode".into(), "acp".into()],
        tools: crate::config::ChatTools::Panes,
        mcp_servers: vec![cursio_server(&["mcp"])],
        ..chatty()
    }
}

#[test]
fn an_opencode_of_the_2_line_is_given_none_of_cursios_question_tool_and_one_of_the_1_line_is() {
    for (version, gets_cursios) in [("1.19.6", true), ("1.2.15", true), ("2.0.0", false), ("2.4.4", false)] {
        let talk = up(version);
        let names = tools_at_the_address(&talk);
        assert!(names.contains(&"pane_list".to_string()), "{version}: the rest of Cursio's tools are there: {names:?}");
        assert_eq!(names.contains(&"ask_user_question".to_string()), gets_cursios, "{version}: {names:?}");
        // The tool that asks for a secret is nobody's question tool: the 2 line is given it too, alone.
        assert_eq!(names.iter().filter(|name| *name == "request_secret").count(), 1, "{version}: {names:?}");
    }
}

#[test]
fn an_opencode_that_gives_no_version_is_taken_for_the_1_line_and_asks_with_cursios_tool() {
    // Hostile: no `agentInfo`, a version that is not one, and a number where the text should be.
    for info in [json!(null), json!({"name": "OpenCode"}), json!({"name": "OpenCode", "version": "latest"}), json!({"name": "OpenCode", "version": 2})] {
        let (tx, _events) = mpsc::channel();
        let mut talk = Talk::new(options());
        talk.engine.listen_for_tools(tx);
        talk.ev(Ev::Start);
        let mut result = hello("0");
        result["agentInfo"] = info.clone();
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
        let names = tools_at_the_address(&talk);
        assert!(names.contains(&"ask_user_question".to_string()), "{info}: {names:?}");
    }
}

#[test]
fn the_thread_of_an_opencode_of_the_2_line_does_not_say_that_it_cannot_ask_with_a_card_where_it_takes_no_address() {
    // An OpenCode that says it takes no address is given the program, and the Thread says once that the 1 line cannot ask with a card; the 2 line asks by itself, so it says nothing of it.
    for (version, says) in [("1.19.6", true), ("2.4.4", false)] {
        let mut talk = Talk::new(options());
        talk.ev(Ev::Start);
        let mut result = hello(version);
        result["agentCapabilities"]["mcpCapabilities"] = json!({"http": false, "sse": false});
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": result}));
        let told = up_told(&mut talk);
        let notes: Vec<&str> = told
            .iter()
            .filter_map(|event| match event {
                chat::Event::Note { text, .. } if text.contains("at an address") => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), usize::from(says), "{version}: {notes:?}");
    }
}
