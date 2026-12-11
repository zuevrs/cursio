//! Command-A in a Thread takes the words of the answer that the last click was in, and never the whole Thread. A click in an answer gives the keyboard to
//! the words of that answer (the kit's text view), whose own Select all is what the key reaches; with the keyboard in an empty field there is nothing to
//! select, and the Thread's words stay as they were.

use super::*;
use crate::testkit::chords;
use crate::testkit::steps::{press_at, release_at};

/// Two turns, each with an answer of words of its own, so that what a selection took is told apart by them. The answers are the items 1 and 4.
fn two_answers() -> Vec<Event> {
    vec![
        Event::User { text: "which tool first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Alpha reads the notes before anything else.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::User { text: "and which after".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Bravo writes the summary once the notes are read.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A tall window with the app's own keys, its frames drawn.
fn a_thread_of_two_answers(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, two_answers());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// A click, the button down and up at one place, in the first words of the answer that a script knows by `name`.
fn click_in(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let at = cx
        .update_window(handle, |_, window, cx| {
            let _ = frames_of(window, cx);
            let (_, line) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
            (46.0 + user_box::TEXT_IN + 40.0, line)
        })
        .unwrap();
    press_at(cx, handle, at);
    release_at(cx, handle, at);
    cx.run_until_parked();
}

/// What the window holds as selected after the key, read in a frame of its own.
fn selected_after(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> String {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        gpui_kit::base::TextSelection::selected_text(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn command_a_after_a_click_in_an_answer_selects_the_words_of_that_answer_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = a_thread_of_two_answers(cx);
    click_in(cx, handle, "chat-said-1");
    let first = selected_after(cx, handle, &chords::secondary("a"));
    assert!(first.contains("Alpha reads the notes"), "the answer that was clicked is selected: {first:?}");
    for other in ["Bravo", "which tool first", "and which after"] {
        assert!(!first.contains(other), "never the whole Thread: {other:?} is not in {first:?}");
    }
    // The last click decides: a click in the other answer lets go of the first and the key takes the second.
    click_in(cx, handle, "chat-said-4");
    let second = selected_after(cx, handle, &chords::secondary("a"));
    assert!(second.contains("Bravo writes the summary"), "the answer that was clicked last is selected: {second:?}");
    assert!(!second.contains("Alpha"), "and the one that was clicked before is let go of: {second:?}");
}

#[gpui_kit::test]
fn command_a_with_the_keyboard_in_an_empty_field_selects_nothing_of_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, view) = a_thread_of_two_answers(cx);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    let taken = selected_after(cx, handle, &chords::secondary("a"));
    assert_eq!(taken, "", "no click was made in an answer, so no words are taken: {taken:?}");
    cx.update_window(handle, |_, window, cx| {
        assert!(!gpui_kit::base::TextSelection::has_selection(window, cx), "and the window holds no selection");
        assert_eq!(view.read(cx).draft(cx), "", "the field is left as it was");
    })
    .unwrap();
}
