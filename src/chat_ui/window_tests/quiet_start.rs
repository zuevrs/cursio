//! The quiet start in a window (`build240`, his A709 and A710: «может тогда не показывать что они грузятся при открытии? только попапы когда проблема?», and his
//! answer after the study of ten apps: two seconds, which fix478 made six, his A998d: the starts of his own window take 3.6 to 4.7 s): for the first `live_line::START_AFTER` of a start nothing says that the agent is on its way (no line under the
//! last row, no pill over the field, no line in the empty room), the card of a session that loads comes after `quiet_start::LOADING_AFTER`, a quarter of a second,
//! and the field takes words at once; a start that failed says so at once, with its card; and after the quiet the signs are there as they were. The seconds are
//! counted from the beginning of the start and not from the first frame that draws it, so a tab that was not in front has no second wait.
//! Every other test of the window runs with the card's quiet off (`quiet_start::kept` is false in a test), so what the card says stays pinned by them;
//! this file turns it on and moves the window's motion clock. No agent runs: the Thread is told by hand.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::Event;
use crate::chat_ui::live_line::START_AFTER;
use crate::quiet_start::{self, LOADING_AFTER};
use std::time::Duration;

const WHO: &str = "Claude Code";

fn hello(ready: bool, session: Option<&str>) -> Event {
    Event::Hello { who: WHO.into(), cwd: "/w".into(), ready, session: session.map(str::to_string) }
}

/// A Thread with one row whose agent is not up.
fn with_a_row() -> Vec<Event> {
    vec![Event::Reset, hello(false, None), Event::User { text: "an earlier question".into(), queued: false, files: Vec::new() }]
}

/// A Thread that is new: nothing said, and its agent not up.
fn empty() -> Vec<Event> {
    vec![Event::Reset, hello(false, None)]
}

/// A Thread that was asked to go back to a session, whose agent is not up.
fn to_a_session() -> Vec<Event> {
    vec![Event::Reset, hello(false, Some("old-1"))]
}

/// The window drawn a few frames at `width` by `height`, at the time that it is, and the boxes that are named in the last of them.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// Time goes by on the window's motion clock, which the quiet reads.
fn pass(ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
}

/// The signs of a start that a frame drew: the line under the rows, the pill, the room's line and the card of a session that loads.
fn signs(boxes: &Boxes) -> Vec<&str> {
    boxes
        .keys()
        .map(String::as_str)
        .filter(|name| name.starts_with("chat-live") || name.starts_with("chat-edge") || name.starts_with("chat-starting") || name.starts_with("chat-state-loading"))
        .collect()
}

#[gpui_kit::test]
fn the_line_under_the_last_row_is_not_there_for_the_quiet_and_comes_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_a_row());
    // Mended by fix478 (his A998d): the quiet is six seconds, so 1.9 s, where the quiet of two seconds ended, says nothing too, and so do 4.5 s (where the starts of
    // his window end) and 5.9 s.
    for (ms, what) in [
        (0, "at the first frame"),
        (500, "half a second in"),
        (1_000, "a second and a half in"),
        (400, "at 1.9 seconds"),
        (2_600, "at 4.5 seconds"),
        (1_400, "at 5.9 seconds"),
    ] {
        pass(ms);
        let boxes = drawn(cx, handle, &view, 860.0, 900.0);
        assert!(signs(&boxes).is_empty(), "{what}: a start that is young says nothing: {:?}", signs(&boxes));
        assert!(boxes.contains_key("chat-field"), "{what}: the field is there to take words");
    }
    // The quiet is over (6.1 s), and the line comes at that frame, with no second wait of 300 ms after it.
    pass(200);
    let _ = drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "after the quiet the start says it goes on: {:?}", signs(&boxes));
}

#[gpui_kit::test]
fn the_quiet_is_counted_from_the_start_and_not_from_the_first_frame_of_a_tab_that_was_behind(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_a_row());
    // Nothing drew the Thread for seven seconds (fix478: it was five, which the quiet is longer than now), and its agent has not come up: it has been starting for
    // seven seconds, not for none.
    pass(7_000);
    let _ = drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-live-line"), "a start that is seven seconds old says so in its first frames: {:?}", signs(&boxes));
}

#[gpui_kit::test]
fn the_room_of_an_empty_thread_and_the_pill_say_nothing_for_the_quiet(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, empty());
    pass(500);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(signs(&boxes).is_empty(), "a new Thread whose agent is on its way shows only its field: {:?}", signs(&boxes));
    assert!(boxes.contains_key("chat-field"), "and the field takes words at once");
    pass(START_AFTER.as_millis() as u64);
    let _ = drawn(cx, handle, &view, 860.0, 900.0);
    pass(400);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!signs(&boxes).is_empty(), "after the quiet the start is said again, as before: {:?}", signs(&boxes));
}

#[gpui_kit::test]
fn the_wait_for_a_session_is_not_a_card_for_a_quarter_of_a_second_and_is_one_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = quiet_start::on_for_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, to_a_session());
    pass(LOADING_AFTER.as_millis() as u64 / 2);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!boxes.contains_key("chat-state-loading"), "no card of a session that loads in the first quarter of a second: {:?}", signs(&boxes));
    assert!(boxes.contains_key("chat-field"), "the field is there");
    pass(LOADING_AFTER.as_millis() as u64);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-state-loading"), "after the quiet the card is there, as before: {:?}", signs(&boxes));
}

#[gpui_kit::test]
fn a_start_that_failed_in_its_first_moments_is_told_at_once_with_its_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = quiet_start::on_for_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, to_a_session());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true }, Event::Over], cx);
            cx.notify();
        });
    });
    pass(100);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-state-retry"), "a problem is not kept back by the quiet: the card and Try again are there at 0.1 s");
}

#[gpui_kit::test]
fn an_agent_that_is_up_in_the_quiet_leaves_nothing_to_take_back(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _quiet = quiet_start::on_for_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_a_row());
    pass(1_000);
    assert!(signs(&drawn(cx, handle, &view, 860.0, 900.0)).is_empty());
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello(true, Some("s-1"))], cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
    pass(START_AFTER.as_millis() as u64 * 2);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(signs(&boxes).is_empty(), "an agent that came up in time has no start to say, however late the frame: {:?}", signs(&boxes));
}
