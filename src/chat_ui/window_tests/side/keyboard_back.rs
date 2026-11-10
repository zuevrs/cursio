//! The keyboard goes back to the Thread's field when the side's card is let go of (`build229_switch_random_walks`, found by the random walks: send, Ask on the
//! side and Escape, send: the second message was typed and Return did nothing). The card takes the keyboard into its field when it opens, and the Thread's
//! `Escape` is the card's own, so the card closed with the keyboard still in it: the card was dropped, the window had no focused element, and the next Return
//! reached nothing until a person clicked the field. The Thread's field takes the keyboard back at the end of the side, whether Escape or the close button ended it.

use super::*;

fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn the_field_of_the_thread_has_the_keyboard_again_when_the_side_ends_on_escape(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, hello("s2"));
    drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!has_the_keyboard(cx, handle, &view), "while the card is open the keyboard is in its field");
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the side ended");
    assert!(has_the_keyboard(cx, handle, &view), "and the field of the Thread has the keyboard, so that the next Return is its own");
}
