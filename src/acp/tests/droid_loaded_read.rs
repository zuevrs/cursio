//! The read of Droid in a session that is loaded again says the lines that were read and never the path of the file. In the recordings of 2026-12-10 (`captures/droid-2026-12-10-history` and `-reopen`: Droid
//! 1.25.0) the call is told, live, as `pending` with the path of the file as its only words and then ended by an update that has the lines; a session that is loaded again tells the call as `completed` in its first
//! frame, with the path as its words still (the agent's own place for the name of the file), and the lines in the update after it. The card cuts the path (`droid_reads`), so that the end the first frame makes is bare
//! and the lines that come after it are told (`ended_then_told`).

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// What the window shows of the call `id` after the frames of a turn were told and the turn ended well: the row, as a window folds what it was told.
fn row_after(vendor: VendorId, frames: &[Value], id: &str) -> chat::Tool {
    let mut talk = Talk::new(thread_of(vendor));
    talk.up();
    talk.heard();
    say(&mut talk, "read it");
    talk.heard();
    for frame in frames {
        talk.update(frame.clone());
    }
    ends_turn(&mut talk, "end_turn");
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { (tool.id == id).then(|| tool.clone()) } else { None }).expect("the call is a row of the Thread")
}

/// The lines that a row says the call printed.
fn printed(row: &chat::Tool) -> Vec<&str> {
    row.details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect()
}

const PATH: &str = "/tmp/work/hello.txt";

fn read_call(status: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "T1", "title": "Read hello.txt", "kind": "read", "locations": [{"path": PATH}], "name": "Read", "status": status,
        "rawInput": {"file_path": PATH}, "content": [{"type": "content", "content": {"type": "text", "text": PATH}}]
    })
}

fn read_end(text: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "T1", "name": "Read", "status": "completed", "rawOutput": {"text": text},
        "content": [{"type": "content", "content": {"type": "text", "text": text}}]
    })
}

#[test]
fn a_read_that_is_loaded_again_says_the_lines_that_were_read_as_the_live_one_does() {
    let lines = "hello from the fixture\nsecond line";
    let live = row_after(VendorId::Droid, &[read_call("pending"), read_end(lines)], "T1");
    assert_eq!(printed(&live), vec!["hello from the fixture", "second line"], "{:?}", live.details);
    let loaded = row_after(VendorId::Droid, &[read_call("completed"), read_end(lines)], "T1");
    assert_eq!(loaded.details, live.details, "the same row, loaded and live");
    assert_eq!(loaded.state, chat::ToolState::Done);
}

#[test]
fn a_read_that_is_loaded_again_without_its_lines_says_nothing_and_never_the_path() {
    let loaded = row_after(VendorId::Droid, &[read_call("completed")], "T1");
    assert!(loaded.details.is_empty(), "the path of the file is not what the call printed: {:?}", loaded.details);
    let failed = row_after(VendorId::Droid, &[read_call("failed")], "T1");
    assert!(printed(&failed).is_empty(), "{:?}", failed.details);
}

#[test]
fn a_file_whose_lines_are_its_own_path_is_still_the_lines_that_were_read() {
    let loaded = row_after(VendorId::Droid, &[read_call("completed"), read_end(PATH)], "T1");
    assert_eq!(printed(&loaded), vec![PATH], "{:?}", loaded.details);
}
