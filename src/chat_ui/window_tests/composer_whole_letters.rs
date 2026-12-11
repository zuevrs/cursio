//! Backspace, Delete, Left and Right in the Thread's field take a whole letter (`whole_letters`). The editing library steps by one `char`: a family of emoji took five presses of Backspace,
//! two of them with nothing to see (the joiner between two members is drawn as nothing), a flag left half of itself drawn as a letter in a box, and a skin tone came off alone. What each test
//! reads is the words of the field and where the caret stands after one press of the key, for each kind of letter that is made of several chars; the letters of a text that are one char each
//! (Russian, a precomposed accent) keep their own keys, a selection is taken as it was selected, and Undo brings a letter back whole. Shift with Left or Right moves the end of a selection by
//! a whole letter too.

use super::format_keys::{field_with, press, undo, words};
use super::*;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const FLAG: &str = "\u{1F1F7}\u{1F1FA}";
const THUMB: &str = "\u{1F44D}\u{1F3FD}";
const ACCENTED: &str = "e\u{301}";
const HANGUL: &str = "\u{1112}\u{1161}\u{11AB}";
const LETTERS: [&str; 5] = [FAMILY, FLAG, THUMB, ACCENTED, HANGUL];

/// Where the caret of the field stands, as a byte of its words.
fn caret(view: &Entity<ChatView>, cx: &TestAppContext) -> usize {
    view.read_with(cx, |view, cx| view.composer.read(cx).cursor())
}

#[gpui_kit::test]
fn backspace_takes_the_whole_letter_behind_the_caret_whatever_it_is_made_of(cx: &mut TestAppContext) {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let after = 2 + letter.len();
        let (_guard, handle, view) = field_with(cx, &text, after..after);
        press(cx, handle, "backspace");
        assert_eq!(words(&view, cx), "abcd", "one Backspace took {letter:?}");
        assert_eq!(caret(&view, cx), 2, "the caret stands where {letter:?} was");
    }
}

#[gpui_kit::test]
fn delete_takes_the_whole_letter_in_front_of_the_caret_whatever_it_is_made_of(cx: &mut TestAppContext) {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let (_guard, handle, view) = field_with(cx, &text, 2..2);
        press(cx, handle, "delete");
        assert_eq!(words(&view, cx), "abcd", "one Delete took {letter:?}");
        assert_eq!(caret(&view, cx), 2, "the caret stays where it was");
    }
}

#[gpui_kit::test]
fn left_and_right_go_over_a_whole_letter_and_over_a_plain_one_as_they_did(cx: &mut TestAppContext) {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let (start, end) = (2, 2 + letter.len());
        let (_guard, handle, view) = field_with(cx, &text, end..end);
        press(cx, handle, "left");
        assert_eq!(caret(&view, cx), start, "one Left went over {letter:?}");
        press(cx, handle, "left");
        assert_eq!(caret(&view, cx), 1, "the next Left goes over `b`, one char");
        press(cx, handle, "right");
        press(cx, handle, "right");
        assert_eq!(caret(&view, cx), end, "two Rights go over `b` and over {letter:?}");
        press(cx, handle, "right");
        assert_eq!(caret(&view, cx), end + 1, "and the next over `c`");
        assert_eq!(words(&view, cx), text, "no key changed the words");
    }
}

/// What is selected in the field, as bytes of its words.
fn selection(view: &Entity<ChatView>, cx: &TestAppContext) -> std::ops::Range<usize> {
    view.read_with(cx, |view, cx| view.composer.read(cx).selected_range())
}

#[gpui_kit::test]
fn shift_left_and_shift_right_move_the_end_of_a_selection_by_a_whole_letter(cx: &mut TestAppContext) {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let (start, end) = (2, 2 + letter.len());
        // Backwards from behind the letter: the letter, then `b` with it, then `b` is let go and the letter, then nothing.
        let (_guard, handle, view) = field_with(cx, &text, end..end);
        press(cx, handle, "shift-left");
        assert_eq!(selection(&view, cx), start..end, "one Shift-Left selected {letter:?}");
        press(cx, handle, "shift-left");
        assert_eq!(selection(&view, cx), 1..end, "the next adds `b`, one char");
        press(cx, handle, "shift-right");
        assert_eq!(selection(&view, cx), start..end, "Shift-Right takes `b` off again");
        press(cx, handle, "shift-right");
        assert_eq!(selection(&view, cx), end..end, "and the next takes {letter:?} off in one press");
        assert_eq!(words(&view, cx), text, "no key changed the words");
        drop(_guard);
        // Forwards from in front of it.
        let (_guard, handle, view) = field_with(cx, &text, start..start);
        press(cx, handle, "shift-right");
        assert_eq!(selection(&view, cx), start..end, "one Shift-Right selected {letter:?}");
        press(cx, handle, "shift-right");
        assert_eq!(selection(&view, cx), start..end + 1, "the next adds `c`");
        press(cx, handle, "shift-left");
        press(cx, handle, "shift-left");
        assert_eq!(selection(&view, cx), start..start, "and two Shift-Lefts take `c` and {letter:?} off");
    }
}

