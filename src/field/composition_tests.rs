//! A line of text (`Field`: the palette's query, the search boxes, the rename lines) with an input method and with the keys that go by one letter. A composition is the library's: the letters that
//! are marked are in the line as they are made and are shown at once, what the line tells to whoever listens (the palette filters by it) is told when the word is picked, and a word that is
//! picked takes the place of the letters. The keys that go by one letter take a whole letter where it is made of several chars (a family of emoji, a flag, an accent of its own:
//! `whole_letters`), and the Russian letters, each one char, keep their own keys.

use super::*;
use crate::probe::WindowGuard;
use crate::testkit::steps::press_keys;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AnyWindowHandle, Entity, EntityInputHandler as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::rc::Rc;

/// A window whose one view is a line of text with the keyboard in it, and the texts that the line told were its own, in the order it told them.
fn line_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Field>, Rc<RefCell<Vec<String>>>) {
    let guard = crate::probe::lock_window();
    let told = Rc::new(RefCell::new(Vec::new()));
    let (handle, line) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        let (handle, line) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Field::new("Find", Theme::new(Appearance::Dark), 13.0, window, cx))
        })
        .expect("a window");
        let sink = told.clone();
        cx.subscribe(&line, move |line, _: &FieldEvent, cx| sink.borrow_mut().push(line.read(cx).text().to_string())).detach();
        (handle, line)
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = line.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    (guard, handle, line, told)
}

/// The input method marks `text` where the caret is, or over what it marked before.
fn mark(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        let caret = text.encode_utf16().count();
        input.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(caret..caret), window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The word that was picked takes the place of what was marked, and is marked no more.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |input, cx| input.replace_text_in_range(None, text, window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the line shows (the letters that are marked among them), and whether the library holds text that is marked.
fn shown(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>) -> (String, bool) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        let marked = input.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
        (input.read(cx).value().to_string(), marked)
    })
    .expect("the window is open")
}

/// What the line says its text is, to whoever asks (`Field::text`).
fn text_of(cx: &mut TestAppContext, line: &Entity<Field>) -> String {
    cx.update(|cx| line.read(cx).text().to_string())
}

/// Where the caret of the line stands, as a byte of its text.
fn caret(cx: &mut TestAppContext, line: &Entity<Field>) -> usize {
    cx.update(|cx| line.read(cx).input.read(cx).cursor())
}

/// `text` is typed into the line, as a hand does it: the caret goes on behind it.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>, text: &str) {
    cx.update_window(handle, |_, window, cx| line.update(cx, |line, cx| line.type_text(text, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_letters_of_a_composition_are_shown_as_they_are_made_and_the_word_that_is_picked_is_told_and_takes_their_place(cx: &mut TestAppContext) {
    let (_guard, handle, line, told) = line_window(cx);
    for letters in ["n", "ni", "nih", "niha", "nihao"] {
        mark(cx, handle, &line, letters);
        assert_eq!(shown(cx, handle, &line), (letters.to_string(), true), "the letters that are marked are in the line, and are marked");
    }
    assert!(told.borrow().is_empty(), "nothing is told of letters that are not yet a word: {:?}", told.borrow());
    pick(cx, handle, &line, "\u{4f60}\u{597d}");
    assert_eq!(shown(cx, handle, &line), ("\u{4f60}\u{597d}".to_string(), false), "the word that was picked is in the line and is not marked");
    assert_eq!(text_of(cx, &line), "\u{4f60}\u{597d}", "the line's own text is the word");
    assert_eq!(*told.borrow(), ["\u{4f60}\u{597d}"], "the word was told once, as the change that it is");
}

#[gpui_kit::test]
fn a_composition_that_is_given_up_leaves_nothing_and_one_that_is_let_go_keeps_its_letters(cx: &mut TestAppContext) {
    let (_guard, handle, line, _told) = line_window(cx);
    typed(cx, handle, &line, "ab ");
    mark(cx, handle, &line, "ni");
    assert_eq!(shown(cx, handle, &line), ("ab ni".to_string(), true));
    // The system gives a composition up by replacing what is marked with nothing.
    pick(cx, handle, &line, "");
    assert_eq!(shown(cx, handle, &line), ("ab ".to_string(), false), "nothing is left of the composition and the words before it stand");
    assert_eq!(text_of(cx, &line), "ab ");
    // And lets one go, as it does when the keyboard moves on, by marking no more of what was marked.
    mark(cx, handle, &line, "ni");
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .expect("the window is open");
    assert_eq!(shown(cx, handle, &line), ("ab ni".to_string(), false), "the letters stay and are no longer marked");
}

#[gpui_kit::test]
fn a_line_that_loses_the_keyboard_in_the_middle_of_a_composition_tells_the_letters_that_stay_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, line, told) = line_window(cx);
    typed(cx, handle, &line, "ab ");
    mark(cx, handle, &line, "ni");
    assert_eq!(text_of(cx, &line), "ab ", "the letters of a composition are not the line's text before a word is picked");
    // What the library says when the window takes the keyboard from the line (its own `on_blur`): that it was let go, and nothing about the letters that are marked in it.
    cx.update(|cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |_, cx| cx.emit(InputEvent::Blur));
    });
    cx.run_until_parked();
    assert_eq!(shown(cx, handle, &line).0, "ab ni", "the letters stay in the line that lost the keyboard");
    assert_eq!(text_of(cx, &line), "ab ni", "and whoever listens has them as the text that the line shows");
    assert_eq!(told.borrow().last().map(String::as_str), Some("ab ni"), "the change was told: {:?}", told.borrow());
}

