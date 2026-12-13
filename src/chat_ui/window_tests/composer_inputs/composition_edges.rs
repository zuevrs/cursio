//! The edges of a composition in the field of a Thread, as an input method drives it through the input handler (`draft_marked_text.rs` has its steps and what the Thread makes of the field while it goes on): a composition that
//! the method cancels leaves the field as it was, one that begins over selected words takes them and one step of undo gives them back, a word that was committed is ONE step of undo and not a letter of it, a key that takes a
//! letter back while letters are marked edits them, the caret of the method stands where it put it inside the marked letters, a turn that is at work does not make a composition a message, and a draft that comes back over
//! a composition leaves no marked letters behind. What a real input method does with Return and with Escape while it composes (it keeps them for itself) is not here: the harness has no input method.

use crate::chat_ui::window_tests::format_keys::{field_with, press, undo, words};
use super::*;
use std::ops::Range;

/// The input method marks `text` where the caret is (over what it marked before, or over what is selected), and its own caret is `selected` in it (in UTF-16 units, as the system says).
fn mark(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, selected: Range<usize>) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(selected), window, cx));
    })
    .unwrap();
}

/// The word that was picked takes the place of what was marked, and is marked no more.
fn commit(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_text_in_range(None, text, window, cx));
    })
    .unwrap();
}

/// Whether the field holds letters that are marked.
fn is_marked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
    })
    .unwrap()
}

/// Where the field has its selection, as bytes of its words.
fn selection(cx: &TestAppContext, view: &Entity<ChatView>) -> Range<usize> {
    view.read_with(cx, |view, cx| view.composer.read(cx).selected_range())
}

#[gpui_kit::test]
fn a_composition_that_the_method_cancels_leaves_the_field_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "ab ", 3..3);
    mark(cx, handle, &view, "ni", 2..2);
    assert_eq!(words(&view, cx), "ab ni", "the letters are in the field while they are marked");
    assert!(is_marked(cx, handle, &view));
    // What Escape is to the method: the marked letters are told again as none.
    mark(cx, handle, &view, "", 0..0);
    assert_eq!(words(&view, cx), "ab ", "what was marked is gone, and what was there is as it was");
    assert!(!is_marked(cx, handle, &view), "and nothing is marked any more");
    assert_eq!(selection(cx, &view), 3..3, "the caret is where it was before the composition");
}

#[gpui_kit::test]
fn a_composition_over_selected_words_takes_them_and_one_step_of_undo_gives_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "hello world", 6..11);
    mark(cx, handle, &view, "ni", 2..2);
    assert_eq!(words(&view, cx), "hello ni", "the marked letters stand where the selected words stood");
    commit(cx, handle, &view, "\u{4f60}");
    assert_eq!(words(&view, cx), "hello \u{4f60}");
    assert!(!is_marked(cx, handle, &view), "a word that was picked is not marked");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "hello world", "one step of undo is the selected words, whole");
}

#[gpui_kit::test]
fn undo_takes_the_whole_committed_word_and_not_a_letter_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "ab ", 3..3);
    for (step, caret) in [("n", 1), ("ni", 2), ("\u{4f60}", 1)] {
        mark(cx, handle, &view, step, caret..caret);
    }
    commit(cx, handle, &view, "\u{4f60}\u{597d}");
    assert_eq!(words(&view, cx), "ab \u{4f60}\u{597d}");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "ab ", "the steps of the composition are one step of undo, and what was there stays");
}

#[gpui_kit::test]
fn the_key_that_takes_a_letter_back_takes_of_the_marked_letters_and_never_of_what_was_written_before_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "ab ", 3..3);
    mark(cx, handle, &view, "ni", 2..2);
    // The system gives the key to the input method while it composes, so the field's own Backspace is only what a method that declined the key leaves: it edits the letters that are marked.
    press(cx, handle, "backspace");
    let left = words(&view, cx);
    assert!(left.starts_with("ab ") && left.len() < "ab ni".len(), "something of the marked letters is gone and none of what was before them: {left:?}");
}

#[gpui_kit::test]
fn the_caret_of_the_method_stands_where_it_put_it_inside_the_marked_letters(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "ab ", 3..3);
    mark(cx, handle, &view, "nihao", 2..2);
    assert_eq!(selection(cx, &view), 5..5, "between the second marked letter and the third");
    mark(cx, handle, &view, "nihao", 5..5);
    assert_eq!(selection(cx, &view), 8..8, "after the last of them");
    assert_eq!(words(&view, cx), "ab nihao", "and the letters are the same");
}

#[gpui_kit::test]
fn a_composition_while_a_turn_runs_is_a_draft_like_any_other_and_nothing_is_said(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "first".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| window.focus(&view.focus, cx));
    })
    .unwrap();
    forget_told();
    mark(cx, handle, &view, "ni", 2..2);
    commit(cx, handle, &view, "\u{4f60}");
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "\u{4f60}", "the word is in the field");
    assert!(!cx.update(|cx| view.read(cx).empty), "and it is what is written");
    assert!(said_so().is_empty(), "nothing is said to the agent, and nothing waits for it: {:?}", said_so());
}

#[gpui_kit::test]
fn a_draft_that_comes_back_over_marked_letters_leaves_none_of_them_behind(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("composition-edges");
    let (_guard, handle, view) = field_with(cx, "saved words", 11..11);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // A Thread that is just up, with nothing written, while a person has begun to compose: the letters are not written yet, so the field is empty to the Thread, and the draft of its session comes back.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
        })
    })
    .unwrap();
    mark(cx, handle, &view, "ni", 2..2);
    assert!(is_marked(cx, handle, &view));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.draft_restore(window, cx))).unwrap();
    assert_eq!(words(&view, cx), "saved words", "the field is the draft, with nothing of the letters that were marked in it");
    assert!(!is_marked(cx, handle, &view), "and what was marked is not marked in it any more");
}
