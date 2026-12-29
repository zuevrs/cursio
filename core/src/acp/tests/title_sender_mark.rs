//! The first prompt of a helper's session, as an agent that tells the note and the prompt as ONE text gives it: the note of the briefing, then the mark of the agent that sent the prompt
//! (`control::tagged`), then its words. The title is the words, and not the mark that comes after the note.

use crate::acp::system_paragraph::{first_turn_note, first_turn_note_with};

#[test]
fn a_helper_whose_prompt_has_the_note_before_the_mark_is_titled_by_the_words_after_the_mark() {
    let mark = "[cursio: from pane 2 (Manager)] ";
    let note = first_turn_note("Answer in French.");
    for joiner in ["", "\n\n", "\n"] {
        let text = [note.as_str(), &format!("{mark}Fix the parser\nand its tests")].join(joiner);
        assert_eq!(crate::sessions::title_of(&text).as_deref(), Some("Fix the parser"), "joined by {joiner:?}");
    }
    let both = first_turn_note_with(Some("You run in Cursio."), "Answer in French.");
    assert_eq!(crate::sessions::title_of(&format!("{both}\n\n{mark}Write the tests")).as_deref(), Some("Write the tests"));
}
