//! A message goes to the agent as it was written, less the blank lines and the spaces round it, with the spaces that begin its first line of words kept (`view_draft::with_indent`; the table of
//! the rule is `tests/sent_indent.rs`). A block that is pasted in from the middle of a file (a function, a block of YAML, a diff) begins with the indent that it had there, and the agent is to get it with
//! the rest of its lines in line. This holds for the plain way a message goes, which is here, and for the two ways that read the words alone first and send them on after: the first message of a Thread
//! that goes to a worktree (`isolation_first.rs`) and a message typed in a Thread whose program ended (`resume_by_message.rs`) have a test of their own beside the rest of their rows.

use super::send_flip::{pressed, say};
use super::*;

#[gpui_kit::test]
fn a_block_that_begins_with_an_indent_is_told_to_the_agent_with_it_and_without_the_blank_lines_round_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let told = pressed(cx, handle, &view, "\n    def total(items):\n        return sum(items)\n\n", &[], "enter");
    assert_eq!(told, vec![say("    def total(items):\n        return sum(items)")], "the first line keeps its four spaces, and the blank lines round the block are gone");
}
