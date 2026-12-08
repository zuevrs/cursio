//! The band at the ends of a Thread for a trackpad (build308, F02): a swipe that goes on past the end of the Thread draws the rows out past it by a few points
//! (at most 24, `BAND`) and they come back in about a quarter of a second after the finger lets go; the list itself does not move, so it still follows its end. The
//! kit's list did the same, stretching from one to 36 points, until `fix162_thread_scroll_jumps` took it out for the 40 points that the first touch from the exact
//! end made the rows jump (the list's padding, which the kit's scroll area leaves out of the range it measures). The band is the kit's again (`ScrollBounce`), over
//! the range of Cursio's list, padding and all (`Padded`), so what these tests hold, besides the band, is that the first touch from the exact end still moves the
//! rows by the touch alone, with the measure that fix162 pinned (`scroll_scan`, `scroll_proof`). The motion clocks are the test's own, moved by hand.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::library_range;
// GPUI's own `px`, not the interface's scaled one that `super::*` brings: a pad's delta and the places of an event are real points.
use gpui_kit::{ScrollDelta, TouchPhase, point, px};

/// The Thread of the tests: turns that are over, far more than the pane shows.
fn thread() -> Scene {
    Scene { name: "band", history: finished(30), later: Vec::new(), front: true, find: false }
}

/// A packet of a pad over the middle of the list: `dy` points (negative towards the end of the Thread, as the pad reports it) in the phase of a gesture.
fn pad(opened: &Opened, cx: &mut TestAppContext, dy: f32, phase: TouchPhase) {
    let at = opened.read(cx);
    let (x, y) = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
    cx.update_window(opened.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: point(px(x), px(y)),
                delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: phase,
                source: gpui_kit::ScrollSource::Pointer,
            }),
            cx,
        )
    })
    .expect("the window is open");
}

/// How far the rows are drawn up from where the frame `rest` drew them, as the last row that both frames drew says (a positive number is a stretch at the end of the
/// Thread, a negative one a stretch at its start).
fn drawn_up(rest: &Snap, now: &Snap) -> f32 {
    let (item, _, _) = rest.rows.iter().rev().find(|(item, ..)| now.top_of(*item).is_some()).expect("a row is drawn in both frames");
    rest.top_of(*item).unwrap() - now.top_of(*item).unwrap()
}

/// A finger that goes on past an end of the Thread: `Started`, then a packet of `each` points in each of `frames` frames, and the lift (`Ended`). The farthest that the rows
/// were drawn from `rest` while it lasted (up at the end, down at the start: it has the sign of the stretch), and the frame after the lift.
fn pull_past_the_end(opened: &Opened, cx: &mut TestAppContext, rest: &Snap, frames: usize, each: f32) -> (f32, Snap) {
    pad(opened, cx, each, TouchPhase::Started);
    let mut most = 0.0f32;
    for _ in 0..frames {
        opened.pass(cx, FRAME);
        pad(opened, cx, each, TouchPhase::Moved);
        let drawn = drawn_up(rest, &opened.draw(cx));
        if drawn.abs() > most.abs() {
            most = drawn;
        }
    }
    pad(opened, cx, 0.0, TouchPhase::Ended);
    (most, opened.draw(cx))
}

/// The band: a swipe that goes on past the end draws the rows out by a few points and never by more than 24, the list stays where it is (it follows its end), and the
/// rows are back where they were within a quarter of a second of the lift, and exactly there after half a second.
#[gpui_kit::test]
fn a_swipe_past_the_end_of_a_thread_draws_the_rows_out_by_at_most_24_points_and_they_come_back_in_a_quarter_of_a_second(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::End);
    let rest = opened.draw(cx);
    assert!(rest.follows && !rest.up, "the Thread is at its end and follows it");
    let (most, lifted) = pull_past_the_end(&opened, cx, &rest, 12, -60.0);
    eprintln!("a swipe of 720 points past the end: the rows went up {most:.1} points, {:.1} when the finger lifted", drawn_up(&rest, &lifted));
    assert!(most > 6.0, "a swipe that goes on past the end stretches it by a few points: {most}");
    assert!(most <= 24.5, "and never by more than the band (24): {most}");
    assert!(lifted.follows && !lifted.up, "the list did not move: it follows its end still");
    let mut track = Vec::new();
    for ms in [50u64, 50, 50, 50, 50, 100, 100] {
        opened.pass(cx, Duration::from_millis(ms));
        track.push(drawn_up(&rest, &opened.draw(cx)));
    }
    eprintln!("then at 50, 100, 150, 200, 250, 350, 450 ms: {track:.1?}");
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "the rows only come back, they do not swing: {track:?}");
    assert!(track[4] < 1.0, "a quarter of a second after the lift the rows are within a point of where they were: {}", track[4]);
    assert!(track[6].abs() < 0.01, "and exactly there at 450 ms: {}", track[6]);
}

