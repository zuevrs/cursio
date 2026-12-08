//! The palette's `Change cursor style`: the list of the cursor's five shapes (b5133), beside `Change cursor blink interval`, which asks for the time between the blinks in milliseconds (b5126).
//! Each is found by the words a person would say for it and first for its own and has no key of its own; the style opens a list of values and the blink asks for a number and opens none.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn change_cursor_style_is_found_by_the_words_for_it_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for it by what it does types ONE of them; a phrase is found through the title.
    for query in ["change cursor style", "cursor style", "shape", "block", "underline", "beam", "caret"] {
        assert!(place(Command::ChangeCursorStyle, query).is_some(), "found by {query:?}");
    }
    for query in ["change cursor style", "cursor style"] {
        assert_eq!(place(Command::ChangeCursorStyle, query), Some(0), "first for its own words: {query:?}");
    }
}

#[test]
fn the_two_cursor_commands_do_not_take_each_others_words() {
    assert_eq!(place(Command::ChangeCursorBlinkInterval, "change cursor blink interval"), Some(0));
    assert_eq!(place(Command::ChangeCursorBlinkInterval, "blink"), Some(0), "the blink is the blink command's own word");
    assert_ne!(place(Command::ChangeCursorBlinkInterval, "cursor style"), Some(0), "the style is not the blink command's");
    assert_ne!(place(Command::ChangeCursorStyle, "change cursor blink interval"), Some(0), "the blink is not the style command's");
}

// MENDED to the new fact (b5133): `Change cursor style` opens a list of the five shapes now, as the commands for the weight and the volume do, and no longer takes Settings to the row.
#[test]
fn change_cursor_style_is_a_command_with_no_key_and_a_list_of_shapes() {
    assert!(Command::ALL.contains(&Command::ChangeCursorStyle));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ChangeCursorStyle).count(), 1);
    assert_eq!(Command::ChangeCursorStyle.title(), "Change cursor style");
    assert_eq!(Command::ChangeCursorStyle.shortcut(), None);
    assert_eq!(Command::ChangeCursorStyle.key_id(), None);
    assert!(Command::ChangeCursorStyle.opens_a_list());
    assert!(Command::ChangeCursorStyle.values_page().is_some());
    // MENDED to the new fact (b5126): the blink is no door to its row of Settings any more, it asks for the time in milliseconds, so no list comes after it and it has no page of values either.
    assert!(!Command::ChangeCursorBlinkInterval.opens_a_list(), "the blink asks for a number: no list comes next");
    assert!(Command::ChangeCursorBlinkInterval.values_page().is_none());
    assert_eq!(Choice::Command(Command::ChangeCursorStyle).key(), Some("cmd:Change cursor style".to_string()));
}