/// The system lets go of the composition: what was marked stays in the line as the letters it is, and the library tells nobody.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_composition_the_system_let_go_of_is_told_before_the_key_that_comes_after_is_dealt_with(cx: &mut TestAppContext) {
    let (_guard, handle, line, told) = line_window(cx);
    typed(cx, handle, &line, "ab ");
    mark(cx, handle, &line, "ni");
    let_go(cx, handle, &line);
    assert_eq!(shown(cx, handle, &line), ("ab ni".to_string(), false), "the letters stay in the line and are no longer marked");
    // A key that comes after, one that the line does not write with: whoever holds the line reads the letters when the key asks for them.
    press_keys(cx, handle, "left");
    assert_eq!(text_of(cx, &line), "ab ni", "the line says what is in it");
    assert_eq!(*told.borrow(), ["ab ", "ab ni"], "and told the letters once, as the change they are");
    press_keys(cx, handle, "right");
    assert_eq!(told.borrow().len(), 2, "a line that has been read says nothing more of the next key: {:?}", told.borrow());
}

#[gpui_kit::test]
fn letters_that_are_still_marked_are_not_told_by_a_key_that_comes(cx: &mut TestAppContext) {
    let (_guard, handle, line, told) = line_window(cx);
    typed(cx, handle, &line, "ab ");
    mark(cx, handle, &line, "ni");
    cx.update_window(handle, |_, window, cx| line.update(cx, |line, cx| line.settle(window, cx))).expect("the window is open");
    assert_eq!(text_of(cx, &line), "ab ", "the letters of a composition are not the line's text before a word is picked");
    assert_eq!(*told.borrow(), ["ab "], "and nothing was told of them: {:?}", told.borrow());
}

/// Where the rest of the word that is offered would be drawn now, in the line's own words.
fn ghost_of(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>) -> Option<String> {
    cx.update_window(handle, |_, window, cx| line.update(cx, |line, cx| line.ghost_now(window, cx)))
        .expect("the window is open")
        .map(|tail| tail.to_string())
}

