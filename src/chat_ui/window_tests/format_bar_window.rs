//! The bar over the selected words of the field: it comes with a selection and goes with it, a button runs its command as ONE step of undo and leaves the keyboard in the
//! field, Escape sends it away from those very words, Alt and F10 put the keyboard on it, and it is not drawn over words that have no marks (blank ones, or ones inside a
//! block of code).

use super::edit_and_revert::click_named;
use super::format_keys::{field_with, say, select, selected_words, undo, words};
use super::*;
use crate::chat_ui::format_bar::Action;

/// The boxes that the window has drawn now, and the bar's among them if it is drawn.
fn bar_of(window: &mut Window, cx: &mut App) -> Option<(f32, f32, f32, f32)> {
    frames_of(window, cx).get("chat-format-bar").copied()
}

/// Where the keyboard is, as the window names its stops.
fn stop_of(window: &Window) -> Option<String> {
    crate::controls::stop_here(window)
}

#[gpui_kit::test]
fn selecting_words_of_the_field_brings_the_bar_over_them_and_a_caret_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        let bar = boxes.get("chat-format-bar").copied().unwrap_or_else(|| panic!("the bar is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
        for action in Action::ALL {
            assert!(boxes.contains_key(action.id()), "{action:?} has its button: {:?}", boxes.keys().filter(|name| name.starts_with("chat-format-")).collect::<Vec<_>>());
        }
        // It stands over the words that are selected, and inside the window.
        let words = view.read(cx).composer.read(cx).range_to_bounds(&(4..7)).expect("the field has drawn its words");
        let top = f32::from(words.origin.y).min(f32::from(words.origin.y + words.size.height));
        assert!(bar.1 + bar.3 <= top + 0.5, "the foot of the bar is over the words: bar {bar:?}, words {words:?}");
        assert!(bar.0 >= 0.0 && bar.0 + bar.2 <= 860.0, "and it is inside the window: {bar:?}");
        select(&view, 7..7, cx);
        let boxes = frames_of(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-format-")), "a caret has no bar: {:?}", boxes.keys().filter(|name| name.starts_with("chat-format-")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_button_runs_its_command_once_with_one_step_of_undo_and_the_keyboard_stays_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-format-bold");
        assert_eq!(view.read(cx).draft(cx), "one **two** three");
        assert_eq!(selected_words(&view, cx), "two", "the words that were marked are still selected");
        assert!(view.read(cx).focus.is_focused(window), "the keyboard is where the press found it, in the field");
        assert!(bar_of(window, cx).is_some(), "and the bar is still over the words");
        click_named(window, cx, "chat-format-bullet");
        assert_eq!(view.read(cx).draft(cx), "- one **two** three");
    })
    .unwrap();
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one **two** three", "one undo takes back one press");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one two three");
    cx.update_window(handle, |_, window, cx| {
        // The same button again takes the mark off.
        click_named(window, cx, "chat-format-italic");
        assert_eq!(view.read(cx).draft(cx), "one *two* three");
        click_named(window, cx, "chat-format-italic");
        assert_eq!(view.read(cx).draft(cx), "one two three", "a mark that is put on and put on again is off");
    })
    .unwrap();
}

/// A press on the control that a script knows by `name`, the way a hand makes it: the window is drawn between the press and the let-go, which is where a bar that took
/// itself away at the press would lose the click.
fn press_slowly(window: &mut Window, cx: &mut App, name: &str) {
    let _ = frames_of(window, cx);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    let _ = frames_of(window, cx);
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn a_press_that_is_drawn_between_its_two_halves_still_runs_the_command_and_the_bar_does_not_leave_at_the_press(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        press_slowly(window, cx, "chat-format-bold");
        assert_eq!(view.read(cx).draft(cx), "one **two** three", "the press that was drawn between its halves is the button's");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is the field's");
        assert!(bar_of(window, cx).is_some(), "the bar is over the words that are still selected");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_link_button_puts_the_copied_address_on_the_words_and_takes_the_link_away_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("https://example.com/docs".to_string()));
        click_named(window, cx, "chat-format-link");
        assert_eq!(view.read(cx).draft(cx), "see [docs](https://example.com/docs) now");
        assert_eq!(selected_words(&view, cx), "docs", "the words of the link stay selected");
        // The words are in a link now: the same button takes it away.
        click_named(window, cx, "chat-format-link");
        assert_eq!(view.read(cx).draft(cx), "see docs now");
    })
    .unwrap();
}