/// The first touch from the exact end moves the rows by the touch alone (fix162's measure, with the band in place): a pad's first packets, going up, move every row by
/// what the finger moved and by no more (not by the finger and the 40 points of the list's padding), and nothing moves after them.
#[gpui_kit::test]
fn the_first_touch_from_the_exact_end_moves_the_rows_by_the_touch_alone_with_the_band_in_place(cx: &mut TestAppContext) {
    for hand in [Wheel::Pixels(2.0), Wheel::Pixels(8.0), Wheel::Pixels(40.0)] {
        let opened = thread().open(cx, BIG);
        opened.put(cx, Start::End);
        let scan = opened.scan(cx, hand);
        let want = match hand {
            Wheel::Pixels(by) => by,
            Wheel::Notch => 26.0,
        };
        assert!((scan.moved_in_the_frame() - want).abs() <= 1.0, "hand {}: the rows went {} in the frame that heard the touch, and the finger moved {want}", hand.label(), scan.moved_in_the_frame());
        // Mended to the new fact: a touch of up to four points leaves the Thread within reach of its end, and a quarter of a second later the Thread follows its end again and takes the
        // rows back by what the touch moved (`Wheel::afterwards`); a longer touch leaves them where it put them.
        assert!((scan.moved_afterwards() - hand.afterwards()).abs() <= 1.0, "hand {}: and {} after it, where {} was to come", hand.label(), scan.moved_afterwards(), hand.afterwards());
    }
}

/// The same measure, shown to be able to fail: with the range that the kit's scroll area measures (the rows alone, which is what made the 40 point jump) the first
/// touch from the exact end moves the rows by the touch and the padding. This is the proof that the test above can tell the jump, and the cause: it is the range, not the band.
#[gpui_kit::test]
fn with_the_range_the_kit_measures_the_first_touch_from_the_exact_end_jumps_the_padding_too(cx: &mut TestAppContext) {
    let _library = library_range::ask();
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::End);
    let scan = opened.scan(cx, Wheel::Pixels(8.0));
    eprintln!("the library's range: the rows went {} in the frame that heard 8 points", scan.moved_in_the_frame());
    assert!(scan.moved_in_the_frame() > 8.0 + 20.0, "the touch of 8 points moved the rows by {}, which is the jump", scan.moved_in_the_frame());
}

/// ONE event of more than the whole way down from 60 points above the end (the owner's recording of the way back, `scroll_way_back::Back::One`) and the 36 frames after it: for
/// each, how far the rows were drawn up from where the end stands, whether the list said it was scrolled up, and whether it followed its end.
fn the_whole_way_and_more(opened: &Opened, cx: &mut TestAppContext) -> Vec<(f32, bool, bool)> {
    opened.put(cx, Start::End);
    let rest = opened.draw(cx);
    let above = opened.put(cx, Start::Above(60.0));
    assert!(above > 40.0, "the reader is above the end: {above}");
    opened.wheel(cx, Wheel::Pixels(-(above + 500.0)));
    let mut track = Vec::new();
    for _ in 0..36 {
        let now = opened.frame(cx);
        track.push((drawn_up(&rest, &now), now.up, now.follows));
    }
    track
}

