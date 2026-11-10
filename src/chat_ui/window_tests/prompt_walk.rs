//! The keys between the person's messages in a Thread that is drawn (`prompt_walk.rs`): `⌘↑` takes the list to the message that is above the place read, one
//! message at a time to the first, `⌘↓` takes it down again, and the one after the last takes it to the end. The list goes there on a short glide and lands the
//! message where `reveal` puts a row; the time is the window's motion clock, moved by the test, so the numbers are the same in every run.

use super::follow_and_line::{Boxes, drawn, pass};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::Toward;
use crate::chat_ui::history_rail::SLACK;
use std::time::Duration;

/// `count` turns, each a message and an answer of about two screens of a pane that is 560 points high.
pub(super) fn long_turns(count: usize) -> Vec<Event> {
    (0..count)
        .flat_map(|n| {
            [
                Event::User { text: format!("message {n}"), queued: false, files: Vec::new() },
                Event::Started,
                Event::Said { text: format!("Answer {n}\n\n{}", "A line of the answer, which goes on a little.\n\n".repeat(24)), fresh: true },
                Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            ]
        })
        .collect()
}

/// A key between messages, and the frames that follow it until the glide is over and the list has landed.
pub(super) fn walk(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, way: Toward) {
    view.update(cx, |view, cx| view.walk_prompts(way, cx));
    for _ in 0..4 {
        pass(70);
        drawn(cx, handle, view);
    }
}

/// `ms` of both clocks, the window's and the executor's (the pill that is the way back to the end eases in and out on the second), and the frames after them.
pub(super) fn moment(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) -> Boxes {
    cx.executor().advance_clock(Duration::from_millis(ms));
    pass(ms);
    drawn(cx, handle, view)
}

/// The messages that stand at the place where a message that is gone to stands, as the last frame drew them (each is the item).
pub(super) fn landed(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<usize> {
    cx.update(|cx| {
        let chat = view.read(cx);
        let landing = chat.spans.borrow().top() + S4;
        let rows = chat.spans.borrow().rows().to_vec();
        chat.prompts(cx)
            .all()
            .iter()
            .filter(|prompt| rows.iter().any(|&(item, top, _)| item == prompt.item && (top - landing).abs() <= SLACK))
            .map(|prompt| prompt.item)
            .collect()
    })
}

pub(super) fn messages(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<usize> {
    cx.update(|cx| view.read(cx).prompts(cx).all().iter().map(|prompt| prompt.item).collect())
}

#[gpui_kit::test]
fn the_keys_walk_back_one_message_at_a_time_and_forward_again_and_the_last_forward_is_the_end(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, long_turns(8));
    drawn(cx, handle, &view);
    let ours = messages(cx, &view);
    assert_eq!(ours.len(), 8, "a message for each of the eight turns: {ours:?}");
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "a Thread that opens is at its end");

    // Back, from the end: the last message is over the top (its answer is two screens), then each one before it, to the first.
    for expected in ours.iter().rev() {
        walk(cx, handle, &view, Toward::Previous);
        assert_eq!(landed(cx, &view), vec![*expected], "back lands the message {expected}");
    }
    // The first has nothing before it: the key does nothing there.
    walk(cx, handle, &view, Toward::Previous);
    assert_eq!(landed(cx, &view), vec![ours[0]], "the first message stays where it is");

    // Forward again, one by one to the last.
    for expected in &ours[1..] {
        walk(cx, handle, &view, Toward::Next);
        assert_eq!(landed(cx, &view), vec![*expected], "forward lands the message {expected}");
    }
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the last message is not the end: its answer is under it");
    // After the last message there is the end of the Thread, and the list follows it again.
    walk(cx, handle, &view, Toward::Next);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()), "the last forward goes to the end and the list follows it");
    // And at the end there is nothing further down.
    walk(cx, handle, &view, Toward::Next);
    assert!(cx.update(|cx| view.read(cx).list.read(cx).is_following_tail()));
}
