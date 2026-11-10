//! A letter typed while the keyboard is on the words of a Thread (`build35_letter_on_words`, his lift of 2026-10-25): it goes to the Thread's field and
//! the keyboard moves there. A press or a drag on the words puts the keyboard on a stop of the message, which takes no letters, so what a person typed
//! after selecting a sentence went nowhere until Escape. Every other meaning that a key has on the words stays, and so does every field's own letters.

use super::*;
use crate::testkit::chords;
use gpui_kit::Keystroke;

fn an_answer() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of the app's own keys, and a drag along the first words of the answer: the bar is up and the keyboard is where the drag put it.
fn dragged_over(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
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

fn dragged_over_the_answer(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    dragged_over(cx, an_answer())
}

/// The names of what the keyboard's path holds, as the keymap sees them.
fn path_of(window: &Window) -> String {
    window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")
}

/// The keyboard is on the words of the answer (the stop of its message), and in no field.
fn on_the_words(view: &Entity<ChatView>, window: &Window, cx: &App) -> bool {
    crate::controls::stop_here(window).is_some_and(|name| name.starts_with("msg-row-")) && !view.read(cx).focus.contains_focused(window, cx)
}

/// The keyboard is in the Thread's field, the end of the path being the field's own.
fn in_the_field(view: &Entity<ChatView>, window: &Window, cx: &App) -> bool {
    view.read(cx).focus.contains_focused(window, cx) && path_of(window).contains("Composer")
}

#[gpui_kit::test]
fn a_letter_after_a_drag_on_the_words_is_in_the_draft_and_the_keyboard_is_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(on_the_words(&view, window, cx), "the drag has the keyboard on the words: {}", path_of(window));
        window.press("q", cx);
        assert_eq!(view.read(cx).draft(cx), "q", "the letter is in the draft");
        assert!(in_the_field(&view, window, cx), "the keyboard went with it: {}", path_of(window));
        assert!(path_of(window).trim_end().ends_with("Input"), "the path ends in the field's own input: {}", path_of(window));
        // The next letter is the field's own, as every letter after the first.
        window.press("w", cx);
        assert_eq!(view.read(cx).draft(cx), "qw");
    })
    .unwrap();
}