/// The whole way and more in ONE event, with the band on: the list arrives at its end in the frame that hears the event, as it did, and the band adds one throw of the edge
/// to it, out by at most 24 points within a few frames and never past the end, and the rows are on the end again in half a second. `scroll_way_back` holds the band still, since
/// its rule is what the hand moves the rows by; this is the same event with the band, and says what the band adds to it.
#[gpui_kit::test]
fn one_event_that_is_more_than_the_whole_way_down_arrives_in_the_frame_that_hears_it_and_the_edge_is_thrown_once_and_comes_back(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    let track = the_whole_way_and_more(&opened, cx);
    let peak = track.iter().map(|(by, ..)| *by).fold(0.0f32, f32::max);
    eprintln!("one event of more than the whole way: the rows are drawn up by {:.1?} in the frames after it, the peak {peak:.1}", track.iter().map(|(by, ..)| *by).collect::<Vec<_>>());
    assert!(track.iter().all(|(_, up, _)| !*up), "the list is at its end, not scrolled up, in the frame that heard the event and in every frame after it: {track:?}");
    assert!(track[3..].iter().all(|(_, _, follows)| *follows), "and it follows its end from the fourth frame on: {track:?}");
    assert!(peak > 6.0 && peak <= 24.5, "the edge is thrown out by a few points, 24 at most: {peak}");
    assert!(track.iter().all(|(by, ..)| *by > -0.5), "and never past the end: {track:?}");
    let at = track.iter().position(|(by, ..)| *by == peak).expect("the peak is one of the frames");
    assert!(track[at..].windows(2).all(|pair| pair[1].0 <= pair[0].0 + 0.01), "after the peak the rows only come back, they do not swing: {track:?}");
    assert!(track[16].0 < 1.0, "284 ms after the event the rows are within a point of the end: {}", track[16].0);
    assert!(track[28].0.abs() < 0.01, "and exactly on it at 484 ms: {}", track[28].0);
}

/// The same event with the band held still moves nothing after the frame that hears it: the switch takes the band out and nothing else, so the way-back runs measure the hand and
/// the test above measures the band.
#[gpui_kit::test]
fn with_the_band_held_still_the_same_event_moves_nothing_after_the_frame_that_hears_it(cx: &mut TestAppContext) {
    let _still = crate::chat_ui::scroller::band_still::ask();
    let opened = thread().open(cx, BIG);
    let track = the_whole_way_and_more(&opened, cx);
    assert!(track.iter().all(|(by, up, _)| by.abs() < 0.5 && !*up), "the list is at its end in the frame that heard the event, and nothing moves after it: {track:?}");
}

/// A swipe that goes up past the start of the Thread stretches it there too, and it comes back.
#[gpui_kit::test]
fn a_swipe_past_the_start_of_a_thread_draws_the_rows_out_at_the_top_and_they_come_back(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::End);
    // To the very first row, by the list's own jump (a pad would take hundreds of packets).
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item_at(0, 0.0, cx))));
    opened.settle(cx, 300);
    let rest = opened.draw(cx);
    let (most, _) = pull_past_the_end(&opened, cx, &rest, 12, 60.0);
    assert!((-24.5..-6.0).contains(&most), "the rows are drawn down from the top by a few points, 24 at most: {most}");
    opened.settle(cx, 500);
    assert!(drawn_up(&rest, &opened.read(cx)).abs() < 0.01, "and they come back");
}

/// A mouse wheel that counts in lines does not stretch the Thread: at the end it stops plain.
#[gpui_kit::test]
fn a_line_wheel_at_the_end_of_a_thread_stops_plain(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::End);
    let rest = opened.draw(cx);
    for _ in 0..6 {
        let at = opened.read(cx);
        let (x, y) = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
        cx.update_window(opened.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                    position: point(px(x), px(y)),
                    delta: ScrollDelta::Lines(point(0.0, -3.0)),
                    modifiers: gpui_kit::Modifiers::none(),
                    touch_phase: TouchPhase::Moved,
                    source: gpui_kit::ScrollSource::Pointer,
                }),
                cx,
            )
        })
        .expect("the window is open");
        opened.pass(cx, FRAME);
        assert!(drawn_up(&rest, &opened.draw(cx)).abs() < 0.5, "a notch at the end moves nothing and stretches nothing");
    }
}

/// A window that wants no motion has no band: the swipe past the end moves nothing.
#[gpui_kit::test]
fn where_motion_is_not_wanted_a_swipe_past_the_end_stretches_nothing(cx: &mut TestAppContext) {
    let opened = thread().open(cx, BIG);
    opened.put(cx, Start::End);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        crate::widgets::follow_the_system(cx);
    });
    let _calm = Calm;
    let rest = opened.draw(cx);
    let (most, _) = pull_past_the_end(&opened, cx, &rest, 12, -60.0);
    assert!(most.abs() < 0.5, "no stretch: {most}");
}

/// Reduce motion given back when the test ends, well or not.
struct Calm;

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}
