//! The question tool of the unified `cursor-agent` (`asks_by_itself` of Cursor Agent's card). The program has a question tool of its own that it puts to the person as a request (a card with its rows and a free
//! line; the real run of 2026-12-11), and Cursio's own `ask_user_question` was offered beside it with `--tools all`, so its model heard of two. Where the program on the computer is the unified one the Thread
//! is given none of ours; Cursor's own older program, which has none in any mode, is given ours as it was (`doors`). The kind of the program is what the test says it is (`forced`): no real agent is run.

use super::tool_ask::Thread;
use super::tools_door::{key_of, knock, servers_of, url_of};
use super::*;
use crate::vendors::cursor::kind::{ProgramKind, forced};
use std::sync::mpsc;

/// What the real Cursor Agent said in `initialize` of how it takes tool servers: `mcpCapabilities` `{"http": true, "sse": true}`.
fn takes_an_address() -> Value {
    json!({"mcpCapabilities": {"http": true, "sse": true}})
}

/// A Thread of Cursor Agent that takes its tools at the address, listened to, with the tools at the level `panes`.
fn thread() -> Thread {
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(Options { name: Some("cursor".into()), tools: crate::config::ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() });
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, takes_an_address());
    let server = servers_of(&talk).remove(0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

/// The names of the tools that the door of a Thread lists.
fn listed(thread: &Thread) -> Vec<String> {
    let (status, body) = knock(&thread.url, Some(&thread.key), &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    assert_eq!(status, 200, "{body}");
    let said: Value = serde_json::from_str(&body).expect("JSON");
    said["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

/// The words of the notes that a window was told once the session was up.
fn notes_told(talk: &mut Talk) -> Vec<String> {
    let mut told = talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    told.extend(talk.heard());
    told.iter().filter_map(|event| if let chat::Event::Note { text, bad: false } = event { Some(text.clone()) } else { None }).collect()
}

#[test]
fn the_unified_program_is_given_the_tools_of_the_level_and_none_that_asks_the_person_and_the_older_one_is_given_that_too() {
    // The program is not known yet, or is Cursor's own: the question tool is listed after the tools of the level, as it ever was.
    for kind in [ProgramKind::Unknown, ProgramKind::Legacy] {
        let _is = forced(kind);
        let names = listed(&thread());
        assert!(names.contains(&"pane_list".to_string()) && names.contains(&"ask_user_question".to_string()), "{kind:?}: {names:?}");
        assert!(names.contains(&"request_secret".to_string()), "{kind:?}: {names:?}");
    }
    // The unified program has its own: the tools of the level are there and the question tool is not. The tool that asks for a secret is nobody's question tool, so it is listed, alone, as for
    // every agent that is given the door's asker; and for the older program it is listed beside ours.
    let _is = forced(ProgramKind::Unified);
    let names = listed(&thread());
    assert!(names.contains(&"pane_list".to_string()), "{names:?}");
    assert!(!names.contains(&"ask_user_question".to_string()), "{names:?}");
    assert_eq!(names.iter().filter(|name| *name == "request_secret").count(), 1, "{names:?}");
}

#[test]
fn the_unified_programs_own_question_is_one_card_and_its_answer_goes_to_its_request() {
    let _is = forced(ProgramKind::Unified);
    let mut thread = thread();
    thread.at_work();
    thread.talk.hears(cursor_asks(61, json!([{"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]}])));
    let told = thread.talk.heard();
    assert_eq!(told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count(), 1, "{told:?}");
    let (own, _, title, _) = ask_of(&told);
    assert_eq!(title, "Which mode?");
    thread.talk.says(chat::Input::Answer { ask: own, choice: Some(1) });
    let answered = thread.talk.sent.iter().rev().find(|line| line["id"] == 61).expect("its own request was answered");
    assert_eq!(answered["result"]["outcome"]["answers"], json!([{"questionId": "mode", "selectedOptionIds": ["plan"]}]));
}

#[test]
fn a_unified_program_that_takes_no_address_is_not_told_to_ask_in_words_for_it_asks_with_a_card_of_its_own() {
    // The older program that takes no address is told so once, in the plain words that every agent without a question tool of its own is told (`doors`). The unified one has a card of its own for a
    // question, so a note that says it asks in words, or that Cursio cannot give it its tool that asks with a card, would be untrue of it.
    let says = json!({"mcpCapabilities": {"http": false, "sse": true}});
    let mut older = Talk::new(Options { name: Some("cursor".into()), tools: crate::config::ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() });
    up_with(&mut older, says.clone());
    assert!(notes_told(&mut older).iter().any(|note| note.contains("does not take tools at an address")), "the older program is told");
    let _is = forced(ProgramKind::Unified);
    let mut unified = Talk::new(Options { name: Some("cursor".into()), tools: crate::config::ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() });
    up_with(&mut unified, says);
    let notes = notes_told(&mut unified);
    assert!(notes.iter().all(|note| !note.contains("address") && !note.contains("asks in words")), "{notes:?}");
}
