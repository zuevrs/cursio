//! The click that only brings the window to the front (b1850, B7) in a Thread: the system says it is such a click (`MouseDownEvent::first_mouse`), and the field takes the keyboard from it and nothing
//! more. The words that were selected in the field stay selected, and no caret is put where the pointer came down; the same click when the window was awake does put it there, so the test can tell
//! the two apart.

use super::format_keys::{field_with, selected_words};
use super::*;

/// The left button goes down and comes up at `position`; `first` says that the press is the one that brought the window to the front.
fn click(window: &mut Window, cx: &mut App, position: gpui_kit::Point<gpui_kit::Pixels>, first: bool) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: first }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn the_click_that_wakes_the_window_leaves_the_words_selected_in_the_field_and_the_same_click_of_a_window_that_was_awake_puts_the_caret_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        let place = view.read(cx).composer.read(cx).range_to_bounds(&(8..13)).expect("the field has drawn its words");
        let at = gpui_kit::point(place.origin.x + place.size.width / 2.0, place.origin.y + place.size.height / 2.0);

        click(window, cx, at, true);
        assert_eq!(selected_words(&view, cx), "two", "the click that only woke the window left the words selected");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is the field's");

        click(window, cx, at, false);
        assert_eq!(selected_words(&view, cx), "", "the same click of a window that was awake puts the caret where it came down, and the selection is gone");
    })
    .unwrap();
}
