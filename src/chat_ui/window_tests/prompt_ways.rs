//! What a scripted run can read of the keys between messages (`prompt_walk::say_the_ways`): `chat-prompt-next` is the row of the message that `⌘↓` goes to, where that
//! row is in sight, `chat-prompt-prev` the same for `⌘↑`, and a key that has nowhere to go (the end of the Thread has nothing after it) has no box.

use super::follow_and_line::drawn;
use super::prompt_keyboard::short_turns;
use super::prompt_walk::{landed, messages, walk};
use super::*;
use crate::chat_ui::Toward;

/// The item whose row was drawn from this height, as the last frame drew the rows (a row with no height, the line that ends a turn, is no answer to it).
fn row_from(cx: &mut TestAppContext, view: &Entity<ChatView>, top: f32) -> Option<usize> {
    cx.update(|cx| view.read(cx).spans.borrow().rows().iter().find(|row| row.2 - row.1 > 1.0 && (row.1 - top).abs() <= 1.0).map(|row| row.0))
}

#[gpui_kit::test]
fn the_probes_name_the_row_that_each_key_goes_to_when_it_is_in_sight(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, short_turns(14));
    let rest = drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    assert_eq!(ours.len(), 14);
    // At the end of the Thread there is nothing after the place that is read, so `⌘↓` goes nowhere and has no box.
    assert!(!rest.contains_key("chat-prompt-next"), "the end of the Thread has nothing after it: {:?}", rest.keys().filter(|name| name.starts_with("chat-prompt")).collect::<Vec<_>>());

    // Up three messages: the place that is read is a message that was gone to, the one after it is a turn under it, in sight, and the one before it is at most a
    // sliver over the top.
    for _ in 0..3 {
        walk(cx, handle, &view, Toward::Previous);
    }
    let at = landed(cx, &view);
    assert_eq!(at.len(), 1, "one message stands at the place that was gone to: {at:?}");
    let place = ours.iter().position(|&message| message == at[0]).expect("it is a message of the person");
    assert!(place >= 1 && place + 2 < ours.len(), "the walk left room on both sides of it: {place} of {}", ours.len());
    let boxes = drawn(cx, handle, &view);
    let next = boxes.get("chat-prompt-next").copied().expect("the message after it is in sight, and `⌘↓` goes to it");
    let list = boxes.get("chat-transcript").copied().expect("the list is drawn");
    assert!(next.1 > list.1 && next.1 < list.1 + list.3, "the box is in the list: {next:?} of {list:?}");
    let target = row_from(cx, &view, next.1).expect("the box is the top of a row that was drawn");
    assert_eq!(target, ours[place + 1], "it is the row of the message that comes after the one that was gone to");
    if let Some(prev) = boxes.get("chat-prompt-prev") {
        assert_eq!(row_from(cx, &view, prev.1), Some(ours[place - 1]), "a box for `⌘↑` is the row of the message before");
    }

    // The key goes where the box said.
    walk(cx, handle, &view, Toward::Next);
    assert_eq!(landed(cx, &view), vec![target], "`⌘↓` landed the message that the box named");
}
