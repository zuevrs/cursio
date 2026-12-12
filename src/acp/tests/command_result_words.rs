//! The two helpers of the tests that tell a session's calls again as a window does when it loads the session: the row a window makes of one call after the frames of a turn, and the lines
//! that a row says the call printed (`droid_loaded_read`, `capture_rows::loaded_commands`).

use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// What the window shows of the call `id` after the frames of a turn were told and the turn ended well: the row, as a window folds what it was told.
pub(crate) fn row_after(vendor: VendorId, frames: &[Value], id: &str) -> chat::Tool {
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
pub(crate) fn printed(row: &chat::Tool) -> Vec<&str> {
    row.details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect()
}
