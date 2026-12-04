//! Gemini CLI asks the person with Cursio's own question tool. Asked for its question tool, a real Gemini CLI said in every mode, `plan` too, that it has none (`ask_user` is not in its tool list)
//! and asked in plain text (the cell X3 C08 of 2026-12-06), and its real `initialize` (0.68.0, `vendors/traces/gemini/gemini_read.jsonl`) says `mcpCapabilities` `{"http": true, "sse": true}`. So its card says
//! that it lacks a question tool and takes its tools at an address (`vendors/gemini.rs`): the Thread's door lists Cursio's, the briefing of its first turn tells it how to ask, a call of the tool is the card
//! that the questions of every other agent are, and the person's choice goes back as the result of its call. A Gemini that says no address is given the program as it ever was. Hermes Agent lacks a question
//! tool too and is not given one: its real `initialize` has no `mcpCapabilities`, and the program has no one to ask (the comment over its card's `lacks_question_tool`).
//!
//! No Gemini is started: what it says in `initialize` is the recorded handshake. NOT seen: a call of the tool by a real Gemini (owed: X3 C08 in a trial build).

use super::tool_ask::{Thread, colour, the_ask};
use super::tools_door::{key_of, knock, servers_of, url_of};
use super::*;
use crate::briefing::{Fact, thread_briefing};
use crate::config::ChatTools;
use crate::hint::Kept;
use crate::vendors::VendorId;
use std::sync::mpsc;

/// What the recorded Gemini CLI 0.68.0 said in `initialize`: `loadSession`, what its prompt takes, and that it takes tool servers over `http` and `sse`.
fn recorded_says() -> Value {
    let first = include_str!("../../vendors/traces/gemini/gemini_read.jsonl").lines().next().expect("the answer to initialize");
    let record: Value = serde_json::from_str(first).expect("JSON");
    record["result"]["agentCapabilities"].clone()
}

/// A Thread of Gemini CLI with the tools at the level `panes` and these tool servers, as the window starts it.
fn gemini_with(servers: Vec<McpServerSpec>) -> Options {
    Options { name: Some("gemini".into()), tools: ChatTools::Panes, mcp_servers: servers, ..chatty() }
}

/// A Thread of Gemini CLI that takes its tools at the address, listened to, as `tool_ask::thread` is for dsh.
fn gemini_thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    let server = servers_of(&talk).remove(0);
    assert_eq!(server["type"], "http", "Gemini says it takes an address, and its card gives it its tools there: {server}");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

/// The names of the tools that the address lists.
fn tools_at(url: &str, key: &str) -> Vec<String> {
    let (status, body) = knock(url, Some(key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn the_card_of_gemini_says_that_it_lacks_a_question_tool_and_takes_its_tools_at_an_address_and_the_recorded_handshake_allows_it() {
    let card = VendorId::Gemini.spec();
    assert!(card.lacks_question_tool, "a real Gemini said that it has none");
    assert_eq!(card.tools_door, crate::vendors::ToolsDoor::Http, "the tool is listed only by the address of the Thread");
    assert!(!card.refuses_programs, "the person's own tool servers still go beside the address");
    assert_eq!(recorded_says()["mcpCapabilities"]["http"], true, "its real answer says it takes an address");
}

#[test]
fn gemini_that_says_it_takes_an_address_is_given_the_tools_at_one_with_the_question_tool_and_the_programs_of_the_library_beside_it() {
    let db = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] };
    let (tx, _events) = mpsc::channel();
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"]), db.clone()]));
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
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
fn a_question_that_gemini_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call() {
    let mut thread = gemini_thread();
    thread.at_work();
    let sent_before = thread.talk.sent.len();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (ask, shape, offers) = the_ask(&told);
    // The card is the one that the questions of every agent are: whose it is in its head, then the agent's own header; the rows are its labels, each with what it means.
    assert_eq!(shape.head.as_deref(), Some("gemini asks \u{b7} Colour"), "the name is the one the window started the Thread with");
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
fn a_gemini_that_says_nothing_of_an_address_is_given_the_program_as_it_ever_was_and_the_thread_says_once_that_it_cannot_ask_with_a_card() {
    // Another version could say that it takes no address, or nothing of how it takes tool servers.
    for said in [json!({"loadSession": true}), json!({"mcpCapabilities": {"http": false, "sse": true}})] {
        let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
        up_with(&mut talk, said.clone());
        // Byte for byte what every agent that starts programs is given: no address, no door opened for it.
        assert_eq!(servers_of(&talk), vec![cursio_server(&["mcp"]).to_json()], "{said}");
        let mut told = talk.heard();
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
        told.extend(talk.heard());
        let notes: Vec<&str> = told
            .iter()
            .filter_map(|event| match event {
                chat::Event::Note { text, bad: false } if text.contains("question card") => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), 1, "{told:?}");
        // The plain sentence first, with the agent as its card names it, and the reason under it, in words that say `address` and never `door` or `HTTP`.
        assert!(notes[0].starts_with("Gemini CLI cannot use Cursio's question card, so where it needs an answer it asks in words.\n"), "{}", notes[0]);
        assert!(!notes[0].to_lowercase().contains("door") && !notes[0].contains("HTTP"), "a person reads `address`: {}", notes[0]);
    }
}

#[test]
fn the_first_turn_of_a_gemini_with_the_address_tells_it_how_to_ask_and_the_briefing_is_for_the_cards_that_lack_the_tool_only() {
    // The first turn of a Thread that tells where it runs carries the note, and in it the way to ask: with ours, since the tool is at the address.
    let mut talk = Talk::new(gemini_with(vec![cursio_server(&["mcp"])]));
    talk.engine.tells_where_by(|| true);
    talk.engine.custom_instructions_by(String::new);
    let (tx, _events) = mpsc::channel();
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, recorded_says());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "ask me something".into(), files: vec![] });
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("the first turn was sent").to_string();
    assert!(prompt.contains(crate::mcp::ask::NAME), "the note of the first turn names the tool that asks: {prompt}");

    // The words are the card's data and not a name: Gemini CLI is told, at every level that gives tools, and Droid, Devin, Antigravity and Hermes Agent are not (Droid, Devin and Antigravity ask through
    // `elicitation/create`, which the Thread takes; Hermes Agent has none of its own and cannot be given ours, as the comment over its card says).
    for tools in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let said = thread_briefing(Some(VendorId::Gemini.spec()), tools, true, false, Kept::TODAY);
        let words = said.words_of(Fact::Ask).unwrap_or_else(|| panic!("{tools:?}: Gemini CLI is told how to ask where it has the tool"));
        assert!(words.contains(crate::mcp::ask::NAME) && !words.contains("Outside"), "{tools:?}: it has no question tool of its own in any mode: {words}");
        for other in [VendorId::Droid, VendorId::Devin, VendorId::Antigravity, VendorId::Hermes] {
            let told = thread_briefing(Some(other.spec()), tools, true, false, Kept::TODAY);
            assert!(told.words_of(Fact::Ask).is_none(), "{tools:?}: {} is told nothing of Cursio's question tool", other.spec().key);
        }
    }
    assert!(thread_briefing(Some(VendorId::Gemini.spec()), ChatTools::None, true, false, Kept::TODAY).words_of(Fact::Ask).is_none(), "no tools, no question tool to tell of");
}
