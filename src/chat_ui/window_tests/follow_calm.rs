//! The follow of the end (`build120_thread_calm`, t4; his form `thread_calm`, Q3 A): the list goes after its end on a 100 to 120 ms ease only while the
//! agent works and at once when it does not; a hand that comes back down to within `RETAKE` points of the end takes the end again (the library asks for one
//! point, and a hand does not stop on one); and the room that the line at the end takes comes and goes without moving the
//! rows of a reader who is not at the end. `fix162_thread_scroll_jumps` stands: its scan (`scroll_scan`, `scroll_proof`) is the proof that the wheel moves
//! the rows by what the hand turned, and it is run as it was.

use super::follow_and_line::{Boxes, drawn, hear, pass, thread_at_work};
use super::*;
use crate::chat::{Event, How};
use crate::widgets;

/// A turn of the wheel, `by` points: positive takes the reader up in the conversation. Three frames after it, as a window draws them.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, by: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(430.0), px(300.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(by))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
    })
    .unwrap();
}

/// Whether the list follows its end, and whether the reader is away from it.
fn at_the_end(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (bool, bool) {
    cx.update(|cx| {
        let list = view.read(cx).list.read(cx);
        (list.is_following_tail(), list.is_scrolled_up())
    })
}

/// A Thread whose turn is over and that is taller than the pane, in a window that is in front and at rest.
fn thread_at_rest(cx: &mut TestAppContext) -> (super::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut told = thread_at_work(12);
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    effort_card_frames::bring_to_front(cx, handle);
    drawn(cx, handle, &view);
    pass(300);
    drawn(cx, handle, &view);
    pass(500);
    drawn(cx, handle, &view);
    (guard, handle, terminal, view)
}

/// The top of the first message that the window draws, whichever it is.
fn anchor(boxes: &Boxes) -> (String, f32) {
    let (name, place) = boxes.iter().find(|(name, _)| name.starts_with("msg-box-")).map(|(name, place)| (name.clone(), *place)).expect("a message is in sight");
    (name, place.1)
}

#[gpui_kit::test]
fn a_row_that_comes_while_the_agent_does_not_work_is_followed_in_the_frame_it_comes(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = thread_at_rest(cx);
    assert_eq!(at_the_end(cx, &view), (true, false), "the list is at its end and follows it");
    let before = drawn(cx, handle, &view);
    let (name, was) = anchor(&before);
    // A late answer comes: nobody works, and the rows above it go up by its way in the frame in which it comes, not over the next 120 ms.
    let first = hear(cx, handle, &terminal, &view, vec![Event::Said { text: "A late line.\n\nAnd another of it.".into(), fresh: true }]);
    let start = first.get(&name).map(|place| place.1);
    let mut tops = vec![start];
    for _ in 0..8 {
        pass(20);
        tops.push(drawn(cx, handle, &view).get(&name).map(|place| place.1));
    }
    let moved: Vec<f32> = tops.iter().flatten().map(|top| (top - tops[0].unwrap_or(was)).abs()).collect();
    let worst = moved.iter().copied().fold(0.0_f32, f32::max);
    assert!(worst <= 1.0, "an idle list goes to its end at once: the rows moved by {worst:.1} points after the first frame: {tops:?}");
}

#[gpui_kit::test]
fn a_hand_that_comes_back_down_to_within_four_points_of_the_end_takes_the_end_again(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = thread_at_rest(cx);
    // Up by twelve points: the list lets go of its end.
    wheel(cx, handle, &view, 12.0);
    assert_eq!(at_the_end(cx, &view), (false, true), "twelve points up: the reader is away from the end");
    // Down by nine: three points from the end. The library asks for one; a hand does not stop on one.
    wheel(cx, handle, &view, -9.0);
    assert_eq!(at_the_end(cx, &view), (true, false), "three points from the end: the end is taken again, and followed");
    // Up by forty, down by thirty: ten points from it, which is the reader's own place.
    wheel(cx, handle, &view, 40.0);
    wheel(cx, handle, &view, -30.0);
    assert_eq!(at_the_end(cx, &view), (false, true), "ten points from the end is where the reader wants to be");
    // Down by nine more: one point from the end, which is the library's own rule and stands.
    wheel(cx, handle, &view, -9.0);
    assert!(at_the_end(cx, &view).0, "he came down to the end");
    wheel(cx, handle, &view, 3.0);
    assert!(!at_the_end(cx, &view).0, "a hand that goes up three points leaves the end: it is not taken back by what is near it");
}

/// The room that the line takes at the end of a pane is there from the first frame of the turn (the line itself comes into it `COME_AFTER`, 300 ms, later) and goes when the turn ends: the
/// first message that the window draws is read in each frame of both, and it stays where it was, for a reader who is `up_by` points from the end. `in_view` is whether the end
/// of the list, and so the line, is in view of that reader: a list draws only the rows in view, so a reader far from the end has no line to read in it.
fn the_line_comes_and_goes_under_a_reader(cx: &mut TestAppContext, up_by: f32, in_view: bool) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    // The window is 560 points high: the line has its room taken from the rows. The reader goes up before the line comes. Mended to the new fact (the room under the last row gives up the move of the
    // foot of the list over `Tempo::LEAVE`, and the window here is drawn smaller than it was made): a reader who goes up before that is over is taken to the end by the rows that shrink and
    // grow back under him, so he goes up after it, and still before the line.
    drawn(cx, handle, &view);
    pass(150);
    drawn(cx, handle, &view);
    wheel(cx, handle, &view, up_by);
    assert_eq!(at_the_end(cx, &view), (false, true), "the reader is {up_by} points from the end");
    let (name, place) = anchor(&drawn(cx, handle, &view));
    let mut tops = vec![place];
    for _ in 0..30 {
        pass(50);
        let boxes = drawn(cx, handle, &view);
        tops.push(boxes.get(&name).map(|place| place.1).unwrap_or(f32::NAN));
    }
    let seen = drawn(cx, handle, &view);
    assert_eq!(seen.keys().any(|name| name.starts_with("chat-live")), in_view, "the line is in the frames of a reader {up_by} points from the end only if the end is in view: {:?}", seen.keys().collect::<Vec<_>>());
    let worst = tops.iter().map(|top| (top - tops[0]).abs()).fold(0.0_f32, f32::max);
    assert!(worst <= 0.5, "the room that the line takes moved what he reads by {worst:.1} points: {tops:?}");
    // The turn ends and the line goes: the rows stay where he is reading.
    hear(cx, handle, &terminal, &view, vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    let mut tops = vec![drawn(cx, handle, &view).get(&name).map(|place| place.1).unwrap_or(f32::NAN)];
    for _ in 0..30 {
        pass(50);
        tops.push(drawn(cx, handle, &view).get(&name).map(|place| place.1).unwrap_or(f32::NAN));
    }
    let worst = tops.iter().map(|top| (top - tops[0]).abs()).fold(0.0_f32, f32::max);
    assert!(worst <= 0.5, "the room that the line gives back moved what he reads by {worst:.1} points: {tops:?}");
}

#[gpui_kit::test]
fn the_room_of_the_line_comes_and_goes_without_moving_a_reader_who_is_far_from_the_end(cx: &mut TestAppContext) {
    the_line_comes_and_goes_under_a_reader(cx, 400.0, false);
}

#[gpui_kit::test]
fn the_room_of_the_line_comes_and_goes_without_moving_a_reader_who_is_nearer_the_end_than_the_room_is_high(cx: &mut TestAppContext) {
    the_line_comes_and_goes_under_a_reader(cx, 10.0, true);
}

#[gpui_kit::test]
fn a_reader_who_goes_up_by_three_points_while_the_foots_move_is_still_being_eased_is_not_taken_to_the_end(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread_at_work(12));
    effort_card_frames::bring_to_front(cx, handle);
    // The room under the last row comes up to what is asked of it over 200 ms from the first frames of a turn at work (the window is drawn smaller than it was made): the hand turns 50 ms
    // into that, three points, which is enough to leave the end.
    drawn(cx, handle, &view);
    pass(50);
    drawn(cx, handle, &view);
    wheel(cx, handle, &view, 3.0);
    assert_eq!(at_the_end(cx, &view), (false, true), "three points up leaves the end");
    let (name, place) = anchor(&drawn(cx, handle, &view));
    let mut tops = vec![place];
    for _ in 0..10 {
        pass(50);
        tops.push(drawn(cx, handle, &view).get(&name).map(|place| place.1).unwrap_or(f32::NAN));
    }
    let worst = tops.iter().map(|top| (top - tops[0]).abs()).fold(0.0_f32, f32::max);
    assert!(worst <= 0.5, "the room that was still coming up moved what he reads by {worst:.1} points: {tops:?}");
    assert_eq!(at_the_end(cx, &view), (false, true), "and he is where he put himself, away from the end");
}
