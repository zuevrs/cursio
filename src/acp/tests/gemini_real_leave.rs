//! The ask that a real Gemini CLI 0.68.0 made on 2026-12-06 to be let call Cursio's own question tool (`vendors/traces/gemini/gemini_question`): the Thread lets that call go once, with no card of its own, so that the
//! one card of the whole exchange is the question that the tool puts. The agent's lines here are the recording's own (its handshake, the session, the start of the call and the request for leave, and the end of the
//! call that says what the person chose); the call of the tool at the Thread's door is made as the agent's program makes it, since no recording of the agent's side holds it. `gemini_question_tool` has the same walk
//! with an imitation of the request and every case in which the ask is a card.
//!
//! The words of the QUESTION are an imitation: the agent's title for the call is cut at 300 characters before the question, and the third answer is cut in it too, so the question has the two options that the title
//! shows, with the header, the id and the words of each that it holds, and a sentence of its own.

use super::tool_ask::{Thread, the_ask};
use super::tools_door::{key_of, servers_of, url_of};
use super::*;
use crate::config::ChatTools;
use std::sync::mpsc;

const RECORDED: &str = include_str!("../../vendors/traces/gemini/gemini_question.jsonl");

/// The lines of the recording that the agent said.
fn agent_lines() -> Vec<Value> {
    RECORDED.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter(|line| line.get("jsonrpc").is_some()).collect()
}

/// The first line of the recording with this method, and for a `session/update` this kind of update.
fn first_of(method: &str, kind: Option<&str>) -> Value {
    agent_lines()
        .into_iter()
        .find(|line| line["method"] == method && kind.is_none_or(|kind| line["params"]["update"]["sessionUpdate"] == kind))
        .unwrap_or_else(|| panic!("the recording has a {method} {kind:?}"))
}

/// A Thread of Gemini CLI as the window starts it, with the tools at the level `panes`, Cursio's tool server, the capabilities that the recording's `initialize` answered and the session that its `session/new` gave.
fn thread() -> Thread {
    let lines = agent_lines();
    let capabilities = lines[0]["result"]["agentCapabilities"].clone();
    let session = lines[1]["result"]["sessionId"].clone();
    let (tx, events) = mpsc::channel();
    let mut talk = Talk::new(Options { name: Some("gemini".into()), tools: ChatTools::Panes, mcp_servers: vec![cursio_server(&["mcp"])], ..chatty() });
    talk.engine.listen_for_tools(tx);
    up_with(&mut talk, capabilities);
    let server = servers_of(&talk).remove(0);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": session}}));
    talk.heard();
    Thread { talk, events, url: url_of(&server), key: key_of(&server) }
}

#[test]
fn the_recorded_ask_to_call_the_question_tool_is_let_go_once_and_the_one_card_of_it_is_the_question() {
    let mut thread = thread();
    thread.at_work();
    let from = thread.talk.sent.len();
    thread.talk.hears(first_of("session/update", Some("tool_call")));
    let leave = first_of("session/request_permission", None);
    let id = leave["id"].clone();
    thread.talk.hears(leave);
    let told = thread.talk.heard();
    let answers: Vec<&Value> = thread.talk.sent[from..].iter().filter(|line| line["id"] == id && line.get("result").is_some()).collect();
    assert_eq!(answers.len(), 1, "the request is answered once: {:?}", thread.talk.sent_methods());
    assert_eq!(answers[0]["result"]["outcome"], json!({"outcome": "selected", "optionId": "proceed_once"}), "the leave is given for this call only");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no card of the leave: {told:?}");
    // The call that the agent then makes at the Thread's door puts the question, and that is the one card.
    let call = thread.calls(json!({"questions": [{
        "id": "session_focus", "header": "Session focus", "question": "What do you want to do in this session?",
        "options": [
            {"label": "Coding task", "description": "Write, fix, or refactor code in this workspace."},
            {"label": "Explore the codebase", "description": "Look around the project, explain how it works, answer questions."},
        ]
    }]}));
    let told = thread.takes();
    let cards = told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })).count();
    assert_eq!(cards, 1, "the question is the only card of the exchange: {told:?}");
    let (ask, shape, offers) = the_ask(&told);
    assert_eq!(shape.head.as_deref(), Some("gemini asks \u{b7} Session focus"));
    assert_eq!(offers, ["Coding task: Write, fix, or refactor code in this workspace.", "Explore the codebase: Look around the project, explain how it works, answer questions."]);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    // What goes back to the call is, word for word, what the recorded call ended with when its person chose the first answer.
    let ended = first_of("session/update", Some("tool_call_update"));
    let recorded = ended["params"]["update"]["content"][0]["content"]["text"].as_str().expect("the words that the call ended with");
    assert_eq!(said, serde_json::from_str::<Value>(recorded).expect("JSON"));
    assert_eq!(thread.talk.sent[from..].iter().filter(|line| line["id"] == id && line.get("result").is_some()).count(), 1, "and the request is not answered again");
}
