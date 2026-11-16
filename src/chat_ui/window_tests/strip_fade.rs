//! The buttons under an answer fade in over 100 ms when the pointer comes onto the message and out when it leaves (F14 of the study of the Thread's feel, b2021), where they
//! flashed in one frame. What is read is the opacity that the window recorded for the copy button (`probe::drawn_of`), with both clocks that the window lives by stepped
//! by hand: the motion clock, and the executor's, which the kit's value transitions read. The last answer of a turn that is over has its buttons for good, and a run that asks
//! for no motion has them there or not in the frame that the pointer comes or goes.

use super::mascot::{pass as step, without_motion};
use super::message_time::{at, boxes, middle, move_to, said, settle, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use std::time::Duration;

/// How clear the button of this name is drawn: the opacity that the window recorded for it in its last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn")).4
}

/// Whether the button of this name is drawn as clear (0.0) or as whole (1.0) as it can be, to what the eye cannot tell.
fn is(name: &str, level: f32) -> bool {
    (clear(name) - level).abs() < 1e-3
}

/// Time goes by on both clocks, and the Thread is drawn again at it.
fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ms: u64) {
    step(cx, Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// Two turns that are over: 0 and 3 the user, 1 and 4 the answers, 2 and 5 the ends. The strip of the answer at 4 stands for good, the one of the answer at 1 shows with the
/// pointer.
fn two_turns() -> Vec<Event> {
    let end = || Event::Done { how: How::Fine, words: "done".into(), secs: 1 };
    vec![user("fix the build"), said("It is fixed."), end(), user("and the tests"), said("They pass."), end()]
}

#[gpui_kit::test]
fn the_buttons_under_an_older_answer_fade_in_over_100_ms_with_the_pointer_and_out_when_it_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, two_turns());
    later(cx, handle, &view, 1_000);
    assert!(is("msg-copy-1", 0.0), "an older answer's buttons are clear while the pointer is elsewhere: {}", clear("msg-copy-1"));
    assert!(is("msg-copy-4", 1.0), "the last answer of a turn that is over has its buttons for good: {}", clear("msg-copy-4"));

    // The pointer comes onto the older answer: they come in over 100 ms, an ease-out (seven eighths of the way at the half).
    let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
    move_to(cx, handle, x, y);
    let begun = clear("msg-copy-1");
    assert!(begun < 0.05, "the pointer has just come: they are still clear, not whole in one frame: {begun}");
    later(cx, handle, &view, 50);
    let half = clear("msg-copy-1");
    assert!(half > 0.6 && half < 0.99, "50 ms in they are on their way, neither clear nor whole: {half}");
    later(cx, handle, &view, 60);
    assert!(is("msg-copy-1", 1.0), "110 ms in they are whole: {}", clear("msg-copy-1"));
    assert!(is("msg-copy-4", 1.0), "and the last answer's are as they were");

    // The pointer goes off the message: they go out over the same time.
    move_to(cx, handle, 4.0, 4.0);
    let left = clear("msg-copy-1");
    assert!(left > 0.95, "the pointer has just gone: they are still there, not gone in one frame: {left}");
    later(cx, handle, &view, 50);
    let fading = clear("msg-copy-1");
    assert!(fading > 0.01 && fading < 0.4, "50 ms in they are on their way out: {fading}");
    later(cx, handle, &view, 60);
    assert!(is("msg-copy-1", 0.0), "110 ms in they are gone: {}", clear("msg-copy-1"));
}

#[gpui_kit::test]
fn buttons_that_the_thread_thinks_are_pointed_at_with_the_pointer_elsewhere_are_put_out_again(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, two_turns());
    later(cx, handle, &view, 1_000);
    // A row that was rebuilt while the pointer was on it, and the pointer went elsewhere meanwhile, is held as pointed at: the layer over the column says it is not.
    view.update(cx, |view, cx| {
        view.strip_hover = Some(1);
        cx.notify();
    });
    settle(cx, handle);
    later(cx, handle, &view, 300);
    assert!(view.read_with(cx, |view, _| view.strip_hover.is_none()), "the layer over the column told the Thread that the pointer is not on it");
    assert!(is("msg-copy-1", 0.0), "and the buttons are clear again: {}", clear("msg-copy-1"));
}

#[gpui_kit::test]
fn with_motion_off_the_buttons_come_and_go_in_the_frame_that_the_pointer_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, two_turns());
    later(cx, handle, &view, 1_000);
    without_motion(cx, |cx| {
        assert!(is("msg-copy-1", 0.0));
        let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
        move_to(cx, handle, x, y);
        assert!(is("msg-copy-1", 1.0), "no motion is wanted: they are whole in the frame that the pointer comes: {}", clear("msg-copy-1"));
        move_to(cx, handle, 4.0, 4.0);
        assert!(is("msg-copy-1", 0.0), "and gone in the frame that it goes: {}", clear("msg-copy-1"));
    });
}
