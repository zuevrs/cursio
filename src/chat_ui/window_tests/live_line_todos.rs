//! The live line says `Updating todos` while the agent updates its list of to-dos, as Cursor's line does (b2312, his A965b): the call has no row and no item (`ChatLog::hushes`),
//! so the line used to say `Planning next moves` all the while. The data of the words is in `tests/todo_line.rs`.

use super::follow_and_line::began;
use super::live_line::at_send;
use super::thought_line::{Drawn, at_rest, ended, tell};
use super::*;
use crate::widgets;
use std::time::Duration;

/// The boxes of a frame drawn `ms` of the clock after the last, with nothing left in them from an earlier frame.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

/// The name that says what the line says, if there is a line.
fn says(boxes: &Drawn) -> Option<&str> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-live-says-"))
}

/// The names that begin with `prefix`, for a failure to say what stood.
fn named(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// A second and a half of frames, so that the words that a change waits for (`HOLD`) are taken and the old verb has gone out. MENDED to the new fact of b2491 (his A987a, Cursor's
/// `minHoldMs`): the words that stand stay 1200 ms, then the next roll in over 300, where it was a second of frames for a hold of 300.
fn settled(window: &mut Window, cx: &mut App) -> Drawn {
    let mut last = frames_of(window, cx);
    for _ in 0..15 {
        last = at(window, cx, 100);
    }
    last
}

#[gpui_kit::test]
fn the_line_says_updating_todos_while_the_call_that_updates_the_list_goes_on_and_goes_back_after_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send());
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let first = at(window, cx, 0);
        assert_eq!(says(&first), Some("planning-next-moves"), "nothing has come since the message: {:?}", named(&first, "chat-live"));
        // The call that updates the list begins. The log keeps it out of the items and no row is drawn for it: the line is what says it.
        tell(window, cx, &terminal, &view, vec![began("t1", "Update todos", "other")]);
        let going = settled(window, cx);
        assert_eq!(says(&going), Some("updating-todos"), "the line says it while the call goes on: {:?}", named(&going, "chat-"));
        assert!(named(&going, "chat-tool-").is_empty(), "and no row was made of the call: {:?}", named(&going, "chat-tool-"));
        // It ends: the line goes back to the words that the turn has between its calls.
        tell(window, cx, &terminal, &view, vec![ended("t1", "Update todos")]);
        let after = settled(window, cx);
        assert_eq!(says(&after), Some("planning-next-moves"), "{:?}", named(&after, "chat-live"));
    })
    .unwrap();
}
