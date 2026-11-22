//! The palette's `Change cursor style`: the door to the row of the cursor's shape, beside `Change cursor blink interval`, which is the door to the row of the time between the blinks.
//! Each is found by the words a person would say for it and first for its own, has no key of its own and opens no list.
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

#[test]
fn change_cursor_style_is_a_command_with_no_key_and_no_list() {
    assert!(Command::ALL.contains(&Command::ChangeCursorStyle));
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ChangeCursorStyle).count(), 1);
    assert_eq!(Command::ChangeCursorStyle.title(), "Change cursor style");
    assert_eq!(Command::ChangeCursorStyle.shortcut(), None);
    assert_eq!(Command::ChangeCursorStyle.key_id(), None);
    assert!(!Command::ChangeCursorStyle.opens_a_list());
    assert_eq!(Choice::Command(Command::ChangeCursorStyle).key(), Some("cmd:Change cursor style".to_string()));
}
