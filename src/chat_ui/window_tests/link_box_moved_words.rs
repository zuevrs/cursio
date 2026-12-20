//! The box of a link puts its link on the words that it was opened for and on no others. Words that come into the draft while it is open (a dictation, a message that was taken back) move
//! the place that the box remembers, and the address that was typed in it is not for what stands there now: the box is put away, the draft is as it is, and the Link button, used again over
//! the words that are selected, opens it anew. The box itself, with the words that stay where they were, is `link_editor.rs`.

use super::edit_and_revert::click_named;
use super::format_keys::{field_with, press, say, selected_words, words};
use super::*;

/// A window with `see docs now` in the field and `docs` selected, no address on the clipboard, and the box of a link open with `example.com` typed in its line.
fn opened_with_an_address(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("just some words".to_string()));
        click_named(window, cx, "chat-format-link");
    })
    .unwrap();
    cx.simulate_input(handle, "example.com");
    assert_eq!(cx.update(|cx| view.read(cx).link_box(cx)).as_deref(), Some("example.com"), "the box is open with the address in its line");
    (guard, handle, view)
}

#[gpui_kit::test]
fn words_that_come_into_the_draft_while_the_box_is_open_get_no_link_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened_with_an_address(cx);
    // Words written before the ones that the box is for: the place that it remembers (`4..8`) is `see ` now.
    cx.update_window(handle, |_, window, cx| say(&view, "so, see docs now", 0..0, window, cx)).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).link_box(cx)).as_deref(), Some("example.com"), "the box is still open over the new words");
    press(cx, handle, "enter");
    assert_eq!(words(&view, cx), "so, see docs now", "no link is put on what stands where the words were");
    assert!(cx.update(|cx| view.read(cx).link_box(cx)).is_none(), "and the box is put away");
}

#[gpui_kit::test]
fn the_same_words_where_they_stood_get_their_link_as_they_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened_with_an_address(cx);
    // Words written after the ones that the box is for do not move them.
    cx.update_window(handle, |_, window, cx| say(&view, "see docs now, then more", 0..0, window, cx)).unwrap();
    press(cx, handle, "enter");
    assert_eq!(words(&view, cx), "see [docs](https://example.com) now, then more", "the words that the box was opened for are where they were: they get the link");
    cx.update_window(handle, |_, _, cx| assert_eq!(selected_words(&view, cx), "docs", "and stay selected")).unwrap();
}
