//! Keys that have no use in the field of a Thread, a press that is more than one, and the keys that take a word where spaces lead to it, put through the window's own key and mouse path:
//! a Tab is pressed as the system gives it, with the tab that it would type (`key_char`), so that a key that nothing took would write a tab into the words; Copy and Cut where nothing is
//! selected take nothing and leave the clipboard alone; a double press selects the word under it and a triple press the line.

use super::*;
use crate::chat_ui::window_tests::format_keys::{field_with, press, say, select, selected_words, words};
use crate::testkit::{chords, steps};
use gpui_kit::{ClipboardItem, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, point, px};

/// The key that takes a word behind the caret and the one that takes a word in front of it: the Option key on a Mac and the Control key where the system has none.
const WORD_BACK: &str = if cfg!(target_os = "macos") { "alt-backspace" } else { "ctrl-backspace" };
const WORD_FORWARD: &str = if cfg!(target_os = "macos") { "alt-delete" } else { "ctrl-delete" };

/// A key as a Mac delivers it: Tab brings the tab that it would type, and a key that nothing takes is written as text.
fn real_tab(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(Keystroke { modifiers: Modifiers::none(), key: "tab".into(), key_char: Some("\t".into()) }, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_tab_with_its_tab_writes_none_into_the_field_of_a_thread_and_takes_nothing_that_is_selected(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two", 4..7);
    real_tab(cx, handle);
    assert_eq!(words(&view, cx), "one two", "the selected word was not replaced by a tab");
    // The keyboard has gone on or not, but a tab is written nowhere that the field could have it: not at the caret of a field that was left, and not into the field that has the keyboard back.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    cx.update(|cx| select(&view, 7..7, cx));
    real_tab(cx, handle);
    assert!(!words(&view, cx).contains('\t'), "{:?}", words(&view, cx));
}

#[gpui_kit::test]
fn copy_and_cut_with_nothing_selected_take_nothing_from_the_field_of_a_thread_and_leave_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two", 3..3);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("before".to_string())));
    for key in [chords::secondary("c"), chords::secondary("x")] {
        steps::press_keys(cx, handle, &key);
        assert_eq!(steps::clipboard(cx).as_deref(), Some("before"), "{key} with nothing selected took nothing");
        assert_eq!(words(&view, cx), "one two", "and left the words as they were");
    }
    // With something selected, the cut takes it out of the field and puts it on the clipboard.
    cx.update(|cx| select(&view, 4..7, cx));
    steps::press_keys(cx, handle, &chords::secondary("x"));
    assert_eq!(steps::clipboard(cx).as_deref(), Some("two"));
    assert_eq!(words(&view, cx), "one ");
}

#[gpui_kit::test]
fn the_keys_that_take_a_word_take_the_spaces_that_lead_to_it_and_stop_at_the_edge_of_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two   ", 10..10);
    press(cx, handle, WORD_BACK);
    assert_eq!(words(&view, cx), "one ", "the word and the spaces behind it");
    press(cx, handle, WORD_BACK);
    assert_eq!(words(&view, cx), "", "and the next word, with nothing left over");
    press(cx, handle, WORD_BACK);
    assert_eq!(words(&view, cx), "", "at the start there is nothing more to take");
    cx.update_window(handle, |_, window, cx| say(&view, "   one two", 0..0, window, cx)).expect("the window is open");
    press(cx, handle, WORD_FORWARD);
    assert_eq!(words(&view, cx), " two", "the spaces that lead to the first word and the word");
    press(cx, handle, WORD_FORWARD);
    assert_eq!(words(&view, cx), "", "and the next, with its space");
    press(cx, handle, WORD_FORWARD);
    assert_eq!(words(&view, cx), "", "at the end there is nothing more to take");
}

/// A press of the left button at a place, as many times as `count` says (the second of two is a double press), each with its let-go, and a frame.
fn press_times(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32), count: usize) {
    cx.update_window(handle, |_, window, cx| {
        let position = point(px(at.0), px(at.1));
        for click_count in 1..=count {
            window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count, first_mouse: false }), cx);
            window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count }), cx);
        }
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_double_press_in_the_field_of_a_thread_selects_the_word_under_it_and_a_triple_press_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "wonderfully unbelievable words\nsecond line of text", 3..3);
    // Where the caret stands, three letters into the first word, is where the presses are made.
    let (caret, line) = cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        view.read(cx).composer.read(cx).cursor_layout().expect("the field was drawn with its caret")
    })
    .expect("the window is open");
    let at = (f32::from(caret.origin.x) + 2.0, f32::from(caret.origin.y) + f32::from(line) / 2.0);
    press_times(cx, handle, at, 2);
    assert_eq!(cx.update(|cx| selected_words(&view, cx)), "wonderfully", "a double press took the word under it");
    press_times(cx, handle, at, 3);
    assert_eq!(cx.update(|cx| selected_words(&view, cx)).trim_end_matches('\n'), "wonderfully unbelievable words", "a triple press took the line, and not the one under it");
}
