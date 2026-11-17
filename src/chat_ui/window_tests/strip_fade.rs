//! The buttons under an answer fade in over 100 ms when the pointer comes onto the message and out when it leaves (F14 of the study of the Thread's feel, b2021), where they
//! flashed in one frame. What is read is the opacity that the window recorded for the copy button (`probe::drawn_of`), with both clocks that the window lives by stepped
//! by hand: the motion clock, and the executor's, which the kit's value transitions read. The last answer of a turn that is over has them with the pointer too, as every other
//! answer has (his A933g: they stood under it all the time before), and a run that asks for no motion has them there or not in the frame that the pointer comes or goes. The copy
//! and the time at the end of a turn that did not end well come and go with the pointer on its line the same way (b2249: the library's hover of a group flashed them).

use super::glyph_field::{pass as step, without_motion};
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

/// Two turns that are over: 0 and 3 the user, 1 and 4 the answers, 2 and 5 the ends. The strip of the answer at 4 and the one of the answer at 1 show with the pointer.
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
    // Mended to the new fact (his A933g): the last answer of a turn that is over had its buttons for good, and is clear while the pointer is elsewhere as the older one is.
    assert!(is("msg-copy-4", 0.0), "the last answer of a turn that is over has its buttons clear too: {}", clear("msg-copy-4"));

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
    assert!(is("msg-copy-4", 0.0), "and the last answer's are as they were: clear, the pointer is on the other row");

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

