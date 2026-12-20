//! A selection that ends where a mention ends. The mention is the words that name the file and a space, and the field takes a chip whole: a mark goes round the words that are not blank, which stop
//! before that space, so the field would write over the space with them and the words after the mention would come a space closer. Only the marks are written, and Undo gives the mention back.
//! What the commands write is `tests/prompt_marks_edits.rs`; a mention beside the words is `format_exact`.

use super::format_keys::{field_with, press, select, selected_words, undo, words};
use super::*;
use crate::chat_offer::Offer;
use std::ops::Range;

/// A window whose field holds `see @README.md  and so on`, the file one chip of it as it stands when it is chosen from the list of an `@`.
fn with_a_file_chip(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see @REA and so on", 0..0);
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
    (guard, handle, view)
}

/// Where the chip of the field stands in its words.
fn chip_range(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Range<usize> {
    cx.update(|cx| view.read(cx).composer.read(cx).tokens().iter().map(|span| span.range()).next().expect("the field holds a chip"))
}

#[gpui_kit::test]
fn words_that_end_with_a_mention_are_formatted_and_the_space_that_ends_it_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_file_chip(cx);
    let before = words(&view, cx);
    let chip = chip_range(cx, &view);
    let end = chip.end - 1;
    assert_eq!(&before[end..chip.end], " ", "a mention ends with a space: {before:?}");
    cx.update(|cx| select(&view, 0..chip.end, cx));
    press(cx, handle, "cmd-i");
    assert_eq!(words(&view, cx), format!("*{}*{}", &before[..end], &before[end..]), "only the marks are written, and every byte after the words is as it was");
    assert_eq!(cx.update(|cx| selected_words(&view, cx)), &before[..end], "the words that were marked are the selection");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before, "Undo gives the words back");
    assert_eq!(chip_range(cx, &view), chip, "and the mention is a chip again");
}

#[gpui_kit::test]
fn a_mention_that_is_formatted_alone_keeps_the_words_after_it_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_file_chip(cx);
    let before = words(&view, cx);
    let chip = chip_range(cx, &view);
    cx.update(|cx| select(&view, chip, cx));
    press(cx, handle, "cmd-i");
    assert_eq!(words(&view, cx), before.replacen("@README.md", "*@README.md*", 1), "the mark is round the name, and the two spaces before the next word are two");
    assert_eq!(cx.update(|cx| selected_words(&view, cx)), "@README.md");
    press(cx, handle, "cmd-i");
    assert_eq!(words(&view, cx), before, "the same key again takes the mark off, byte for byte");
}