// Mended to the new fact by b3279: with no address copied the button wrote `[docs]()` with the caret in the parentheses; it now opens the box of a link and writes nothing
// until an address is applied (`window_tests/link_editor.rs` has the box itself). A pin of what is written, not of a look.
#[gpui_kit::test]
fn the_link_button_opens_the_box_for_the_address_when_what_was_copied_is_no_address(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "see docs now", 4..8);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("just some words".to_string()));
        click_named(window, cx, "chat-format-link");
        assert_eq!(view.read(cx).draft(cx), "see docs now", "nothing is written until the address is applied");
        assert_eq!(view.read(cx).link_box(cx).as_deref(), Some(""), "the box of a link is open, with its line empty");
    })
    .unwrap();
}

#[gpui_kit::test]
fn escape_sends_the_bar_away_from_the_words_and_other_words_bring_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        assert!(bar_of(window, cx).is_some());
        window.press("escape", cx);
        assert!(bar_of(window, cx).is_none(), "Escape sends the bar away");
        assert_eq!(view.read(cx).draft(cx), "one two three", "and writes nothing in the field");
        select(&view, 8..13, cx);
        assert!(bar_of(window, cx).is_some(), "other words have their bar");
        // The same words selected again, after a caret, have it too.
        window.press("escape", cx);
        assert!(bar_of(window, cx).is_none());
        select(&view, 9..9, cx);
        let _ = frames_of(window, cx);
        select(&view, 8..13, cx);
        assert!(bar_of(window, cx).is_some(), "the words that Escape sent it from are other words once the caret has been between");
    })
    .unwrap();
}

#[gpui_kit::test]
fn alt_and_f10_put_the_keyboard_on_the_bar_and_the_arrows_walk_its_buttons_and_escape_gives_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        window.press("alt-f10", cx);
        let _ = frames_of(window, cx);
        assert_eq!(stop_of(window).as_deref(), Some(Action::Bold.id()), "the first button has the keyboard");
        assert!(bar_of(window, cx).is_some(), "and the bar stays while the keyboard is on it");
        window.press("right", cx);
        assert_eq!(stop_of(window).as_deref(), Some(Action::Italic.id()));
        window.press("left", cx);
        window.press("left", cx);
        assert_eq!(stop_of(window).as_deref(), Some(Action::CodeBlock.id()), "the row of buttons turns round, as every row of choices does");
        window.press("escape", cx);
        assert!(view.read(cx).focus.is_focused(window), "Escape gives the keyboard back to the field");
        assert!(bar_of(window, cx).is_some(), "the bar is still over the words: it takes one more Escape to send it away");
        // Enter on a button runs it.
        window.press("alt-f10", cx);
        window.press("enter", cx);
        assert_eq!(view.read(cx).draft(cx), "one **two** three", "Enter on the first button makes the words bold");
    })
    .unwrap();
}

#[gpui_kit::test]
fn there_is_no_bar_over_blank_words_or_over_words_inside_a_block_of_code(cx: &mut TestAppContext) {
    let text = "a  b\n```\nlet code = 1;\n```\n";
    let (_guard, handle, view) = field_with(cx, text, 1..3);
    cx.update_window(handle, |_, window, cx| {
        assert!(bar_of(window, cx).is_none(), "two spaces are no words");
        let at = text.find("code").unwrap();
        select(&view, at..at + 4, cx);
        assert!(bar_of(window, cx).is_none(), "nor are the words of a block of code");
        select(&view, 0..1, cx);
        assert!(bar_of(window, cx).is_some(), "the first word has its bar");
        // A new text with words selected in it has a bar at once.
        say(&view, "plain words", 0..5, window, cx);
        assert!(bar_of(window, cx).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_bar_waits_while_the_pointer_is_down_in_the_field_and_comes_when_it_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        assert!(bar_of(window, cx).is_some());
        view.update(cx, |view, cx| view.format_press(true, cx));
        assert!(bar_of(window, cx).is_none(), "no bar over a selection that the pointer may still be dragging");
        view.update(cx, |view, cx| view.format_press(false, cx));
        assert!(bar_of(window, cx).is_some(), "and it is there once the pointer is let go");
    })
    .unwrap();
}
