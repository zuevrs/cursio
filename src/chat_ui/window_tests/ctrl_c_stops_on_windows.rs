//! Control and C in a Thread on Windows, where it is the copy and, with nothing to copy, the stop of the agent (as it is the stop alone on a Mac, where the copy is Command
//! and C). The field takes the copy before the key is asked for a stop, so the Thread asks for the stop itself when the copy had nothing to take: a Thread at work is stopped
//! by it with nothing selected, and is not stopped when something is (words of the field), or when nothing is at work.

use super::*;
use crate::testkit::chords;

/// An answer that is still being written: the agent is at work.
fn at_work() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// An answer that is over.
fn at_rest() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// Whether the agent was told to stop since `forget_told`.
fn was_told_to_stop() -> bool {
    said_so().iter().any(|input| matches!(input, chat::Input::Cancel))
}

/// The keyboard is in the field of the Thread, as it is when the pane opens.
fn keyboard_in_the_field(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    let field = view.read(cx).focus.clone();
    window.focus(&field, cx);
    let _ = frames_of(window, cx);
}

#[gpui_kit::test]
fn control_and_c_stops_an_agent_at_work_when_nothing_is_selected_to_copy(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    cx.update(crate::app::bind_keys);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        keyboard_in_the_field(&view, window, cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        assert_eq!(view.read(cx).stops_pressed(), 0, "nothing has stopped it yet");
        window.press(&chords::secondary("c"), cx);
        assert_eq!(view.read(cx).stops_pressed(), 1, "Control and C with nothing to copy is the stop");
        assert!(was_told_to_stop(), "and the agent was told");
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("before"), "nothing was copied over what was on the clipboard");
    })
    .unwrap();
}

#[gpui_kit::test]
fn control_and_c_copies_the_words_selected_in_the_field_and_does_not_stop_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work());
    cx.update(crate::app::bind_keys);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("my own words", window, cx)));
        keyboard_in_the_field(&view, window, cx);
        let field = view.read(cx).composer.clone();
        field.update(cx, |input, cx| input.select_all(window, cx));
        assert!(field.read(cx).is_copyable(), "the field has a selection of its own");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("my own words"), "the field copies what is selected in it");
        assert_eq!(view.read(cx).stops_pressed(), 0, "and that is all it does");
        assert!(!was_told_to_stop());
    })
    .unwrap();
}

#[gpui_kit::test]
fn control_and_c_in_a_thread_that_is_not_at_work_has_nothing_to_stop_and_nothing_to_copy(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_rest());
    cx.update(crate::app::bind_keys);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        keyboard_in_the_field(&view, window, cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(view.read(cx).stops_pressed(), 0, "nothing is at work: no stop is asked for");
        assert!(!was_told_to_stop());
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("before"));
    })
    .unwrap();
}