#[gpui_kit::test]
fn shift_with_an_arrow_goes_over_a_run_of_letters_one_at_a_time_and_a_plain_letter_by_one_char(cx: &mut TestAppContext) {
    let text = format!("{FAMILY}{FLAG}{THUMB}\u{43f}");
    let (_guard, handle, view) = field_with(cx, &text, text.len()..text.len());
    press(cx, handle, "shift-left");
    assert_eq!(selection(&view, cx), text.len() - 2..text.len(), "the Russian letter is two bytes and one char");
    for (n, edge) in [FAMILY.len() + FLAG.len(), FAMILY.len(), 0].into_iter().enumerate() {
        press(cx, handle, "shift-left");
        assert_eq!(selection(&view, cx), edge..text.len(), "the letter {n} from the end was selected whole");
    }
    press(cx, handle, "shift-left");
    assert_eq!(selection(&view, cx), 0..text.len(), "at the start of the words the key does nothing more, and does not ask for itself for ever");
}

#[gpui_kit::test]
fn the_keys_of_the_emacs_alphabet_that_are_the_same_keys_take_a_whole_letter_too(cx: &mut TestAppContext) {
    let text = format!("a{FAMILY}b{FLAG}");
    let (_guard, handle, view) = field_with(cx, &text, text.len()..text.len());
    press(cx, handle, "ctrl-h");
    assert_eq!(words(&view, cx), format!("a{FAMILY}b"), "Control-H is Backspace");
    press(cx, handle, "ctrl-b");
    assert_eq!(caret(&view, cx), 1 + FAMILY.len(), "Control-B is Left: over `b`");
    press(cx, handle, "ctrl-b");
    assert_eq!(caret(&view, cx), 1, "and over the family in one press");
    press(cx, handle, "ctrl-d");
    assert_eq!(words(&view, cx), "ab", "Control-D is Delete");
}

#[gpui_kit::test]
fn the_letters_of_one_char_keep_their_own_keys(cx: &mut TestAppContext) {
    // Russian, a letter with its accent in one char, and a letter outside the first plane: each is one char and each key takes one.
    let text = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} caf\u{e9} \u{1F600}";
    let (_guard, handle, view) = field_with(cx, text, text.len()..text.len());
    press(cx, handle, "backspace");
    assert_eq!(words(&view, cx), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} caf\u{e9} ", "the emoji of one char");
    press(cx, handle, "backspace");
    press(cx, handle, "backspace");
    assert_eq!(words(&view, cx), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} caf", "the accented letter of one char, and the blank");
    press(cx, handle, "left");
    assert_eq!(caret(&view, cx), text.len() - "\u{e9} \u{1F600}".len() - 1, "Left over `f`: one byte");
}

#[gpui_kit::test]
fn a_selection_is_what_backspace_takes_and_no_more(cx: &mut TestAppContext) {
    let text = format!("a{FAMILY}b");
    {
        let (_guard, handle, view) = field_with(cx, &text, 0..1);
        press(cx, handle, "backspace");
        assert_eq!(words(&view, cx), format!("{FAMILY}b"), "the selected `a` went and the family beside it stayed");
    }
    // With the family selected Left puts the caret at the start of what was selected, as it does for any text.
    let (_guard, handle, view) = field_with(cx, &text, 1..1 + FAMILY.len());
    press(cx, handle, "left");
    assert_eq!(caret(&view, cx), 1, "Left with the family selected puts the caret before it");
}

#[gpui_kit::test]
fn undo_brings_a_letter_that_was_taken_back_whole_in_one_step(cx: &mut TestAppContext) {
    for letter in LETTERS {
        let text = format!("ab{letter}cd");
        let after = 2 + letter.len();
        let (_guard, handle, view) = field_with(cx, &text, after..after);
        press(cx, handle, "backspace");
        assert_eq!(words(&view, cx), "abcd");
        undo(cx, handle);
        assert_eq!(words(&view, cx), text, "one Undo gave {letter:?} back whole");
    }
}
