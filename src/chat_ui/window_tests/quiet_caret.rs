//! The program speaking does not move the keyboard (fix140, the window monkey, seed 1016).
//!
//! The kit's `set_cursor_position` also focuses the field. A Thread sets the caret when its program speaks: the messages that waited come back
//! to the field after a Stop (`ChatView::address`), and a saved draft comes back once the session is known (`draft_restore`). Both are reached
//! from the observer of the terminal, which runs for a Thread in a tab that is NOT in front too, so such a Thread took the keyboard to a field
//! that is not drawn, and every key of the window was dead until a click. The caret is now set with `caret_to_end_quietly`: the words and the
//! caret come back, and the keyboard stays where it was.

use super::*;
use crate::scrollsave::{self, ChatDraft};

/// Puts the keyboard on a place that is no part of this field: the field of a Thread in another tab, a menu, the rail.
fn keyboard_elsewhere(cx: &mut TestAppContext, handle: AnyWindowHandle) -> gpui_kit::FocusHandle {
    cx.update_window(handle, |_, window, cx| {
        let elsewhere = cx.focus_handle();
        window.focus(&elsewhere, cx);
        elsewhere
    })
    .unwrap()
}

/// The program says these things to the Thread; the observer of the Thread runs on them as it does in a window.
fn the_program_says(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, events: Vec<Event>) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// A turn that runs with one message that waits for it.
fn running_with_one_waiting() -> Vec<Event> {
    vec![
        Event::User { text: "running turn".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::User { text: "waiting".into(), queued: true, files: Vec::new() },
    ]
}

/// What the program says when a Stop gives the waiting message back.
fn stop_gives_it_back() -> Vec<Event> {
    vec![
        Event::Unqueued { at: 0 },
        Event::QueueDropped { part: None, texts: vec!["waiting".into()], files: Vec::new() },
        Event::Working { doing: None, secs: 0 },
    ]
}

#[gpui_kit::test]
fn a_message_that_waited_comes_back_to_the_field_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, running_with_one_waiting());
    let elsewhere = keyboard_elsewhere(cx, handle);
    the_program_says(cx, handle, &terminal, stop_gives_it_back());
    cx.update_window(handle, |_, window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "waiting", "the message is in the field");
            assert_eq!(view.composer.read(cx).cursor_position(), end_of("waiting"), "with the caret at its end");
        });
        assert_eq!(window.focused(cx), Some(elsewhere.clone()), "and the keyboard is where it was, not in this field");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_field_that_has_the_keyboard_keeps_it_when_the_message_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, running_with_one_waiting());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).unwrap();
    the_program_says(cx, handle, &terminal, stop_gives_it_back());
    cx.update_window(handle, |_, window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "waiting");
            assert!(view.focus.is_focused(window), "the field had the keyboard and has it");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_saved_draft_comes_back_to_the_field_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("quiet-caret-draft");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "what was typed before".into(), ..Default::default() }).unwrap();
    let elsewhere = keyboard_elsewhere(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The state of a Thread that has not looked for its draft yet.
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "what was typed before", "the draft is in the field");
            assert_eq!(view.composer.read(cx).cursor_position(), end_of("what was typed before"), "with the caret at its end");
        });
        assert_eq!(window.focused(cx), Some(elsewhere.clone()), "and the keyboard is where it was, not in this field");
    })
    .unwrap();
}
