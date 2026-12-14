//! What the pill of a revert says of something that could not be put back: the reason as it was told, then what going on does about it, as one line (the pill counts the dirty files by their names
//! and does not count the words about the others as one more).

use super::*;

#[test]
fn the_note_is_one_line_that_says_the_reason_once_and_then_what_going_on_does() {
    let turns = left_words(2);
    // The reason as putting back says it: with a full stop, without one, and the words about turns whose checkpoints cannot be read.
    for why in ["a.rs was left as it is: a line of this change is too long to be kept whole.", "Reading a.rs failed: no such file", turns.as_str()] {
        let note = thread_back_note(why);
        assert!(note.starts_with(why.trim_end_matches('.')), "the reason comes first: {note}");
        assert!(note.ends_with(going_on_words()), "and what going on does comes last: {note}");
        assert_eq!(note.matches(going_on_words()).count(), 1, "once: {note}");
        assert!(!note.contains(".;") && !note.contains('\n'), "one line, with no full stop before the semicolon: {note}");
    }
}
