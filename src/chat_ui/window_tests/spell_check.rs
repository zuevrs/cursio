//! The spell check of the field of a Thread (`view_spell`): a line under each word that the dictionary calls wrong and that is worth one, none under the word that is still being typed, and a chosen
//! word of the menu of the right button (`spelling_menu.rs` has the menu) that takes the place of the word as one step of undo. The dictionary is a stand-in with a few words
//! (`spelling::ask_stand_in`), so that none of it depends on the languages of the computer; what the system's own dictionary says is read in `spelling/macos.rs` and `spelling/windows.rs`.

use super::format_keys::{field_with, select, undo, words};
use super::*;
use crate::chat_ui::spelling::Respell;
use crate::spelling;

/// The words that the stand-in calls wrong, each with what it is mended to (`zzz` has nothing to offer).
const WRONG: &str = "teh:the,tea;wnat:want;zzz:";

/// The lines that the window has drawn now under the words, in the order of the words.
fn lines_of(window: &mut Window, cx: &mut App) -> Vec<(f32, f32, f32, f32)> {
    frames_of(window, cx).into_iter().filter(|(name, _)| name.starts_with("chat-spell-")).map(|(_, place)| place).collect()
}

#[gpui_kit::test]
fn a_word_that_the_dictionary_calls_wrong_has_a_line_under_it_and_a_word_that_it_does_not_has_none(cx: &mut TestAppContext) {
    spelling::ask_stand_in(WRONG);
    let (_guard, handle, view) = field_with(cx, "fix teh bug and wnat it", 0..0);
    cx.update_window(handle, |_, window, cx| {
        assert!(lines_of(window, cx).is_empty(), "the switch is off until it is turned on: no line");
        view.update(cx, |view, cx| view.set_spell_check(true, cx));
        let lines = lines_of(window, cx);
        assert_eq!(lines.len(), 2, "one line under each of the two words: {lines:?}");
        for (line, place) in lines.iter().zip([4..7, 16..20]) {
            let word = view.read(cx).composer.read(cx).range_to_bounds(&place).expect("the field has drawn its words");
            let (left, top, width, bottom) = (f32::from(word.origin.x), f32::from(word.origin.y), f32::from(word.size.width), f32::from(word.origin.y + word.size.height));
            assert!((line.0 - left).abs() <= 1.0 && (line.2 - width).abs() <= 1.0, "the line spans the word {place:?}: line {line:?}, word {word:?}");
            assert!(line.1 >= top && line.1 + line.3 <= bottom + 0.5, "and stands inside the line of text of the word {place:?}: line {line:?}, word {word:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_word_that_is_being_typed_has_no_line_until_the_caret_leaves_it_and_a_field_that_lost_the_keyboard_has_it(cx: &mut TestAppContext) {
    spelling::ask_stand_in(WRONG);
    let (_guard, handle, view) = field_with(cx, "fix teh", 7..7);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_spell_check(true, cx));
        assert!(lines_of(window, cx).is_empty(), "the caret is at the end of the word: it is being typed");
        select(&view, 0..0, cx);
        assert_eq!(lines_of(window, cx).len(), 1, "the caret has left it");
        select(&view, 6..6, cx);
        assert_eq!(lines_of(window, cx).len(), 1, "a caret inside the word is not at its end");
        select(&view, 7..7, cx);
        assert!(lines_of(window, cx).is_empty(), "at the end again");
        window.blur(cx);
        assert_eq!(lines_of(window, cx).len(), 1, "the keyboard is elsewhere: nothing is being typed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chosen_word_reaches_the_field_as_the_action_of_the_menu_and_takes_the_place_of_the_word_as_one_step_of_undo(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "fix teh bug", 0..0);
    dispatch_action(cx, handle, Box::new(Respell { from: 4, to: 7, was: "teh".into(), with: "the".into() }));
    assert_eq!(words(&view, cx), "fix the bug");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "fix teh bug", "one undo takes the word back");
}

#[gpui_kit::test]
fn with_the_switch_off_or_no_dictionary_nothing_is_drawn(cx: &mut TestAppContext) {
    spelling::ask_stand_in(WRONG);
    let (_guard, handle, view) = field_with(cx, "fix teh bug", 0..0);
    cx.update_window(handle, |_, window, cx| {
        assert!(lines_of(window, cx).is_empty(), "off: no line");
        view.update(cx, |view, cx| view.set_spell_check(true, cx));
        assert_eq!(lines_of(window, cx).len(), 1);
        view.update(cx, |view, cx| view.set_spell_check(false, cx));
        assert!(lines_of(window, cx).is_empty(), "turned off again: no line, at once");
        view.update(cx, |view, cx| view.set_spell_check(true, cx));
        spelling::ask_instead(None);
        assert!(lines_of(window, cx).is_empty(), "a computer with no dictionary: no line");
    })
    .unwrap();
}
