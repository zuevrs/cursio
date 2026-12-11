//! A double click in the field of a Thread takes the word under the pointer whole, whatever script it is written in (`whole_letters`). The editing library knows the letters of the Latin and the
//! Cyrillic alphabets and took one letter of a Greek, Hebrew, Arabic or Armenian word. The press is made as the window hears it, on the middle of a letter that the field has drawn.

use super::format_keys::{field_with, say, selected_words};
use super::*;

/// The left button goes down and up twice at `position` (the first press puts the caret, the second is the double click), and the frame after it.
fn double_click(window: &mut Window, cx: &mut App, position: gpui_kit::Point<gpui_kit::Pixels>) {
    for count in [1, 2] {
        let (left, none) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
        window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: left, position, modifiers: none, click_count: count, first_mouse: false }), cx);
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: left, position, modifiers: none, click_count: count }), cx);
    }
    window.render_frame(cx);
}

/// With `text` in the field: what a double click on the middle letter of `word`, a part of it, selects.
fn selected_by_a_double_click_on(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, text: &str, word: &str) -> String {
    say(view, text, 0..0, window, cx);
    let _ = frames_of(window, cx);
    let from = text.find(word).expect("the word is in the text");
    let (at, letter) = word.char_indices().nth(word.chars().count() / 2).expect("the word has a letter");
    let place = view.read(cx).composer.read(cx).range_to_bounds(&(from + at..from + at + letter.len_utf8())).expect("the field has drawn its words");
    double_click(window, cx, gpui_kit::point(place.origin.x + place.size.width / 2.0, place.origin.y + place.size.height / 2.0));
    selected_words(view, cx)
}

#[gpui_kit::test]
fn a_double_click_on_a_greek_hebrew_arabic_or_armenian_word_selects_all_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    cx.update_window(handle, |_, window, cx| {
        for (text, word) in [("καλημέρα κόσμε", "κόσμε"), ("שלום עולם", "עולם"), ("مرحبا بالعالم", "بالعالم"), ("բարեւ աշխարհ", "աշխարհ"), ("καλημέρα κόσμε", "καλημέρα")] {
            assert_eq!(selected_by_a_double_click_on(window, cx, &view, text, word), word, "a double click in the middle of {word:?} in {text:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_double_click_on_a_latin_or_cyrillic_word_or_on_a_space_selects_what_it_did_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    cx.update_window(handle, |_, window, cx| {
        for (text, word) in [("hello wörld", "wörld"), ("привет мир", "привет"), ("snake_case x", "snake_case"), ("αβγ δεζ", " ")] {
            assert_eq!(selected_by_a_double_click_on(window, cx, &view, text, word), word, "a double click in the middle of {word:?} in {text:?}");
        }
    })
    .unwrap();
}
