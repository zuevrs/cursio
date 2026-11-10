//! The way back to the end of a Thread that was read from above (`prompt_walk.rs`, the pill `chat-latest`): the pill is there while the list is above its end, the
//! keys between messages go to the end after the last message, and then the pill is gone.

use super::follow_and_line::drawn;
use super::prompt_walk::{landed, long_turns, messages, moment, walk};
use super::*;
use crate::chat_ui::Toward;

#[gpui_kit::test]
fn a_thread_that_is_read_from_above_has_its_way_back_in_the_pill_and_in_the_last_forward_key(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(12));
    let rest = drawn(cx, handle, &view);
    assert!(!rest.contains_key("chat-latest"), "a Thread that follows its end offers no way back to it");
    let ours = messages(cx, &view);
    assert_eq!(ours.len(), 12);

    // Three keys up: the pill is the way back, and the message that was gone to is at its place. The pill eases in over a moment of the clock.
    for _ in 0..3 {
        walk(cx, handle, &view, Toward::Previous);
    }
    assert_eq!(landed(cx, &view), vec![ours[9]]);
    assert!(moment(cx, handle, &view, 400).contains_key("chat-latest"), "read from above, the Thread has its pill");

    // Forward: the two messages after it, the last of them, and then the end, where the list follows again and there is no pill.
    for expected in [ours[10], ours[11]] {
        walk(cx, handle, &view, Toward::Next);
        assert_eq!(landed(cx, &view), vec![expected]);
    }
    assert!(moment(cx, handle, &view, 400).contains_key("chat-latest"), "at the last message the end is still below it, and the pill stays");
    walk(cx, handle, &view, Toward::Next);
    let end = moment(cx, handle, &view, 400);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "the last forward key takes the list to its end");
    assert!(!end.contains_key("chat-latest"), "and there the way back is not offered");
}
