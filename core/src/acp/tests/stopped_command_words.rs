//! A command that the person stopped reads the same in a Thread that was there when they pressed Stop and in one that loads the session afterwards. The agent says `failed` of such a command after the Stop
//! has ended its row (Codex: the code of the signal, 143, and nothing else; Hermes Agent: `[Command interrupted]` and exit 130): the Thread that was there keeps the row stopped and gives it those words, and
//! the one that hears the call again as history reads the same words as a stop, so that the row is the same in both.

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// What Hermes Agent said of the command that was stopped, word for word (`captures/hermes-0.23.2-failed-commands.jsonl`).
const HERMES: &str = "terminal result\n- **output:** [Command interrupted]\n- **exit_code:** 130";

/// The agent's telling that a command failed, with the words of `how`: the text of its content, or the exit that the code of the Codex adapter tells.
fn failed_telling(how: &str) -> Value {
    match how.parse::<i64>() {
        Ok(code) => json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "_meta": {"terminal_exit": {"exit_code": code, "signal": null, "terminal_id": "c1"}}}),
        Err(_) => json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "failed", "content": [{"type": "content", "content": {"type": "text", "text": how}}]}),
    }
}

/// A Thread of `vendor` that was asked to run a command, which is at work.
fn command_at_work(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    say(&mut talk, "run it");
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "sleep 60", "kind": "execute", "status": "in_progress", "rawInput": {"command": "sleep 60"}}));
    talk.heard();
    talk
}

/// What the window was told of the end of the call `c1`, in order: whether it said ok, whether it said stopped, and the words.
fn ended_of(told: &[chat::Event]) -> Vec<(bool, bool, Vec<chat::Detail>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::ToolEnded { id, ok, stopped, details, .. } if id == "c1" => Some((*ok, *stopped, details.clone())),
            _ => None,
        })
        .collect()
}

/// The row of the call `c1` once a window has folded what it was told.
fn row_of(told: Vec<chat::Event>) -> chat::Tool {
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { (tool.id == "c1").then(|| tool.clone()) } else { None }).expect("the call is a row of the Thread")
}

/// The Thread where the person pressed Stop while the command ran and the agent said `failed` after it, as it does: what the window was told.
fn told_live(vendor: VendorId, how: &str) -> Vec<chat::Event> {
    let mut talk = command_at_work(vendor);
    talk.says(chat::Input::Cancel);
    talk.update(failed_telling(how));
    ends_turn(&mut talk, "cancelled");
    talk.heard()
}

/// The Thread that hears the same call as history: no Stop of this window is in it, only what the agent said of the call.
fn told_loaded(vendor: VendorId, how: &str) -> Vec<chat::Event> {
    let mut talk = command_at_work(vendor);
    talk.update(failed_telling(how));
    ends_turn(&mut talk, "end_turn");
    talk.heard()
}

fn words(details: &[chat::Detail]) -> Vec<String> {
    details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect()
}

#[test]
fn the_words_that_mean_the_command_was_interrupted_are_read_as_a_stop_and_no_other_exit_is() {
    assert!(crate::acp::dialect::is_aborted_text("- **output:** [Command interrupted]"));
    assert!(crate::acp::dialect::is_aborted_text("a line it printed\n[Command interrupted]"));
    assert!(!crate::acp::dialect::is_aborted_text("[Command interrupted] is what Hermes prints"));
    for code in [130, 143] {
        assert!(crate::acp::dialect::is_aborted_details(&[chat::Detail::Exit(code)]), "exit {code} is the code of a signal that ended the command");
    }
    for code in [1, 2, 126, 127, 137, 255] {
        assert!(!crate::acp::dialect::is_aborted_details(&[chat::Detail::Exit(code)]), "exit {code} is a failure of the command and the row stays failed");
    }
}

#[test]
fn hermes_stopped_command_keeps_the_words_of_its_end_and_reads_the_same_when_the_session_is_loaded() {
    let live = told_live(VendorId::Hermes, HERMES);
    let ended = ended_of(&live);
    assert!(ended.iter().all(|(ok, stopped, _)| !ok && *stopped), "every telling of the end says stopped: {ended:?}");
    let live_row = row_of(live);
    assert_eq!(live_row.state, chat::ToolState::Stopped);
    assert!(words(&live_row.details).iter().any(|line| line.contains("[Command interrupted]")), "the row has what the agent said of the end: {:?}", live_row.details);

    let loaded = told_loaded(VendorId::Hermes, HERMES);
    assert_eq!(ended_of(&loaded).len(), 1, "the history tells the end once");
    let loaded_row = row_of(loaded);
    assert_eq!(loaded_row.state, chat::ToolState::Stopped, "the same row, stopped, where no Stop was pressed in this Thread");
    assert_eq!(loaded_row.details, live_row.details, "with the same words");
}

#[test]
fn codex_stopped_command_has_its_exit_in_the_row_and_reads_the_same_when_the_session_is_loaded() {
    let live_row = row_of(told_live(VendorId::Codex, "143"));
    assert_eq!(live_row.state, chat::ToolState::Stopped);
    assert_eq!(live_row.details, [chat::Detail::Exit(143)], "the row has how the command ended");

    let loaded_row = row_of(told_loaded(VendorId::Codex, "143"));
    assert_eq!(loaded_row.state, chat::ToolState::Stopped, "the agent's record says failed with the code of a signal, and that is a stopped command");
    assert_eq!(loaded_row.details, live_row.details);
}

#[test]
fn a_command_that_failed_for_its_own_reason_is_failed_with_or_without_a_stop_in_the_turn() {
    let ended = ended_of(&told_loaded(VendorId::Codex, "2"));
    assert_eq!(ended.len(), 1);
    assert_eq!((ended[0].0, ended[0].1), (false, false), "exit 2 is a failure: {ended:?}");
    let row = row_of(told_loaded(VendorId::Codex, "2"));
    assert_eq!((row.state, row.details), (chat::ToolState::Failed, vec![chat::Detail::Exit(2)]));
}

#[test]
fn what_the_agent_says_of_a_stopped_command_is_told_once() {
    let mut talk = command_at_work(VendorId::Hermes);
    talk.says(chat::Input::Cancel);
    talk.update(failed_telling(HERMES));
    talk.update(failed_telling(HERMES));
    ends_turn(&mut talk, "cancelled");
    let ended = ended_of(&talk.heard());
    assert_eq!(ended.len(), 2, "the Stop ends the row, and the agent's words are told once: {ended:?}");
    assert!(ended[0].2.is_empty() && !ended[1].2.is_empty(), "the first is bare and the second has the words: {ended:?}");
}
