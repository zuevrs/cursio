//! Standing at another turn of the session that omp is in (`Input::GoToTurn`, omp's RPC `navigate_tree`): what the engine asks, what the bridge sends omp and in what order,
//! what it tells the engine of the answer, and what the Thread is left with when omp cannot. The words of the command are not in the list of omp that is kept (the published
//! 18.6.1 has no such command): the frames here are what the bridge sends, with the id of the turn as `targetId` (the name omp's own `navigateTree(targetId, ...)` gives it)
//! and as `entryId` (the name that its `branch` and `fork` give it), with `summarize: false` as its own rewind in place says it, and the answer is what that function returns (`{cancelled, editorText}`).
//! Nothing here runs omp.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcCommand, parse_command};
use crate::acp::wire::{Failure, Message};

/// An omp Thread that is up, with one turn done in it ("hello", "Hi there."): the session is `s1`, in a folder of its own. What an engine saves of the messages that wait is
/// keyed by folder and session and read again when a session is gone back to, so the folder that the other tests share would hand this Thread whatever one of them left waiting.
fn omp_thread() -> Talk {
    let mut talk = Talk::new(Options { omp_rpc: true, cwd: std::path::PathBuf::from("/work/go-to-turn"), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default")}));
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "compact", "description": "Compact the context"}]}));
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    talk.update(said("Hi there."));
    let turn = talk.sent.last().expect("the prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk
}

fn asked_id(talk: &Talk) -> Value {
    talk.sent.last().expect("a request")["id"].clone()
}

fn load_answer(talk: &Talk, session: &str) -> Value {
    let mut result = omp_session("anthropic/claude-sonnet-4-5", "auto", &["low", "high"], "default");
    result["sessionId"] = json!(session);
    json!({"jsonrpc": "2.0", "id": asked_id(talk), "result": result})
}

fn log_of(told: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log
}

/// The `type` of each command that went to omp.
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

fn request(id: u64, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

fn load_at(leaf: Option<&str>, session: &str) -> String {
    let mut params = json!({"sessionId": session, "cwd": "/w", "mcpServers": []});
    if let Some(leaf) = leaf {
        params["leaf"] = json!(leaf);
    }
    request(5, "session/load", params)
}

fn answer(command: &str, success: bool, data: Value) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": success, "data": data}).to_string()
}

fn failure(command: &str, why: &str) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": false, "error": why}).to_string()
}

/// The updates of the kind `kind` that the bridge made, with where in the list of what it told each stands.
fn updates(told: &[Message], kind: &str) -> Vec<(usize, Value)> {
    told.iter()
        .enumerate()
        .filter_map(|(at, message)| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == kind => Some((at, params["update"].clone())),
            _ => None,
        })
        .collect()
}

fn the_way() -> String {
    answer("get_messages", true, json!({"messages": [
        {"role": "user", "content": "first"},
        {"role": "assistant", "content": [{"type": "text", "text": "Done."}]},
    ]}))
}

#[test]
fn the_command_is_written_with_the_turn_under_both_of_the_names_omp_gives_an_entry() {
    let go = RpcCommand::NavigateTree { target_id: "u4".into(), entry_id: "u4".into(), summarize: false };
    assert_eq!(serde_json::to_value(&go).unwrap(), json!({"type": "navigate_tree", "targetId": "u4", "entryId": "u4", "summarize": false}));
    assert_eq!(go.kind_name(), "navigate_tree");
    let framed = go.clone().into_frame("req_3").to_json_line();
    let back = parse_command(&framed).unwrap_or_else(|| panic!("{framed} is read back"));
    assert_eq!((back.id.as_deref(), back.command), (Some("req_3"), go));
}

// ---- the engine ----

#[test]
fn the_session_the_thread_is_in_is_asked_for_with_the_place_and_the_window_is_told_nothing_until_omp_has_moved() {
    let mut talk = omp_thread();
    talk.says(chat::Input::GoToTurn { id: "u4".into() });
    let load = talk.sent.last().expect("it asks the agent").clone();
    assert_eq!(load["method"], "session/load");
    assert_eq!(load["params"]["sessionId"], "s1", "the session it is in: omp moves inside it");
    assert_eq!(load["params"]["leaf"], "u4");
    assert!(talk.heard().is_empty(), "the Thread stays as it is while omp answers: {:?}", talk.chat);
}

