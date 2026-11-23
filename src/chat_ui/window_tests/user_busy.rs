//! The message of his whose turn runs has a spinner in its corner while the pointer is not on it, and Stop where the pointer is (b3262; Cursor's `generating-spinner`, which gives way to its `stop-button`
//! under the pointer): the spinner and the button stand in one place and trade it, and no other message has either, nor has the one that waits behind the turn. What is read is the opacity that the
//! window recorded for each (`probe::drawn_of`), with both clocks that the window lives by stepped by hand. No agent runs: the Thread is told by hand.

use super::edit_and_revert::click_named;
use super::glyph_field::pass as step;
use super::message_time::{at, boxes, middle, move_to, said, settle, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use std::time::Duration;

/// How clear the object of this name was drawn in the last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn")).4
}

/// Whether the object of this name is drawn at `level`, to what the eye cannot tell.
fn is(name: &str, level: f32) -> bool {
    (clear(name) - level).abs() < 1e-3
}

/// Time goes by on both clocks, and the Thread is drawn again at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    step(cx, Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// The names of what is drawn that begin with `prefix`.
fn drawn(found: &super::message_time::Boxes, prefix: &str) -> Vec<String> {
    found.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

#[gpui_kit::test]
fn the_message_whose_turn_runs_has_a_spinner_that_gives_way_to_stop_under_the_pointer_and_no_other_message_has_either(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let end = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    // Two turns are over (the items 0 to 5); the third, begun by the item 6, runs, and a message waits behind it (the item 7).
    let told = vec![
        user("fix the build"),
        said("It is fixed."),
        end(),
        user("and the tests"),
        said("They pass."),
        end(),
        user("now the docs"),
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::User { text: "and then the rest".into(), queued: true, files: Vec::new() },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    size_to(cx, handle, 860.0, 900.0);
    later(cx, handle, &view, 300);
    let found = boxes(cx, handle);
    assert_eq!(drawn(&found, "msg-busy-"), ["msg-busy-6"], "only the message whose turn runs has the spinner: {:?}", drawn(&found, "msg-"));
    assert_eq!(drawn(&found, "msg-stop-"), ["msg-stop-6"], "and only it has Stop: {:?}", drawn(&found, "msg-"));
    let (busy, stop) = (at(&found, "msg-busy-6"), at(&found, "msg-stop-6"));
    assert!((busy.0 + busy.2 / 2.0 - (stop.0 + stop.2 / 2.0)).abs() < 1.5 && (busy.1 + busy.3 / 2.0 - (stop.1 + stop.3 / 2.0)).abs() < 1.5, "the two stand in one place: {busy:?} and {stop:?}");

    // At rest the spinner is there and Stop is not.
    assert!(is("msg-busy-6", 1.0) && is("msg-stop-6", 0.0), "the spinner stands where the pointer is not: {} and {}", clear("msg-busy-6"), clear("msg-stop-6"));
    // The pointer on the message: the spinner is gone and Stop is whole.
    let (x, y) = middle(at(&found, "msg-box-6"));
    move_to(cx, handle, x, y);
    later(cx, handle, &view, 200);
    assert!(is("msg-busy-6", 0.0) && is("msg-stop-6", 1.0), "under the pointer Stop takes the place: {} and {}", clear("msg-busy-6"), clear("msg-stop-6"));
    // A press on it asks the agent to stop, once.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "msg-stop-6")).unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).stops_pressed()), 1, "a press on Stop is a stop");

    // The turn ends: the message has neither, and the spinner is not left behind.
    move_to(cx, handle, 2.0, 2.0);
    tell(cx, handle, &terminal, &view, vec![said("The docs are done."), end()]);
    later(cx, handle, &view, 300);
    let after = boxes(cx, handle);
    assert!(drawn(&after, "msg-busy-").is_empty() && drawn(&after, "msg-stop-").is_empty(), "no turn runs, so no message has either: {:?}", drawn(&after, "msg-"));
}
