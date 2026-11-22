//! The beat before the bars (`paced_skeleton`, b3408): the wait for a session is blank for `SKELETON_BEAT` before its bars show, once for each wait, so a session that comes in
//! at once never flashes them; where motion is not wanted the bars are there in the first frame, as they were. The clock is stepped by hand, and what is read is what the window
//! drew: the box of the skeleton and how clear the frame recorded it.

use super::window_tests::{Room, room_of, said, spots};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;

/// What the program tells when a session is asked for and is not up yet.
fn asked_for() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some("old-1".into()) }]
}

/// A frame is drawn, and how clear the bars were in it: none where no bars stood in the frame (the box of the skeleton is the one that is named).
fn clear_bars(cx: &mut TestAppContext, room: &Room) -> Option<f32> {
    cx.update(|cx| room.states.update(cx, |_, cx| cx.notify()));
    spots(cx, room.handle);
    crate::probe::drawn_of("chat-state-skeleton").map(|(_, _, _, _, clear, _, _)| clear)
}

/// Motion is turned back on when the test ends, well or not (the flag is the process's).
struct Quiet;

impl Drop for Quiet {
    fn drop(&mut self) {
        widgets::forget_the_ask_for_less_in_test();
    }
}

#[gpui_kit::test]
fn the_bars_are_not_seen_for_the_beat_of_a_wait_and_are_whole_in_the_frame_after_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for());
    assert_eq!(clear_bars(cx, &room), Some(0.0), "the first frame of the wait: the bars have their room and none of them is seen");
    widgets::advance_clock(widgets::Dur::INSTANT);
    assert_eq!(clear_bars(cx, &room), Some(0.0), "50 ms into the wait: it is still blank");
    widgets::advance_clock(widgets::Dur::FAST);
    assert_eq!(clear_bars(cx, &room), Some(1.0), "150 ms into the wait: the bars are there, and whole in the first frame that has them, with no fade in");
}

#[gpui_kit::test]
fn a_session_that_comes_in_before_the_beat_is_over_shows_no_bars_and_the_next_wait_has_a_beat_of_its_own(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for());
    assert_eq!(clear_bars(cx, &room), Some(0.0));
    widgets::advance_clock(widgets::Dur::INSTANT);
    room.hears(cx, vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("old-1".into()) }, said("first")]);
    assert_eq!(clear_bars(cx, &room), None, "the list came before the beat was over: no bars were drawn, in this frame or in the one that has the list");
    // The clock goes far past the first beat, and a second wait begins: the beat is of the wait, and not of the room.
    widgets::advance_clock(widgets::Dur::SLOWER);
    room.hears(cx, asked_for());
    assert_eq!(clear_bars(cx, &room), Some(0.0), "a new wait is blank for its own beat, whatever the time since the one before");
    widgets::advance_clock(widgets::Dur::NORMAL);
    assert_eq!(clear_bars(cx, &room), Some(1.0));
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_bars_are_there_in_the_first_frame_of_the_wait(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let room = room_of(cx, true, asked_for());
    let _quiet = Quiet;
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    assert_eq!(clear_bars(cx, &room), Some(1.0), "no motion is wanted: no beat, and the bars are plain from the first frame");
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
}