/// A turn that is over: 0 the user, 1 the answer, 2 the end. The answer is the last of the last turn that is over, and it has the time that the end came at (`msg-time-1`).
fn one_turn() -> Vec<Event> {
    vec![user("fix the build"), said("It is fixed."), Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

#[gpui_kit::test]
fn the_buttons_and_the_time_under_the_last_answer_of_a_finished_turn_come_with_the_pointer_on_its_row_and_are_clear_without_it(cx: &mut TestAppContext) {
    // His A933g: `copy`, `fork` and the time stood under the last answer all the time, and came with the pointer under an older one. They come with the pointer under every
    // answer now, and the last answer keeps the room under it for them, so nothing moves when they show.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, one_turn());
    later(cx, handle, &view, 1_000);
    let rest = boxes(cx, handle);
    for name in ["msg-copy-1", "msg-time-1"] {
        assert!(is(name, 0.0), "{name}: no pointer is on the row of the last answer of a turn that is over, and its line is clear: {}", clear(name));
    }

    // The pointer comes onto the row: the buttons and the time are whole in 110 ms.
    let (x, y) = middle(at(&rest, "chat-said-1"));
    move_to(cx, handle, x, y);
    later(cx, handle, &view, 110);
    for name in ["msg-copy-1", "msg-time-1"] {
        assert!(is(name, 1.0), "{name}: the pointer is on the row and its line is whole: {}", clear(name));
    }
    let shown = boxes(cx, handle);
    for name in ["chat-said-1", "msg-strip-1", "msg-copy-1", "msg-time-1"] {
        assert_eq!(at(&shown, name), at(&rest, name), "{name} did not move when the line came: the room under the last answer is kept");
    }

    // The pointer goes: they are clear again.
    move_to(cx, handle, 4.0, 4.0);
    later(cx, handle, &view, 110);
    for name in ["msg-copy-1", "msg-time-1"] {
        assert!(is(name, 0.0), "{name}: the pointer is gone and its line is clear again: {}", clear(name));
    }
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

/// Two turns that did not end well: 0 and 3 the user, 1 and 4 the answers, 2 the stop of the first and 5 the failure of the last. Each end has its line, and the copy and the time at its end.
fn two_turns_that_did_not_end_well() -> Vec<Event> {
    vec![
        user("fix the build"),
        said("It stopped."),
        Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 },
        user("and the tests"),
        said("It failed."),
        Event::Done { how: How::Failed, words: "failed".into(), secs: 1 },
    ]
}

/// What the copy at the end of a turn does when the pointer comes onto the line that ends it (`line`) and when it goes: clear before, on its way at 50 ms and whole at 110 ms, then on its way
/// out at 50 ms and gone at 110 ms; `other` is the copy of the other turn's line, which the pointer is not on. The copy is named for the answer that it copies, as the one under that answer is
/// (`msg-copy-N` is that one alone), so it is read where it stands, inside the line of the end.
fn comes_and_goes_with_the_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, what: &str, copy: &str, line: &str, other: &str) {
    let rest = boxes(cx, handle);
    let (button, row) = (at(&rest, copy), at(&rest, line));
    assert!(button.1 >= row.1 - 0.5 && button.1 + button.3 <= row.1 + row.3 + 0.5, "{what}: {copy} is the one in the line of the end ({line}): {button:?} in {row:?}");
    // The recorded opacity is the fade's: a button that only said `opacity(0)` of itself records none.
    assert!(is(copy, 0.0), "{what}: the copy is clear while the pointer is elsewhere: {}", clear(copy));
    let (x, y) = middle(row);
    move_to(cx, handle, x, y);
    let begun = clear(copy);
    assert!(begun < 0.05, "{what}: the pointer has just come: it is still clear, not whole in one frame: {begun}");
    later(cx, handle, view, 50);
    let half = clear(copy);
    assert!(half > 0.6 && half < 0.99, "{what}: 50 ms in it is on its way (an ease-out, most of the way at the half), neither clear nor whole: {half}");
    later(cx, handle, view, 60);
    assert!(is(copy, 1.0), "{what}: 110 ms in it is whole: {}", clear(copy));
    assert!(is(other, 0.0), "{what}: {other} is as it was, clear: the pointer is not on that line: {}", clear(other));
    move_to(cx, handle, 4.0, 4.0);
    let left = clear(copy);
    assert!(left > 0.95, "{what}: the pointer has just gone: it is still there, not gone in one frame: {left}");
    later(cx, handle, view, 50);
    let fading = clear(copy);
    assert!(fading > 0.01 && fading < 0.4, "{what}: 50 ms in it is on its way out: {fading}");
    later(cx, handle, view, 60);
    assert!(is(copy, 0.0), "{what}: 110 ms in it is gone: {}", clear(copy));
}

#[gpui_kit::test]
fn the_copy_and_the_time_at_the_end_of_a_turn_that_did_not_end_well_fade_in_over_100_ms_with_the_pointer_on_the_line_and_out_when_it_goes_and_with_motion_off_they_do_not_fade(cx: &mut TestAppContext) {
    // The line that ends a turn shows its copy and its time with the pointer, and the library's hover of a group put them in and took them out in one frame, where the buttons under an answer and
    // in the corner of a message fade (`cards::pointed_fade`). The line of the last turn and the line of an older one are the same.
    // Mended to the new fact (b2249): the pin that read `opacity(0)` off the wrapper of the buttons of the line (it was named `..._are_clear_until_the_line_is_pointed_at_the_last_answer_too`)
    // is the first thing read of each line here, where it is drawn: clear while the pointer is elsewhere, on the line of the last turn (his A933g) as on an older one.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    later(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, two_turns_that_did_not_end_well());
    later(cx, handle, &view, 1_000);

    comes_and_goes_with_the_line(cx, handle, &view, "the line that ends the stopped turn", "chat-copy-1", "chat-footer-2", "chat-copy-4");
    comes_and_goes_with_the_line(cx, handle, &view, "the line that ends the failed turn", "chat-copy-4", "chat-footer-5", "chat-copy-1");

    // Where the window moves less there is no fade: the copy is whole in the frame that the pointer comes onto the line and gone in the frame that it goes.
    without_motion(cx, |cx| {
        for (copy, line) in [("chat-copy-4", "chat-footer-5"), ("chat-copy-1", "chat-footer-2")] {
            let (x, y) = middle(at(&boxes(cx, handle), line));
            move_to(cx, handle, x, y);
            assert!(is(copy, 1.0), "no motion is wanted: {copy} is whole in the frame that the pointer comes onto {line}: {}", clear(copy));
            move_to(cx, handle, 4.0, 4.0);
            assert!(is(copy, 0.0), "and {copy} is gone in the frame that it goes: {}", clear(copy));
        }
    });
}