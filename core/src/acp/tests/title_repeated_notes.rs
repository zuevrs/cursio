//! A session whose first message has the note of Cursio's briefing and of the person's instructions many times over (an agent that tells the note again each time that a session is taken up does) is titled by the
//! first words after the last note. The notes are taken off one after the other, and the title costs no more of the stack for a text of ten thousand notes than for a text of one: it used to take off one note and
//! call itself on what was left, so each note held a frame of the stack, and a thread with a small stack was ended by a session that was only long.

use crate::acp::system_paragraph::{first_turn_note, first_turn_note_with};

/// The title of `text`, worked out on a thread whose stack is 256 KiB, which a frame for each of twenty thousand notes is more than.
fn title_on_a_small_stack(text: String) -> Option<String> {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || crate::sessions::title_of(&text))
        .expect("a thread")
        .join()
        .expect("the title is worked out")
}

#[test]
fn a_session_with_the_note_many_times_over_is_titled_by_the_words_after_the_last_one() {
    let text = format!("{}\n\n", first_turn_note("Answer in French.")).repeat(20_000) + "fix the parser\nand its tests";
    assert_eq!(title_on_a_small_stack(text).as_deref(), Some("fix the parser"));
}

#[test]
fn a_session_that_is_the_note_many_times_over_and_nothing_else_has_no_title() {
    let text = format!("{}\n\n", first_turn_note("Answer in French.")).repeat(20_000);
    assert_eq!(title_on_a_small_stack(text), None);
}

#[test]
fn notes_one_after_the_other_are_taken_off_whether_they_are_glued_or_parted_and_whichever_they_are() {
    let both = first_turn_note_with(Some("You run in Cursio."), "Answer in French.");
    let instructions = first_turn_note("Be brief.");
    for joiner in ["", "\n\n", "\n"] {
        let text = [both.as_str(), instructions.as_str(), both.as_str(), "fix the parser\nand its tests"].join(joiner);
        assert_eq!(crate::sessions::title_of(&text).as_deref(), Some("fix the parser"), "joined by {joiner:?}");
        let only_notes = [both.as_str(), instructions.as_str()].join(joiner);
        assert_eq!(crate::sessions::title_of(&only_notes), None, "joined by {joiner:?}");
    }
}

#[test]
fn a_line_of_a_message_that_only_mentions_the_note_after_a_note_is_the_title() {
    let note = first_turn_note("Answer in French.");
    let text = format!("{note}\n\n{note}\n\nStanding instructions are in Settings, are they not?\nand more");
    assert_eq!(crate::sessions::title_of(&text).as_deref(), Some("Standing instructions are in Settings, are they not?"));
}
