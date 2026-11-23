//! The box of a link (b3279): the Link button of the bar over words with no address copied opens a box for one over the words, in the bar's place, with the keyboard in its line;
//! Enter or its button puts the typed address behind the words as ONE step of undo, Escape puts the box away and writes nothing, and an address pasted over selected words makes them
//! a link at once. The read of the address is `prompt_marks::typed_address` (`tests/prompt_link_address.rs`).

use super::edit_and_revert::click_named;
use super::effort_card_frames::bring_to_front;
use super::format_keys::{field_with, press, say, selected_words, undo, words};
use super::*;
use crate::testkit::chords;

/// The names of the boxes that the window has drawn now.
fn boxes(window: &mut Window, cx: &mut App) -> Vec<String> {
    frames_of(window, cx).keys().cloned().collect()
}

/// Whether the box of a link is drawn now.
fn box_is_up(window: &mut Window, cx: &mut App) -> bool {
    boxes(window, cx).iter().any(|name| name == "chat-link-editor")
}

/// The paste key of this system as the window hears it, and the paste that it asks for is read after the update that heard it.
fn paste_key(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.press(&chords::secondary("v"), cx)).unwrap();
    cx.run_until_parked();
}

/// A window with `see docs now` in the field, `docs` selected, and no address on the clipboard: the Link button is pressed, and the box is open.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("just some words".to_string()));
        click_named(window, cx, "chat-format-link");
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_link_button_with_no_address_copied_opens_a_box_in_the_bars_place_with_the_keyboard_in_its_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update_window(handle, |_, window, cx| {
        let drawn = boxes(window, cx);
        assert!(drawn.iter().any(|name| name == "chat-link-editor"), "the box is drawn: {drawn:?}");
        assert!(drawn.iter().any(|name| name == "chat-link-input") && drawn.iter().any(|name| name == "chat-link-apply"), "with its line and its button: {drawn:?}");
        assert!(!drawn.iter().any(|name| name.starts_with("chat-format-")), "the bar is not drawn beside it: {drawn:?}");
        assert_eq!(view.read(cx).draft(cx), "see docs now", "nothing is written before an address is");
        assert!(!view.read(cx).focus.is_focused(window), "the keyboard is in the line of the box");
        assert_eq!(view.read(cx).link_box(cx).as_deref(), Some(""), "and the line is empty");
    })
    .unwrap();
}

#[gpui_kit::test]
fn enter_puts_the_typed_address_behind_the_words_and_one_undo_takes_the_link_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.simulate_input(handle, "example.com");
    assert_eq!(cx.update(|cx| view.read(cx).link_box(cx)).as_deref(), Some("example.com"));
    press(cx, handle, "enter");
    assert_eq!(words(&view, cx), "see [docs](https://example.com) now", "a bare address gets its scheme");
    cx.update_window(handle, |_, window, cx| {
        assert!(!box_is_up(window, cx), "the box is put away");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is the field's again");
        assert_eq!(selected_words(&view, cx), "docs", "the words of the link stay selected");
    })
    .unwrap();
    undo(cx, handle);
    assert_eq!(words(&view, cx), "see docs now", "one undo takes the whole link back");
}

#[gpui_kit::test]
fn the_button_of_the_box_applies_it_as_enter_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.simulate_input(handle, "https://example.org/a");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-link-apply")).unwrap();
    assert_eq!(words(&view, cx), "see [docs](https://example.org/a) now");
    cx.update_window(handle, |_, window, cx| assert!(!box_is_up(window, cx))).unwrap();
}

#[gpui_kit::test]
fn escape_puts_the_box_away_and_writes_nothing_and_the_words_stay_selected(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.simulate_input(handle, "example.com");
    press(cx, handle, "escape");
    assert_eq!(words(&view, cx), "see docs now");
    cx.update_window(handle, |_, window, cx| {
        assert!(!box_is_up(window, cx), "the box is gone");
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is the field's again");
        assert_eq!(selected_words(&view, cx), "docs");
        assert!(view.read(cx).link_box(cx).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn enter_with_nothing_typed_leaves_the_box_open_and_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    press(cx, handle, "enter");
    assert_eq!(words(&view, cx), "see docs now");
    cx.update_window(handle, |_, window, cx| assert!(box_is_up(window, cx), "the box waits for an address")).unwrap();
}

#[gpui_kit::test]
fn the_keyboard_going_back_to_the_field_puts_the_box_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    // A window of the test platform is not in front until something brings it, and a window that is not in front tells no one that a focus has left a line (the frame says where the focus
    // stood only while the window is active): a person's window is in front, so this one is, and it draws once so that the frame has the focus where it is before it moves.
    bring_to_front(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert!(!box_is_up(window, cx), "the box is gone with the keyboard");
        assert_eq!(view.read(cx).draft(cx), "see docs now");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_copied_address_still_goes_on_the_words_at_once_and_no_box_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("https://example.com/docs".to_string()));
        click_named(window, cx, "chat-format-link");
        assert_eq!(view.read(cx).draft(cx), "see [docs](https://example.com/docs) now");
        assert!(!box_is_up(window, cx), "no box opens when there is an address to put");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_address_pasted_over_selected_words_makes_them_a_link_and_at_a_caret_it_is_plain_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, _, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("https://example.com".to_string()))).unwrap();
    paste_key(cx, handle);
    assert_eq!(words(&view, cx), "see [docs](https://example.com) now", "the pasted address makes the selected words a link");
    cx.update(|cx| assert_eq!(selected_words(&view, cx), "docs", "the words stay selected"));
    undo(cx, handle);
    assert_eq!(words(&view, cx), "see docs now", "one undo takes the link back");
    // At a caret the paste is the field's own: the address is words.
    cx.update_window(handle, |_, window, cx| say(&view, "see docs now", 12..12, window, cx)).unwrap();
    paste_key(cx, handle);
    assert_eq!(words(&view, cx), "see docs nowhttps://example.com");
    // Selected words that are an address themselves are replaced, and not made a link.
    cx.update_window(handle, |_, window, cx| say(&view, "go https://old.example now", 3..22, window, cx)).unwrap();
    paste_key(cx, handle);
    assert_eq!(words(&view, cx), "go https://example.com now");
}
