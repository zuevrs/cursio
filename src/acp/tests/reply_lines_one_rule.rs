//! The lines of what a call printed are held by one rule, whichever of the two paths that omp has into the window told them: the ACP bridge (`translate_event_to_acp`, and the
//! engine that makes the lines of it) and the terminal session path (`translate_event_to_chat`). A line is held to what a line of a card shows (`MOST_LINE`, cut with a mark) on
//! one path, and it was held whole on the other, so the same reply was two different cards, and `binary output, N bytes`, which says the bytes that are held, said a
//! different number for the same bytes.

use super::*;
use crate::acp::Detail;
use crate::acp::omp_rpc::{RpcEvent, translate_event_to_acp, translate_event_to_chat};
use crate::acp::transcript::MOST_LINE;

/// A line that is longer than a card shows: its first letters are of one kind and the rest of another, so that the place where it was cut can be read.
fn long_line() -> String {
    format!("{}{}", "a".repeat(100), "b".repeat(300))
}

/// A Thread begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The lines that the call which ended was held with.
fn held(told: &[chat::Event]) -> Vec<Detail> {
    told.iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { details, .. } => Some(details.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a call ended: {told:?}"))
}

/// What omp said, as the ACP bridge makes it, taken in by the engine.
fn on_the_acp_path(said: &[RpcEvent]) -> Vec<Detail> {
    let mut talk = thread();
    for event in said {
        for message in translate_event_to_acp("s1", event, 0) {
            if let Message::Notice { params, .. } = message
                && let Some(update) = params.get("update")
            {
                talk.update(update.clone());
            }
        }
    }
    held(&talk.heard())
}

/// What omp said, as the terminal session path makes it.
fn on_the_terminal_path(said: &[RpcEvent]) -> Vec<Detail> {
    let told: Vec<chat::Event> = said.iter().flat_map(|event| translate_event_to_chat(event, 0)).collect();
    held(&told)
}

/// The most letters of one held line.
fn widest(lines: &[Detail]) -> usize {
    lines.iter().filter_map(|line| if let Detail::Output(text) = line { Some(text.chars().count()) } else { None }).max().unwrap_or(0)
}

#[test]
fn a_long_line_that_a_call_printed_is_held_the_same_on_both_paths_that_omp_tells_it_by() {
    let text = format!("# Context\n{}\n* tools 11,630", long_line());

    // The reply of a slash command.
    let reply = [RpcEvent::CommandOutput { command: Some("context".into()), text: text.clone() }];
    let (acp, terminal) = (on_the_acp_path(&reply), on_the_terminal_path(&reply));
    assert_eq!(widest(&acp), MOST_LINE, "the bridge holds a line to what a card shows: {acp:?}");
    assert_eq!(terminal, acp, "the reply of a slash command is the same lines on the terminal path as on the bridge");

    // What a tool printed.
    let ran = [
        RpcEvent::ToolExecutionStart { tool_call_id: "c1".into(), tool_name: "bash".into(), args: json!({"command": "cat big.txt"}), intent: None },
        RpcEvent::ToolExecutionEnd { tool_call_id: "c1".into(), tool_name: "bash".into(), result: json!({"content": [{"type": "text", "text": text}]}), is_error: false },
    ];
    let (acp, terminal) = (on_the_acp_path(&ran), on_the_terminal_path(&ran));
    assert_eq!(widest(&acp), MOST_LINE, "the bridge holds a line to what a card shows: {acp:?}");
    assert_eq!(terminal, acp, "what a tool printed is the same lines on the terminal path as on the bridge");
}