#[test]
fn when_omp_has_moved_the_window_is_told_the_thread_of_the_new_place_from_the_beginning_and_none_of_the_old() {
    let mut talk = omp_thread();
    talk.says(chat::Input::GoToTurn { id: "u4".into() });
    in_session(&mut talk, "s1", user_said("m1", "first"));
    in_session(&mut talk, "s1", said("Done."));
    let answer = load_answer(&talk, "s1");
    talk.hears(answer);
    let told = talk.heard();
    assert_eq!(told.first(), Some(&chat::Event::Reset), "what the window has is dropped first: {told:?}");
    let joined = log_of(told).describe().join("\n");
    assert!(joined.contains("first") && joined.contains("Done."), "{joined}");
    assert!(!joined.contains("hello") && !joined.contains("Hi there."), "nothing of the branch that was left: {joined}");
    // The place was for that one request: a session that is gone back to after it is gone back to as it always was.
    let before = talk.sent.len();
    talk.says(chat::Input::OpenSession { session: "/home/p/.omp/agent/sessions/--w--/2026-10-27T01-00-00_beef.jsonl".into() });
    let next = talk.sent.last().expect("it asks the agent").clone();
    assert!(talk.sent.len() > before, "it is asked for: {:?}", talk.heard());
    assert!(next["params"].get("leaf").is_none(), "{next}");
}

#[test]
fn when_omp_cannot_move_the_thread_is_as_it_was_says_why_and_the_place_is_forgotten() {
    let mut talk = omp_thread();
    talk.says(chat::Input::GoToTurn { id: "u9".into() });
    let id = asked_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "omp did not move to that turn: Entry u9 not found"}}));
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::Note { text, bad: true }] if text.starts_with("Could not go to that turn") && text.contains("Entry u9 not found")), "one line, and no Reset: {told:?}");
    talk.says(chat::Input::Resend);
    let joined = log_of(talk.heard()).describe().join("\n");
    assert!(joined.contains("Hi there."), "the Thread that was left: {joined}");
    talk.says(chat::Input::OpenSession { session: "/home/p/.omp/agent/sessions/--w--/2026-10-27T01-00-00_beef.jsonl".into() });
    assert!(talk.sent.last().expect("it asks the agent")["params"].get("leaf").is_none());
}

#[test]
fn a_turn_that_is_running_is_not_left_for_a_place_and_the_place_is_not_kept() {
    let mut talk = omp_thread();
    talk.says(chat::Input::Say { text: "work".into(), files: vec![] });
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::GoToTurn { id: "u4".into() });
    assert_eq!(talk.sent.len(), before, "nothing goes to the agent");
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::Note { text, bad: false }] if text.contains("Stop the turn")), "{told:?}");
    // The turn ends, and a session that is gone back to after it carries no place.
    let turn = talk.sent.last().expect("the prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::OpenSession { session: "/home/p/.omp/agent/sessions/--w--/2026-10-27T01-00-00_beef.jsonl".into() });
    assert!(talk.sent.last().expect("it asks the agent")["params"].get("leaf").is_none());
}

#[test]
fn an_agent_that_is_not_omp_is_not_asked_to_stand_anywhere() {
    let mut talk = Talk::new(chatty());
    up_with(&mut talk, omp_capabilities());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    let before = talk.sent.len();
    talk.says(chat::Input::GoToTurn { id: "u4".into() });
    assert_eq!(talk.sent.len(), before, "only omp's bridge moves inside a session");
    let told = talk.heard();
    assert!(matches!(told.as_slice(), [chat::Event::Note { text, bad: false }] if text.contains("cannot open another session")), "{told:?}");
}

#[test]
fn a_place_with_no_name_is_no_place() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::GoToTurn { id: "  ".into() });
    assert_eq!(talk.sent.len(), before);
    assert!(talk.heard().is_empty());
}

// ---- the bridge ----

#[test]
fn a_load_of_the_session_omp_is_in_with_a_place_moves_there_before_it_reads_what_lies_on_the_way() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&load_at(Some("u4"), "omp-rpc-1"));
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), ["navigate_tree", "get_messages", "get_state"], "omp takes its commands in turn, so what it says of the session is of the new place");
    let go: Value = serde_json::from_str(&sent[0]).expect("a line of JSON");
    assert_eq!((go["targetId"].as_str(), go["entryId"].as_str()), (Some("u4"), Some("u4")));
    assert_eq!(go["summarize"], json!(false), "omp is asked for no summary of the branch that is left, as its own rewind in place asks");
}

#[test]
fn a_load_with_no_place_is_what_it_was() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&load_at(None, "omp-rpc-1"));
    assert_eq!(types(&sent), ["get_messages", "get_state"]);
    let (sent, _) = bridge.from_engine(&load_at(Some(""), "omp-rpc-1"));
    assert_eq!(types(&sent), ["get_messages", "get_state"], "an empty place is none");
}

#[test]
fn a_place_that_comes_with_another_session_is_not_moved_to() {
    // Standing at a turn is a thing inside the session that omp is in: with another session the switch is what it was, and nothing is moved in it.
    let mut bridge = OmpRpcBridge::new();
    // The file is named by its whole path as the system writes it: `/tmp/another.jsonl` is no whole path on Windows, which wants a drive, and a name that is no whole
    // path is taken for the id of a session, which the bridge does not switch to.
    let another = std::env::temp_dir().join("another.jsonl");
    let (sent, _) = bridge.from_engine(&load_at(Some("u4"), &another.to_string_lossy()));
    assert_eq!(types(&sent), ["switch_session", "get_messages", "get_state"]);
}

