//! The keys that format the words of the field (italic, underline, strike, the two lists): they run while the keyboard is in the field, write their marks round the
//! selected words as ONE step of undo, and leave the words that were marked selected, so that the same key takes the marks off again. A key does nothing where the
//! words are inside a block of code, and it is never typed into the field.

use super::*;
use gpui_kit::component::input::Undo;
use std::ops::Range;

/// A window of the app's own keys with `text` in the field, `selected` of it selected and the keyboard in the field, drawn.
pub(super) fn field_with(cx: &mut TestAppContext, text: &str, selected: Range<usize>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        say(&view, text, selected, window, cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// Puts `text` in the field of an open window with `selected` of it selected, and draws it.
pub(super) fn say(view: &Entity<ChatView>, text: &str, selected: Range<usize>, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.set_selected_range(selected, cx);
        })
    });
    let _ = frames_of(window, cx);
}

/// Selects `range` of what is in the field.
pub(super) fn select(view: &Entity<ChatView>, range: Range<usize>, cx: &mut App) {
    view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_selected_range(range, cx)));
}

/// The words that are selected in the field now.
pub(super) fn selected_words(view: &Entity<ChatView>, cx: &App) -> String {
    let field = view.read(cx).composer.read(cx);
    let text = field.value().to_string();
    text[field.selected_range()].to_string()
}

/// The words of the field now.
pub(super) fn words(view: &Entity<ChatView>, cx: &TestAppContext) -> String {
    view.read_with(cx, |view, cx| view.draft(cx))
}

/// A key as the window hears it, in an update of its own.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    cx.update_window(handle, |_, window, cx| window.press(key, cx)).unwrap();
}

/// The key that takes the last step of the field back. A window hears a dispatched action only after the update that dispatched it ends (it is deferred), so what
/// the action did is read in the next update, never in the same one.
pub(super) fn undo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.dispatch_action(handle, Undo);
}

#[gpui_kit::test]
fn the_keys_of_italic_underline_and_strike_mark_the_selected_words_and_the_same_key_takes_the_mark_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        for (key, marked) in [("cmd-i", "one *two* three"), ("cmd-u", "one <u>two</u> three"), ("cmd-shift-x", "one ~~two~~ three")] {
            say(&view, "one two three", 4..7, window, cx);
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), marked, "{key} marks the words");
            assert_eq!(selected_words(&view, cx), "two", "{key} leaves the words that it marked selected");
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), "one two three", "{key} again takes the mark off");
            assert_eq!(selected_words(&view, cx), "two", "{key} again leaves the words selected");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_keys_of_the_lists_write_the_lead_of_the_line_and_one_undo_takes_a_key_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    press(cx, handle, "cmd-shift-8");
    assert_eq!(words(&view, cx), "- one two three", "a bulleted list");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one two three", "one undo takes the whole key back");
    // A Mac says Shift, Command and 7 as the sign that Shift makes, with no Shift held (`cmd-&`): it is the same key.
    press(cx, handle, "cmd-&");
    assert_eq!(words(&view, cx), "1. one two three", "an ordered list, by the key as the keyboard sends it");
}

#[gpui_kit::test]
fn two_keys_are_two_steps_of_undo_and_no_key_is_typed_into_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    press(cx, handle, "cmd-i");
    press(cx, handle, "cmd-shift-8");
    assert_eq!(words(&view, cx), "- one *two* three");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one *two* three", "the first undo takes the list back and keeps the mark");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one two three", "the second takes the mark back");
}

#[gpui_kit::test]
fn a_key_of_formatting_does_nothing_inside_a_block_of_code(cx: &mut TestAppContext) {
    let text = "say\n```\nlet code = 1;\n```\n";
    let at = text.find("code").unwrap();
    let (_guard, handle, view) = field_with(cx, text, at..at + 4);
    cx.update_window(handle, |_, window, cx| {
        for key in ["cmd-i", "cmd-u", "cmd-shift-x", "cmd-shift-8", "cmd-shift-7"] {
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), text, "{key} leaves the block of code as it is");
        }
        assert_eq!(selected_words(&view, cx), "code", "and the selection is where it was");
    })
    .unwrap();
}
