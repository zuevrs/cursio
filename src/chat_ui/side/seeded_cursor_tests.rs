//! The side of a Thread of Cursor Agent that was started above reading. A Thread of the unified program may have been started with the words that make it ask for nothing, or for less; its side begins
//! a session of its own from the same line, and the line keeps none of the words that its card says raise it (`vendors::power`), while a word that only limits it stays. Pure: no pane, no program.

use super::line::{fresh_line, tokens};
use crate::vendors::VendorId;
use crate::vendors::power::{Level, asked_by};

#[test]
fn the_side_of_a_thread_of_cursor_agent_that_was_started_above_reading_is_not_started_so() {
    let card = VendorId::Cursor.spec();
    let way = card.side.expect("its card has a side");
    // The words of the unified program that its card holds above reading, and those of the older program it can also be: a Thread started with one of them is a Thread, and its side keeps nothing of it.
    let raised = [
        "--always-approve",
        "--permission-mode bypassPermissions",
        "--permission-mode acceptEdits",
        "--permission-mode auto",
        "--permission-mode dontAsk",
        "--no-plan",
        "--force",
        "--yolo",
        "--approve-mcps",
        "--auto-review",
    ];
    for word in raised {
        let thread = format!("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent {word} --sandbox enabled acp");
        let line = fresh_line(&thread, &way, card).unwrap_or_else(|| panic!("{word}: no line"));
        let flag = word.split(' ').next().expect("a flag");
        assert!(!tokens(&line).iter().any(|kept| kept == flag), "{word}: the side keeps nothing of it: {line}");
        assert!(line.contains(" --sandbox enabled"), "{word}: what only limits it stays: {line}");
        assert!(line.contains(" --approve ask --tools none --side mode=ask -- cursor-agent "), "{word}: held to reading: {line}");
        assert!(!line.contains(" --fork"), "{word}: a side of its own forks nothing: {line}");
        assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown), "{word}: {line}");
    }
}
