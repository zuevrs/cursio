//! ⇧⌘V is the paste of the words as they are, and words that are too big for the field (over a megabyte or over ten thousand lines) are kept as a file under a chip the first time, with a line that
//! says so and names the key that forces them: the same key again, which puts the words in the field and takes the chip away (`paste_big_as_file`). The limits themselves are
//! `paste_chip/big_tests.rs`.

use super::*;
use crate::chat_ui::paste_chip::big_words;

/// `count` short lines, the word `tag` first on each so that two texts are two.
fn lines_of(tag: &str, count: usize) -> String {
    (1..=count).map(|n| format!("{tag} {n}\n")).collect()
}

/// What the Thread says, as notes of the window's own, in order.
fn said(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

/// The keyboard is in the field, `text` is on the clipboard, and the key for the words as they are is pressed.
fn paste_as_text(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        window.press("cmd-shift-v", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn words_over_ten_thousand_lines_are_kept_as_a_file_by_the_key_for_words_and_the_same_key_again_forces_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let text = lines_of("big", 10_001);
    paste_as_text(cx, handle, &view, &text);
    cx.update(|cx| {
        assert_eq!(view.read(cx).files.len(), 1, "a chip stands for them");
        assert_eq!(view.read(cx).files[0].size, text.len() as u64, "all of the words are in its file");
        assert_eq!(view.read(cx).draft(cx), "", "and the field has none of them");
        assert_eq!(said(&terminal, cx), [big_words()], "a line says so, with the key that forces the words");
    });
    // The same key again: the words go into the field as the key asks, and the chip that was kept for them goes.
    paste_as_text(cx, handle, &view, &text);
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx), text, "all of the words are in the field, as text");
        assert!(view.read(cx).files.is_empty(), "and no chip stands beside them");
        assert_eq!(said(&terminal, cx).len(), 1, "nothing more is said");
    });
}

#[gpui_kit::test]
fn words_over_a_megabyte_in_one_line_are_kept_as_a_file_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let text = "a".repeat((1 << 20) + 1);
    paste_as_text(cx, handle, &view, &text);
    cx.update(|cx| {
        assert_eq!(view.read(cx).files.len(), 1);
        assert_eq!(view.read(cx).files[0].size, text.len() as u64);
        assert_eq!(view.read(cx).draft(cx), "");
    });
}

#[gpui_kit::test]
fn words_at_the_limit_go_into_the_field_as_they_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let text = lines_of("limit", 10_000);
    paste_as_text(cx, handle, &view, &text);
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx), text, "ten thousand lines are the field's");
        assert!(view.read(cx).files.is_empty(), "no chip");
        assert!(said(&terminal, cx).is_empty(), "and nothing is said");
    });
}

#[gpui_kit::test]
fn other_big_words_are_kept_as_a_file_of_their_own_and_are_not_forced_by_the_key_that_forced_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (lines_of("first", 10_001), lines_of("second", 10_001));
    paste_as_text(cx, handle, &view, &first);
    paste_as_text(cx, handle, &view, &second);
    cx.update(|cx| {
        assert_eq!(view.read(cx).files.len(), 2, "two texts are two files");
        assert_eq!(view.read(cx).draft(cx), "", "and the words of neither are in the field");
    });
    // The chip of the first is taken off by hand: the same words pasted again are kept again, and not forced.
    cx.update(|cx| view.update(cx, |view, cx| view.detach(0, cx)));
    paste_as_text(cx, handle, &view, &first);
    cx.update(|cx| {
        assert_eq!(view.read(cx).files.len(), 2, "the second is there still, and the first is kept again");
        assert_eq!(view.read(cx).draft(cx), "");
    });
}

#[gpui_kit::test]
fn the_plain_paste_of_big_words_is_a_chip_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let text = lines_of("plain", 10_001);
    cx.update_window(handle, |_, window, cx| {
        crate::app::bind_keys(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        window.press(&crate::testkit::chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(view.read(cx).files.len(), 1);
        assert_eq!(view.read(cx).draft(cx), "");
        assert!(said(&terminal, cx).is_empty(), "the line is the one of the key for words: this key kept them by its own rule");
    });
}