#[gpui_kit::test]
fn the_rest_of_a_word_that_is_offered_is_not_drawn_over_letters_that_are_marked(cx: &mut TestAppContext) {
    let (_guard, handle, line, _told) = line_window(cx);
    typed(cx, handle, &line, "ab");
    cx.update_window(handle, |_, _, cx| line.update(cx, |line, cx| line.set_ghost(Some("cd".to_string()), cx))).expect("the window is open");
    assert_eq!(ghost_of(cx, handle, &line), Some("cd".to_string()), "the rest stands after the caret while nothing is marked");
    mark(cx, handle, &line, "ni");
    assert_eq!(ghost_of(cx, handle, &line), None, "letters are marked: the rest would lie over them");
    let taken = cx.update_window(handle, |_, window, cx| line.update(cx, |line, cx| line.take_ghost(window, cx))).expect("the window is open");
    assert!(!taken, "and Right does not take what is not shown");
    assert_eq!(shown(cx, handle, &line), ("abni".to_string(), true), "the line is as it was");
    pick(cx, handle, &line, "\u{4f60}\u{597d}");
    cx.update_window(handle, |_, _, cx| line.update(cx, |line, cx| line.set_ghost(Some("ef".to_string()), cx))).expect("the window is open");
    assert_eq!(ghost_of(cx, handle, &line), Some("ef".to_string()), "a word that is picked ends the composition, and the rest that is offered next is drawn again");
}

#[gpui_kit::test]
fn a_composition_takes_the_place_of_what_is_selected(cx: &mut TestAppContext) {
    let (_guard, handle, line, _told) = line_window(cx);
    typed(cx, handle, &line, "one two");
    cx.update_window(handle, |_, window, cx| line.update(cx, |line, cx| line.select_all(window, cx))).expect("the window is open");
    mark(cx, handle, &line, "\u{4f60}");
    assert_eq!(shown(cx, handle, &line), ("\u{4f60}".to_string(), true), "the marked word is in the place of the selection");
    pick(cx, handle, &line, "\u{4f60}\u{597d}");
    assert_eq!(shown(cx, handle, &line), ("\u{4f60}\u{597d}".to_string(), false));
    assert_eq!(text_of(cx, &line), "\u{4f60}\u{597d}");
}

#[gpui_kit::test]
fn russian_text_typed_into_a_line_is_the_line_and_each_key_takes_one_letter(cx: &mut TestAppContext) {
    let (_guard, handle, line, told) = line_window(cx);
    typed(cx, handle, &line, "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}");
    assert_eq!(shown(cx, handle, &line).0, "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}");
    press_keys(cx, handle, "backspace");
    assert_eq!(shown(cx, handle, &line).0, "\u{43f}\u{440}\u{438}\u{432}\u{435}", "one Backspace took one letter");
    press_keys(cx, handle, "left");
    assert_eq!(caret(cx, &line), "\u{43f}\u{440}\u{438}\u{432}".len(), "one Left went over one letter (two bytes)");
    assert_eq!(told.borrow().last().map(String::as_str), Some("\u{43f}\u{440}\u{438}\u{432}\u{435}"), "the change was told");
}

#[gpui_kit::test]
fn the_keys_that_go_by_one_letter_take_a_whole_letter_of_a_line_whatever_it_is_made_of(cx: &mut TestAppContext) {
    let letters = [
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
        "\u{1F1F7}\u{1F1FA}",
        "\u{1F44D}\u{1F3FD}",
        "e\u{301}",
    ];
    for letter in letters {
        let (_guard, handle, line, told) = line_window(cx);
        typed(cx, handle, &line, &format!("ab{letter}cd"));
        let (start, end) = (2, 2 + letter.len());
        press_keys(cx, handle, "left left");
        assert_eq!(caret(cx, &line), end, "two Lefts go over `d` and `c`");
        press_keys(cx, handle, "left");
        assert_eq!(caret(cx, &line), start, "one Left went over {letter:?}");
        press_keys(cx, handle, "right");
        assert_eq!(caret(cx, &line), end, "one Right went back over it");
        press_keys(cx, handle, "backspace");
        assert_eq!(shown(cx, handle, &line).0, "abcd", "one Backspace took {letter:?}");
        assert_eq!(caret(cx, &line), start);
        typed(cx, handle, &line, letter);
        press_keys(cx, handle, "left delete");
        assert_eq!(shown(cx, handle, &line).0, "abcd", "one Delete took {letter:?}");
        assert_eq!(told.borrow().last().map(String::as_str), Some("abcd"), "and the change was told");
    }
}
