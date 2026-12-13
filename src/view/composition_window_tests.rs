//! What a pane does with what the input method of the system gives it (`EntityInputHandler`): the letters that it is composing are shown at the cursor and are not the program's until it commits them, a composition
//! that it cancels types nothing, a commit is typed once and as it is, in place of the letters that were composed, and a caret that it puts beyond the letters stays inside them. What the system's own method does
//! with its keys (Enter and Escape while it composes go to it first) is its own, and a person's to try.
use super::ground_window_tests::Pane;
use super::*;
use crate::testkit::hostile;
use gpui_kit::{EntityInputHandler as _, TestAppContext};

/// Everything the pane was asked to send so far, as bytes.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<u8> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes().concat())
}

/// The method marks `text` as what it is composing, with its caret at `caret` (counted in UTF-16 units, as the system counts).
fn mark(pane: &Pane, cx: &mut TestAppContext, text: &str, caret: Option<usize>) {
    cx.update_window(pane.handle, |_, window, cx| {
        pane.view.update(cx, |view, cx| view.replace_and_mark_text_in_range(None, text, caret.map(|at| at..at), window, cx));
    })
    .expect("the window is open");
}

/// The method commits `text`.
fn commit(pane: &Pane, cx: &mut TestAppContext, text: &str) {
    cx.update_window(pane.handle, |_, window, cx| {
        pane.view.update(cx, |view, cx| view.replace_text_in_range(None, text, window, cx));
    })
    .expect("the window is open");
}

/// What the method is told is marked.
fn marked(pane: &Pane, cx: &mut TestAppContext) -> Option<Range<usize>> {
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.marked_text_range(window, cx))).expect("the window is open")
}

/// Where the method is told the caret is.
fn caret(pane: &Pane, cx: &mut TestAppContext) -> Range<usize> {
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.selected_text_range(false, window, cx)))
        .expect("the window is open")
        .expect("a selection")
        .range
}

#[gpui_kit::test]
fn letters_that_the_method_is_composing_are_shown_and_not_typed_until_it_commits_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 131, false);
    let before = sent(&pane, cx);
    mark(&pane, cx, "ni", Some(2));
    assert_eq!(marked(&pane, cx), Some(0..2));
    mark(&pane, cx, "nihao", Some(5));
    assert_eq!(marked(&pane, cx), Some(0..5), "the composition grows, and it is one range from its first letter");
    assert_eq!(sent(&pane, cx), before, "nothing of it is for the program yet");
    commit(&pane, cx, "你好");
    assert_eq!(marked(&pane, cx), None, "a commit ends the composition");
    assert_eq!(sent(&pane, cx), [before.as_slice(), "你好".as_bytes()].concat(), "what was committed is typed once, and the letters that were composed are not typed with it");
}

#[gpui_kit::test]
fn a_composition_that_the_method_cancels_or_lets_go_of_types_nothing(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 132, false);
    let before = sent(&pane, cx);
    mark(&pane, cx, "ni", Some(2));
    mark(&pane, cx, "", None);
    assert_eq!(marked(&pane, cx), None, "marking nothing cancels");
    mark(&pane, cx, "ni", Some(2));
    commit(&pane, cx, "");
    assert_eq!(marked(&pane, cx), None, "so does a commit of nothing");
    mark(&pane, cx, "ni", Some(2));
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.unmark_text(window, cx))).expect("the window is open");
    assert_eq!(marked(&pane, cx), None, "and a method that lets go of what it composed");
    assert_eq!(sent(&pane, cx), before, "none of the three typed a letter");
}

#[gpui_kit::test]
fn a_caret_that_the_method_puts_beyond_the_letters_it_composes_is_kept_inside_them(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 133, false);
    mark(&pane, cx, "ni", Some(9));
    assert_eq!(caret(&pane, cx), 2..2, "the end of the letters, and not a place that is not there");
    mark(&pane, cx, "你好", Some(1));
    assert_eq!(caret(&pane, cx), 1..1, "counted in the units of the system, which are not bytes");
    mark(&pane, cx, "👨\u{200d}👩\u{200d}👧\u{200d}👦", None);
    assert_eq!(caret(&pane, cx), 11..11, "no caret is the end: a family of emoji is eleven units");
    assert_eq!(marked(&pane, cx), Some(0..11));
}

#[gpui_kit::test]
fn whatever_the_method_commits_is_typed_as_it_is_once(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 134, false);
    for (name, text) in hostile::texts() {
        // What has a control character in it is what a key sends, and the method has no such text to give.
        if text.is_empty() || text.chars().any(char::is_control) {
            continue;
        }
        let before = sent(&pane, cx);
        mark(&pane, cx, &text, None);
        commit(&pane, cx, &text);
        assert_eq!(marked(&pane, cx), None, "`{name}`");
        assert_eq!(sent(&pane, cx), [before.as_slice(), text.as_bytes()].concat(), "`{name}`: typed once, as UTF-8, and not as the letters of the composition as well");
    }
}
