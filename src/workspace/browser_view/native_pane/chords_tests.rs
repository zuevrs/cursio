//! The press that the window is given for a chord that the web view of Windows showed to it before the page (row 22 of the plan for the Windows page): the window's side of what `native::windows::chords` decides.

use super::*;
use crate::browser::native::model::Stroke;

/// The press for a chord, as its key and the modifiers that are held: control, alt, shift, the Windows key and the function key.
fn given(key: &str, ctrl: bool, alt: bool, shift: bool) -> (String, Option<String>, (bool, bool, bool, bool, bool)) {
    let press = Workspace::keystroke_of(&Stroke { key: key.to_string(), ctrl, alt, shift });
    let held = press.modifiers;
    (press.key, press.key_char, (held.control, held.alt, held.shift, held.platform, held.function))
}

#[test]
fn a_chord_that_the_web_view_kept_from_the_page_is_given_to_the_window_as_a_press_with_no_text() {
    // No text: a chord is no typing, so a field that the press reaches is given nothing by it. And no Windows key: that one is the system's.
    assert_eq!(given("t", true, false, true), ("t".to_string(), None, (true, false, true, false, false)));
    assert_eq!(given("left", false, true, false), ("left".to_string(), None, (false, true, false, false, false)));
}

#[test]
fn a_named_key_and_a_sign_that_arrives_with_its_shift_spent_are_given_as_they_are() {
    assert_eq!(given("f6", false, false, false), ("f6".to_string(), None, (false, false, false, false, false)));
    assert_eq!(given("}", true, false, false), ("}".to_string(), None, (true, false, false, false, false)));
    assert_eq!(given("Ъ", true, false, false), ("Ъ".to_string(), None, (true, false, false, false, false)));
}
