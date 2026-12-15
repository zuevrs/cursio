//! The card that sticks to the top of the Thread is a way to the message it shows (`cursor::pinned_card`, `ChatView::go_to_message`): a press on it takes the list
//! to that message, with the glide and the landing of the keys between messages.

use super::edit_and_revert::click_named;
use super::follow_and_line::{drawn, pass};
use super::prompt_walk::{landed, long_turns, messages};
use super::*;

#[gpui_kit::test]
fn a_press_on_the_card_that_sticks_takes_the_list_to_the_message_it_shows(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    let boxes = drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    // At the end of the Thread the last answer is in sight and its message is over the top: the card of that message sticks, and no message stands at the place
    // that one is gone to.
    assert!(boxes.contains_key("chat-sticky-prompt"), "the last message sticks over its answer");
    assert!(landed(cx, &view).is_empty(), "no message is at the top: {:?}", landed(cx, &view));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-sticky-prompt")).unwrap();
    for _ in 0..4 {
        pass(70);
        drawn(cx, handle, &view);
    }
    drawn(cx, handle, &view);
    // Mended to the new fact: a message whose row begins at the top of the list is the one that sticks (Cursor's rule), so its card may stand over it where the card covers all that is
    // left of its row; the card is no longer gone because the message can be read where it stands. What is asked is that the press took the list to the message.
    assert_eq!(landed(cx, &view), vec![ours[7]], "the press took the list to the message that the card shows");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the list is no longer at its end: it stands at the message");
}

#[gpui_kit::test]
fn a_press_on_the_card_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key("chat-sticky-prompt"), "the last message sticks over its answer");
    // The keyboard is not in the field (it is on the Thread, or nowhere): the keys between messages are the Thread's then, and a press on the card must not take
    // them for the field, whose own keys would come next.
    cx.update_window(handle, |_, window, cx| {
        window.blur(cx);
        window.render_frame(cx);
        assert!(!view.read(cx).focus.is_focused(window), "the keyboard is not in the field before the press");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-sticky-prompt")).unwrap();
    for _ in 0..4 {
        pass(70);
        drawn(cx, handle, &view);
    }
    assert_eq!(landed(cx, &view), vec![messages(cx, &view)[7]], "the press went to the message");
    cx.update_window(handle, |_, window, cx| assert!(!view.read(cx).focus.is_focused(window), "and it left the keyboard where it was: not in the field")).unwrap();
}
