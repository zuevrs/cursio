//! What the line `Copy output` puts on the clipboard for the shapes of text that a call prints: output that is set in columns, or that begins with a blank that means something. What is copied is what was
//! printed, less the blank lines around it, and no line of it is moved.

use super::*;
use crate::chat::Detail;

fn call(printed: &[&str]) -> Tool {
    Tool {
        id: "c1".into(),
        title: "Tool: docs/search".into(),
        kind: "other".into(),
        state: ToolState::Done,
        details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    }
}

#[test]
fn the_first_line_of_the_output_keeps_the_room_that_it_was_printed_with() {
    // The first column of `git status --short` is the index and the second the worktree: ` M` is a change that is not staged, and `M` alone is one that is.
    assert_eq!(entries(&call(&[" M src/a.rs", "?? notes.txt"]), false), [Entry::CopyOutput(" M src/a.rs\n?? notes.txt".into())]);
    // The numbers of `uniq -c` are set to the right, so the first of them has its room as the others have.
    assert_eq!(entries(&call(&["      3 foo", "     12 bar"]), false), [Entry::CopyOutput("      3 foo\n     12 bar".into())]);
}

#[test]
fn only_the_blank_lines_before_the_first_printed_line_and_the_room_after_the_last_are_left_out() {
    assert_eq!(entries(&call(&["", "   ", "  first", "", "  second", "", "  "]), false), [Entry::CopyOutput("  first\n\n  second".into())]);
}
