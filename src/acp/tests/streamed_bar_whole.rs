//! A bar that a command draws as it streams (b1811, `printed_returns`): its pieces join to one line, and that line is read by its last state BEFORE it is cut to what a row keeps of
//! a line (`MOST_LINE`, 160 letters), as the whole result of a command is. A bar of a hundred states is 2,800 letters; cut first, the row of a download that is done said the
//! sixth state of it, cut short, and the row of one that goes on stood still at it.

use super::*;
use crate::acp::Detail;

/// A Thread begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// An update of a call that says, as it goes, a piece of what it prints (`_meta.terminal_output`).
fn streamed(id: &str, piece: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "_meta": {"terminal_output": {"terminal_id": "t1", "data": piece}}})
}

/// What the Thread was told that a call printed, line by line.
fn printed_by(told: &[chat::Event], id: &str) -> Vec<String> {
    let Some(chat::Event::ToolEnded { details, .. }) = told.iter().find(|event| matches!(event, chat::Event::ToolEnded { id: ended, .. } if ended == id)) else {
        panic!("the call {id} ended: {told:?}")
    };
    details.iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect()
}

#[test]
fn the_pieces_of_a_bar_of_a_hundred_states_are_read_by_the_state_that_stands_before_the_line_is_cut() {
    let mut talk = thread();
    talk.update(call("k1", "curl -#", "execute", "in_progress"));
    let mut sent = 0;
    for n in 1..=100 {
        let piece = format!("downloading {n:>3}% of 4.2 MiB\r");
        sent += piece.len();
        talk.update(streamed("k1", &piece));
    }
    talk.update(streamed("k1", "\nsaved\n"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k1", "status": "completed"}));
    assert!(sent > 2_000, "the states of the bar are far more than a row keeps of a line: {sent}");
    assert_eq!(printed_by(&talk.heard(), "k1"), ["downloading 100% of 4.2 MiB", "saved"]);
}