#[gpui_kit::test]
fn space_and_a_shifted_letter_and_a_digit_are_letters_too(cx: &mut TestAppContext) {
    for (key, expect) in [("space", " "), ("shift-a", "A"), ("7", "7")] {
        let (_guard, handle, view) = dragged_over_the_answer(cx);
        cx.update_window(handle, |_, window, cx| {
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), expect, "{key}");
            assert!(in_the_field(&view, window, cx), "{key}: {}", path_of(window));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_selection_and_its_bar_are_let_go_of_when_a_letter_comes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).picked.as_ref().is_some_and(|picked| !picked.text.is_empty()), "the drag brings the bar");
        window.press("k", cx);
        let boxes = frames_of(window, cx);
        assert!(view.read(cx).picked.is_none(), "the bar is gone");
        assert!(!boxes.contains_key("chat-selection-menu"), "and is not drawn");
        assert_eq!(view.read(cx).draft(cx), "k");
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_still_copies_the_selection_and_leaves_the_keyboard_on_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        let words = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar holds words");
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(words.as_str()));
        assert!(on_the_words(&view, window, cx), "Copy leaves the keyboard on the words: {}", path_of(window));
        assert_eq!(view.read(cx).draft(cx), "", "and writes nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_key_with_command_control_or_option_is_not_a_letter_on_the_words(cx: &mut TestAppContext) {
    for key in ["cmd-k", "ctrl-k", "alt-k"] {
        let (_guard, handle, view) = dragged_over_the_answer(cx);
        cx.update_window(handle, |_, window, cx| {
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), "", "{key} writes nothing");
            assert!(!in_the_field(&view, window, cx), "{key} does not take the keyboard: {}", path_of(window));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_arrows_and_the_page_keys_are_the_words_and_do_not_move_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        for key in ["down", "up", "left", "right", "home", "end", "pagedown", "pageup", "backspace", "delete"] {
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), "", "{key} writes nothing");
            assert!(on_the_words(&view, window, cx), "{key} leaves the keyboard on the words: {}", path_of(window));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_still_goes_back_to_the_field_and_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        assert!(in_the_field(&view, window, cx), "{}", path_of(window));
        assert_eq!(view.read(cx).draft(cx), "");
        assert!(view.read(cx).picked.is_none(), "the bar is gone, as it always went at Escape");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_whose_agent_is_gone_takes_no_letter_on_its_words(cx: &mut TestAppContext) {
    let mut said = an_answer();
    said.push(Event::Over);
    let (_guard, handle, view) = dragged_over(cx, said);
    cx.update_window(handle, |_, window, cx| {
        window.press("q", cx);
        assert_eq!(view.read(cx).draft(cx), "", "there is no field to write in");
        assert!(on_the_words(&view, window, cx), "nothing moved: {}", path_of(window));
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_the_find_open_a_letter_on_the_words_is_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.open_find(window, cx));
        let _ = frames_of(window, cx);
        let stop = view.update(cx, |view, cx| view.stop_handle("msg-row-1", cx));
        window.focus(&stop, cx);
        let _ = frames_of(window, cx);
        assert!(on_the_words(&view, window, cx), "{}", path_of(window));
        window.press("q", cx);
        assert_eq!(view.read(cx).draft(cx), "", "the field is not written in");
        assert!(on_the_words(&view, window, cx), "the keyboard did not move: {}", path_of(window));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_button_that_is_a_stop_keeps_its_letters(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "fix it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "e1".into(), title: "Edit /w/src/a.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e1".into(), title: "Edit /w/src/a.rs".into(), ok: true, details: vec![Detail::File("/w/src/a.rs".into()), Detail::Added("x".into())], stopped: false },
        Event::ToolBegan { id: "e2".into(), title: "Edit /w/src/b.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "e2".into(), title: "Edit /w/src/b.rs".into(), ok: true, details: vec![Detail::File("/w/src/b.rs".into()), Detail::Added("y".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(900.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let fold = names_with(&boxes, "chat-fold-").into_iter().next().expect("the line of the work of the turn is a stop");
        let stop = view.read(cx).stop_handle(&fold, cx);
        window.focus(&stop, cx);
        let _ = frames_of(window, cx);
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(fold.as_str()));
        window.press("q", cx);
        assert_eq!(view.read(cx).draft(cx), "", "a button's stop is not the words");
        assert_eq!(crate::controls::stop_here(window).as_deref(), Some(fold.as_str()), "and the keyboard stays on it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_answer_field_of_a_card_that_asks_keeps_its_letters(cx: &mut TestAppContext) {
    let mut said = an_answer();
    said.pop();
    said.push(Event::Working { doing: Some("thinking".into()), secs: 0 });
    said.push(Event::Ask {
        id: 1,
        what: AskKind::Question,
        title: "Which one?".into(),
        details: vec![],
        offers: vec!["The first".into(), "The second".into()],
        shape: chat::Shape { head: Some("Need input".into()), free: Some("Other\u{2026}".into()), kept: true, ..Default::default() },
    });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let _ = frames_of(window, cx);
        let field = view.read(cx).ask.field.read(cx).focus.clone();
        window.focus(&field, cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-ask-1-field"), "the card's field is drawn");
        window.input("zy", cx);
    })
    .unwrap();
    // The field's text is read from its input by what listens to the input, which is told when the window's turn ends.
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).ask.field.read(cx).text(), "zy", "the answer field has its letters");
        assert_eq!(view.read(cx).draft(cx), "", "and the Thread's field has none of them");
    })
    .unwrap();
}

#[gpui_kit::test]
fn four_thousand_letters_at_once_are_neither_lost_nor_doubled(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    cx.update_window(handle, |_, window, cx| {
        let alphabet: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
        let expect: String = (0..4_000).map(|at| alphabet[at % alphabet.len()]).collect();
        // No frame is drawn between them: the platform's input handler is the one of the words (none) until a draw gives it the field's.
        for letter in expect.chars() {
            let text = letter.to_string();
            let mut keys = Keystroke::parse(&text).unwrap();
            keys.key_char = Some(text);
            window.dispatch_keystroke(keys, cx);
        }
        assert_eq!(view.read(cx).draft(cx), expect, "every letter once and in its order");
        // After a draw the field is the platform's own, and a letter is typed there once.
        let _ = frames_of(window, cx);
        window.press("Z", cx);
        assert_eq!(view.read(cx).draft(cx), format!("{expect}Z"));
    })
    .unwrap();
}
