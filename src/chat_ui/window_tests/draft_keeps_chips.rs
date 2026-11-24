//! A chip comes back as a chip (b3834). A chip that stands in the words of the field (b3282) is one piece of them. What is saved with a draft and what the arrow up
//! brings back are the words that the chip stands for, and both came back into the field as plain words, which the caret and Backspace take a letter at a time, with no
//! picture and no name. What is kept with the words now is where each chip stood and what it was, and the field takes the words back with the chips in them.

use super::format_keys::field_with;
use super::*;
use crate::chat_offer::Offer;
use crate::scrollsave;
use std::ops::Range;

/// The chips that the field holds: the id of each, where it stands in the words, and the name that it shows.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, Range<usize>, String)> {
    cx.update(|cx| view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.token().id().to_string(), span.range(), span.token().label().to_string())).collect())
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

/// A window whose field holds `see @README.md  and so on`, the file one chip of it, as it stands there when it is chosen from the list of an `@`.
fn with_a_file_chip(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see @REA and so on", 0..0);
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_chip_in_a_draft_that_was_saved_and_in_a_message_that_the_arrow_brings_back_is_a_chip_again(cx: &mut TestAppContext) {
    let _drafts = scrollsave::use_test_draft_dir("draft-keeps-chips");
    let (_guard, handle, view) = with_a_file_chip(cx);
    let held = chips(cx, &view);
    assert_eq!(held.len(), 1, "the field holds the chip: {held:?}");
    let words = words_of(cx, &view);
    // The draft as it is saved while the words are written, and as it is read when the Thread comes back with a field that has nothing in it yet.
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    assert_eq!(words_of(cx, &view), words, "the draft comes back as the words that it was");
    assert_eq!(chips(cx, &view), held, "and the file in it is one piece of them again");
    // The message that was sent, brought back by the arrow up.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.send(window, cx);
            assert_eq!(view.draft(cx), "", "what was sent leaves the field");
            assert!(view.recall_step(true, window, cx), "the arrow up is the history's while the field has nothing in it");
        })
    })
    .unwrap();
    assert_eq!(words_of(cx, &view), words, "the message comes back as the words that it was");
    assert_eq!(chips(cx, &view), held, "and the file in it is one piece of them again");
}
