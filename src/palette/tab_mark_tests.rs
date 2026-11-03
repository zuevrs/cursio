//! The picture of a row of the list (fix182 t4, b720): the row of a tab wears the Terminal's glyph, except that of a Thread, which wears the mark
//! of its agent as the row of a session of that agent does. A Thread was told apart from a terminal by nothing in the Go-to list.

use super::*;

#[test]
fn a_row_wears_its_kinds_picture_unless_it_was_given_one() {
    assert_eq!(icon_of(&Entry::tab(0, "shell", None)), assets::PROMPT, "a tab is a terminal until it says it is not");
    assert_eq!(icon_of(&Entry::command(Command::NewTab)), icon_for(&Choice::Command(Command::NewTab)));
    let mark = crate::mark::auto_logo("Codex").unwrap_or(assets::BOT);
    assert_eq!(icon_of(&Entry::tab(1, "fix the cache", None).marked(mark)), mark);
    assert_ne!(icon_of(&Entry::tab(1, "fix the cache", None).marked(mark)), assets::PROMPT, "a Thread is not a terminal");
}

#[test]
fn the_marks_of_the_agents_that_are_known_are_their_own_and_the_rest_wear_the_bot() {
    let claude = crate::mark::auto_logo("Claude Code").unwrap_or(assets::BOT);
    let codex = crate::mark::auto_logo("Codex").unwrap_or(assets::BOT);
    assert_ne!(claude, codex, "two agents, two marks");
    assert_eq!(crate::mark::auto_logo("No Such Agent").unwrap_or(assets::BOT), assets::BOT);
}
