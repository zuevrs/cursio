//! Where the keyboard is when the bar over a selection of the Thread is put away (`night_focus_returns`). The press that selects words puts the
//! keyboard on them (a stop of the message, which takes no letters), so a bar that went away at Escape or at a press on Copy left the next letter
//! with nowhere to go: "I pressed Esc and now typing does nothing". The keyboard goes back to the field when the bar goes, as it does after Quote.

use super::*;

fn an_answer() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of the app's own keys, and a drag along the first words of the answer: the bar is up and the keyboard is where the drag put it.
fn dragged_over_the_answer(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let (_, line) = crate::probe::centre("chat-said-1").expect("the answer is drawn");
        // Mended to the new fact: the words of an answer begin `TEXT_IN` further in, at the text edge, so the drag begins as far
        // into them as it did (6 points) and ends as far along (the same twelve letters).
        let edge = user_box::TEXT_IN;
        window.drag(gpui_kit::point(px(46.0 + edge), px(line)), gpui_kit::point(px(160.0 + edge), px(line)), cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The names of what the keyboard's path holds, as the keymap sees them: empty when the keyboard is on a handle that is not in the frame.
fn path_of(window: &Window) -> String {
    window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")
}

#[gpui_kit::test]
fn escape_that_takes_the_bar_away_leaves_the_keyboard_in_the_field_and_not_on_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).picked.as_ref().is_some_and(|picked| !picked.text.is_empty()), "the drag brings the bar");
        assert!(!view.read(cx).focus.contains_focused(window, cx), "the press that selected has the keyboard on the words: {}", path_of(window));
        window.press("escape", cx);
        let _ = frames_of(window, cx);
        assert!(view.read(cx).picked.is_none(), "Escape took the bar away");
        assert!(view.read(cx).focus.contains_focused(window, cx), "the keyboard is not in the field after Escape: {}", path_of(window));
        assert!(path_of(window).contains("Composer"), "a letter typed now has the field to go to: {}", path_of(window));
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_in_the_field_with_no_bar_is_not_taken_for_the_bars(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        let _ = frames_of(window, cx);
        // The second Escape has no bar to take: the keyboard stays in the field and the draft is left alone.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("kept words", window, cx)));
        window.press("escape", cx);
        let _ = frames_of(window, cx);
        assert!(view.read(cx).focus.contains_focused(window, cx), "the keyboard left the field: {}", path_of(window));
        assert_eq!(view.read(cx).draft(cx), "kept words");
    })
    .unwrap();
}
