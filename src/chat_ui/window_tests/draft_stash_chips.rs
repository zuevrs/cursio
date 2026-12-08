//! The chips of a draft that Control-S put aside (`chat_ui::draft_stash`). The words in the slot are part of the Thread's saved draft, and a window that closes finds them in the field again; what stood in
//! them as a chip (a file chosen from the list of an `@`) is saved with the words, so that it is a chip again and not the plain words that it stands for.

use super::draft_stash::{in_the_field, key, write};
use super::*;
use crate::chat_offer::Offer;
use std::ops::Range;

/// The chips that the field holds: the id of each, where it stands in the words, and the name that it shows.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, Range<usize>, String)> {
    cx.update(|cx| view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.token().id().to_string(), span.range(), span.token().label().to_string())).collect())
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn a_chip_in_a_draft_that_is_put_aside_is_a_chip_again_when_the_saved_draft_is_read_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-stash-chips");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    write(cx, handle, &view, "see @REA and so on");
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
    let held = chips(cx, &view);
    let words = words_of(cx, &view);
    assert_eq!(held.len(), 1, "the field holds the chip: {held:?}");

    // Control-S: the words and the chip are in the slot, and the field is empty.
    key(cx, handle, "ctrl-s");
    assert_eq!(words_of(cx, &view), "", "the field is empty");
    assert_eq!(cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| stash.chips.len())), Some(1), "the slot kept the chip");

    // The draft as it is saved while the slot holds it, and as a window that comes after this one reads it: the slot is not saved, only the draft is.
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    assert_eq!(words_of(cx, &view), words, "the words of the slot are in the field again");
    assert_eq!(chips(cx, &view), held, "and the file in them is one piece of them again, where it stood");
}