#[test]
fn a_move_that_worked_goes_on_to_the_session_and_gives_the_words_of_the_turn_back_after_it() {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_engine(&load_at(Some("u4"), "omp-rpc-1"));
    let (sent, told) = bridge.from_rpc(&answer("navigate_tree", true, json!({"cancelled": false, "editorText": "Add the test as a table instead"})));
    assert!(sent.is_empty() && told.is_empty(), "the load is not over: {sent:?} {told:?}");
    let (_, told) = bridge.from_rpc(&the_way());
    assert_eq!(updates(&told, "user_message_chunk").len(), 1, "{told:?}");
    assert_eq!(updates(&told, "agent_message_chunk").len(), 1, "{told:?}");
    let (_, told) = bridge.from_rpc(&answer("get_state", true, json!({"sessionId": "omp-rpc-1", "sessionName": "Live session"})));
    let opened = told.iter().position(|message| matches!(message, Message::Response { result: Ok(_), .. })).expect("the load is answered");
    let words = updates(&told, "set_editor_text");
    assert_eq!(words.len(), 1, "{told:?}");
    assert_eq!(words[0].1["text"], "Add the test as a table instead");
    assert!(words[0].0 > opened, "the words come after the Thread has been told again, so that they are not taken away with it: {told:?}");
    // They were for that load alone.
    bridge.from_engine(&load_at(None, "omp-rpc-1"));
    bridge.from_rpc(&answer("navigate_tree", true, json!({"cancelled": false})));
    let (_, told) = bridge.from_rpc(&answer("get_state", true, json!({"sessionId": "omp-rpc-1"})));
    assert!(updates(&told, "set_editor_text").is_empty(), "{told:?}");
}

#[test]
fn a_move_that_gave_no_words_gives_none_back() {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_engine(&load_at(Some("a2"), "omp-rpc-1"));
    bridge.from_rpc(&answer("navigate_tree", true, json!({"cancelled": false})));
    bridge.from_rpc(&the_way());
    let (_, told) = bridge.from_rpc(&answer("get_state", true, json!({"sessionId": "omp-rpc-1"})));
    assert!(told.iter().any(|message| matches!(message, Message::Response { result: Ok(_), .. })), "{told:?}");
    assert!(updates(&told, "set_editor_text").is_empty(), "{told:?}");
}

#[test]
fn a_move_that_omp_refused_fails_the_load_in_omps_words_and_what_it_then_says_of_the_session_is_not_told() {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_engine(&load_at(Some("u9"), "omp-rpc-1"));
    let (_, told) = bridge.from_rpc(&failure("navigate_tree", "Entry u9 not found"));
    let refused: Vec<&Failure> = told.iter().filter_map(|message| match message { Message::Response { result: Err(why), .. } => Some(why), _ => None }).collect();
    assert_eq!(refused.len(), 1, "{told:?}");
    assert!(refused[0].message.contains("Entry u9 not found"), "{}", refused[0].message);
    // The messages that were asked for next are of the place omp stayed at: the Thread was told nothing of them, and the load is not answered twice.
    let (_, told) = bridge.from_rpc(&the_way());
    assert!(updates(&told, "user_message_chunk").is_empty() && updates(&told, "agent_message_chunk").is_empty(), "{told:?}");
    let (_, told) = bridge.from_rpc(&answer("get_state", true, json!({"sessionId": "omp-rpc-1"})));
    assert!(!told.iter().any(|message| matches!(message, Message::Response { .. })), "{told:?}");
    assert!(updates(&told, "set_editor_text").is_empty(), "{told:?}");
}

#[test]
fn a_move_that_omp_cancelled_is_a_refusal_too_and_says_so() {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_engine(&load_at(Some("u4"), "omp-rpc-1"));
    let (_, told) = bridge.from_rpc(&answer("navigate_tree", true, json!({"cancelled": true})));
    let refused: Vec<&Failure> = told.iter().filter_map(|message| match message { Message::Response { result: Err(why), .. } => Some(why), _ => None }).collect();
    assert_eq!(refused.len(), 1, "{told:?}");
    assert!(refused[0].message.contains("cancelled"), "{}", refused[0].message);
}

#[test]
fn an_answer_to_a_move_that_nobody_asked_for_changes_nothing() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_rpc(&answer("navigate_tree", true, json!({"cancelled": false, "editorText": "words"})));
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
    let (sent, told) = bridge.from_rpc(&failure("navigate_tree", "nope"));
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
}
