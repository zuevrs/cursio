//! What a mouse wheel does over a Thread, in a window (`scroller/wheel.rs`): a turn that counts in lines glides the rows over a tenth of a second and a half
//! and does not jump them, one more turn while the move runs goes on from where it is and is not queued after it, a notch the other way turns it, and
//! a trackpad and a window that wants no motion move the rows as they did. The numbers are read the way the scan reads them (`scroll_scan`): from where
//! the rows were drawn in each frame, so that a row that was measured again above the reader moves no number. The clock is the test's own, moved by hand.
//! The glide is `wheel::spring` (the table's `SOFT` made 1.6 times quicker; a notch of 26 points: 5.7 of them in the frame that is 17 ms after it, 19.0 at 50 ms, 25.1 at 100 ms, over at 147 ms).

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::{library_range, rows_asked};
// GPUI's own `px`, not the interface's scaled one that `super::*` brings: a wheel's delta and the places of an event are real points.
use gpui_kit::{ScrollDelta, point, px};

/// The Thread of the tests: turns that are over, far more than the pane shows.
fn thread(turns: usize) -> Scene {
    Scene { name: "wheel", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// A turn of the wheel over the middle of the list, as the window gets it.
fn dispatch(opened: &Opened, cx: &mut TestAppContext, delta: ScrollDelta) {
    let at = opened.read(cx);
    let (x, y) = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
    cx.update_window(opened.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: point(px(x), px(y)),
                delta,
                modifiers: gpui_kit::Modifiers::none(),
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            }),
            cx,
        )
    })
    .expect("the window is open");
}

/// A wheel that counts in lines turns `lines` of them, towards the end of the Thread where it is more than nothing (the reader goes on): a mouse says it
/// with a minus.
fn notches(opened: &Opened, cx: &mut TestAppContext, lines: f32) {
    dispatch(opened, cx, ScrollDelta::Lines(point(0.0, -lines)));
}

/// A pad swipes `by` points, towards the end of the Thread where it is more than nothing.
fn swipe(opened: &Opened, cx: &mut TestAppContext, by: f32) {
    dispatch(opened, cx, ScrollDelta::Pixels(point(px(0.0), px(-by))));
}

/// What a notch counts: a line of the window.
fn line_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update_window(opened.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open")
}

/// Frames of the window, the clocks gone on by each of `steps` (milliseconds) before each is drawn: how far the reader has gone towards the end by each
/// of them, from where `seen` was drawn. `seen` is the last frame when it returns.
fn gone(opened: &Opened, cx: &mut TestAppContext, seen: &mut Snap, steps: &[u64]) -> Vec<f32> {
    let mut by = 0.0;
    let mut track = Vec::new();
    for ms in steps {
        opened.pass(cx, Duration::from_millis(*ms));
        let now = opened.draw(cx);
        by -= seen.step_to(&now).scroll;
        *seen = now;
        track.push(by);
    }
    track
}

/// How far the reader went in each frame: the track of `gone` as the steps of it.
fn each(track: &[f32], first: f32) -> Vec<f32> {
    let mut last = first;
    track
        .iter()
        .map(|at| {
            let by = at - last;
            last = *at;
            by
        })
        .collect()
}

/// A notch moves nothing in the frame that hears it and glides the rows after it: most of it in the first 50 ms, nearly all of it at 100 ms, all of it by
/// 200 ms, and never past it.
#[gpui_kit::test]
fn a_notch_of_a_mouse_wheel_glides_the_rows_over_a_tenth_of_a_second_and_a_half_and_does_not_jump_them_in_the_frame_that_hears_it(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(400.0));
    let notch = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, 1.0);
    let at_once = gone(&opened, cx, &mut seen, &[0]);
    assert!(at_once[0].abs() < 0.5, "the event itself moves no row, drawn in the same moment: {}", at_once[0]);
    let track = gone(&opened, cx, &mut seen, &[17, 16, 17, 17, 33, 50, 50, 100]);
    eprintln!("a notch ({notch} points): at 17, 33, 50, 67, 100, 150, 200, 300 ms the reader has gone {track:.1?}");
    assert!((0.12 * notch..0.35 * notch).contains(&track[0]), "17 ms after the notch the rows have answered the hand with about a fifth of it: {}", track[0]);
    assert!((0.6 * notch..0.85 * notch).contains(&track[2]), "at 50 ms they are most of the way: {}", track[2]);
    assert!(track[4] > 0.9 * notch, "at 100 ms nearly there: {}", track[4]);
    assert!((track[6] - notch).abs() < 1.0 && (track[7] - notch).abs() < 1.0, "at 200 ms they have gone the notch, and stay: {track:?}");
    assert!(track.iter().all(|by| *by < notch + 1.0), "none of the frames takes them past it: {track:?}");
    assert!(each(&track, 0.0).iter().all(|by| *by > -0.5), "and none takes them back");
    let after = opened.read(cx);
    assert!(after.up && !after.follows, "the reader is still above the end, as he was");
    let list = opened.view.clone();
    assert!(!cx.update(|cx| list.read(cx).list.read(cx).wheel_goes()), "and the move is over: no more frames are asked for");
}

/// A second notch while the move runs the same way is not a second move after the first: the move goes on from where it is at the speed it has, and is over
/// about 150 ms after the second notch, where a queue would end it near 300.
#[gpui_kit::test]
fn a_second_notch_while_the_glide_runs_goes_on_from_where_it_is_and_is_not_queued_after_it(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(500.0));
    let notch = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, 1.0);
    let first = gone(&opened, cx, &mut seen, &[17, 23]);
    assert!(first[1] > 0.3 * notch && first[1] < 0.8 * notch, "40 ms after the first notch the rows are on their way: {}", first[1]);
    notches(&opened, cx, 1.0);
    let same = gone(&opened, cx, &mut seen, &[0]);
    assert!(same[0].abs() < 0.5, "the second notch moves no row in the moment it comes: {}", same[0]);
    let track = gone(&opened, cx, &mut seen, &[10, 17, 33, 50, 90, 100]);
    // The time after the FIRST notch: 50, 67, 100, 150, 240 and 340 ms.
    let total = first[1] + same[0] + track[5];
    eprintln!("two notches 40 ms apart ({notch} points each): at 50, 67, 100, 150, 240, 340 ms: {:.1?}", track.iter().map(|by| first[1] + by).collect::<Vec<_>>());
    assert!(first[1] + track[2] > 1.65 * notch, "100 ms after the first notch the rows are most of the way to both (a queue would have them at one notch): {}", first[1] + track[2]);
    assert!(first[1] + track[3] > 1.9 * notch, "and nearly there at 150 ms: {}", first[1] + track[3]);
    assert!((total - 2.0 * notch).abs() < 1.0, "both notches are given, to the last point, and no more: {total} for {}", 2.0 * notch);
    assert!(track.iter().all(|by| first[1] + by < 2.0 * notch + 1.0), "none of the frames goes past them: {track:?}");
}

/// A notch the other way lets go of what was left and turns the rows from where they are: they never go on past where the notch found them.
#[gpui_kit::test]
fn a_notch_the_other_way_turns_the_glide_from_where_the_rows_are(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(500.0));
    let notch = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, 1.0);
    let first = gone(&opened, cx, &mut seen, &[17, 23]);
    let turning = first[1];
    notches(&opened, cx, -1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100, 100]);
    assert!(track[0].abs() < 0.5, "the notch moves no row in the moment it comes: {}", track[0]);
    assert!(track.iter().all(|by| *by <= 0.5), "the rows are never taken on past where they were at the notch: {track:?}");
    assert!(each(&track, 0.0).iter().all(|by| *by < 0.5), "they go back and keep going");
    assert!((track[track.len() - 1] + notch).abs() < 1.5, "and end one notch back from where they were turned (which was {turning} on): {}", track[track.len() - 1]);
}

/// A trackpad is not touched: a swipe moves the rows in the frame that hears it, by what the finger moved. A pad that touches while a glide is on its way lets
/// go of what is left of it.
#[gpui_kit::test]
fn a_trackpad_moves_the_rows_at_once_and_lets_go_of_what_was_left_of_a_glide(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(500.0));
    let mut seen = opened.draw(cx);
    swipe(&opened, cx, 30.0);
    let heard = gone(&opened, cx, &mut seen, &[0]);
    assert!((heard[0] - 30.0).abs() < 0.5, "the swipe moves the rows by what the finger moved, in the frame that hears it: {}", heard[0]);

    notches(&opened, cx, 1.0);
    let on_the_way = gone(&opened, cx, &mut seen, &[33]);
    assert!(on_the_way[0] > 5.0 && on_the_way[0] < 20.0, "a notch glides: {}", on_the_way[0]);
    swipe(&opened, cx, 5.0);
    let touched = gone(&opened, cx, &mut seen, &[0]);
    assert!((touched[0] - 5.0).abs() < 0.5, "the finger moves the rows by what it moved, at once: {}", touched[0]);
    let after = gone(&opened, cx, &mut seen, &[17, 17, 33, 50, 100, 100]);
    assert!(after.iter().all(|by| by.abs() < 0.5), "and what was left of the glide is let go of: {after:?}");
}

/// A window that wants no motion (Reduce motion) moves the rows by the notch in the frame that hears it, as it did; no frame is asked for.
#[gpui_kit::test]
fn where_motion_is_not_wanted_a_notch_moves_the_rows_at_once(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(400.0));
    let notch = line_of(&opened, cx);
    let calm = Calm::on(cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, 1.0);
    let heard = gone(&opened, cx, &mut seen, &[0]);
    assert!((heard[0] - notch).abs() < 1.0, "the rows go the notch at once: {}", heard[0]);
    let after = gone(&opened, cx, &mut seen, &[17, 50, 100, 200]);
    assert!(after.iter().all(|by| by.abs() < 0.5), "and nothing moves after it: {after:?}");
    drop(calm);
}

/// Reduce motion asked for, and given back when the test ends, well or not (`widgets::ASKED_FOR_LESS` is the process's).
struct Calm;

impl Calm {
    fn on(cx: &mut TestAppContext) -> Calm {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        assert!(!crate::widgets::moves(), "the window asks for less motion");
        Calm
    }
}

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

/// From the exact end a notch up moves the rows by the notch and not by the notch and the 40 points of the list's padding (the jump that the scan found,
/// `fix162_thread_scroll_jumps`): the glide gives the list a distance, never a place, so the padding is in none of its numbers. A notch back takes the
/// reader to the end again, and the list follows its end once more.
#[gpui_kit::test]
fn from_the_exact_end_a_notch_up_moves_the_rows_by_the_notch_and_a_notch_back_follows_the_end_again(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::End);
    assert!(opened.read(cx).follows, "the list follows its end");
    let notch = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, -1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100]);
    eprintln!("a notch up from the end: {track:.1?}");
    assert!(track[0].abs() < 0.5, "the event moves nothing by itself: {}", track[0]);
    assert!(track.iter().all(|by| *by > -(notch + 1.0)), "no frame takes the rows by more than the notch, the padding of the list is not in it: {track:?}");
    assert!((track[track.len() - 1] + notch).abs() < 1.0, "the rows went the notch up, to the point: {}", track[track.len() - 1]);
    let up = opened.read(cx);
    assert!(up.up && !up.follows, "the reader is above the end, and the list does not follow it");

    notches(&opened, cx, 1.0);
    let back = gone(&opened, cx, &mut seen, &[0, 17, 17, 33, 50, 100, 100, 100]);
    assert!((back[back.len() - 1] - notch).abs() < 1.0, "and the notch the other way takes them the notch down: {back:?}");
    let end = opened.read(cx);
    assert!(end.follows && !end.up, "the reader is at the end again and the list follows it");
}

/// The glide does not depend on the range that the wheel's handler measures: with the library's range (the rows alone, which made the 40 point jump for the pad) a
/// notch from the exact end still moves the rows by the notch.
#[gpui_kit::test]
fn the_glide_from_the_exact_end_does_not_depend_on_the_range_that_the_handler_measures(cx: &mut TestAppContext) {
    let _library = library_range::ask();
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::End);
    let notch = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, -1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 16, 17, 17, 33, 50, 50, 100]);
    assert!(track.iter().all(|by| *by > -(notch + 1.0)), "no frame takes the rows by more than the notch: {track:?}");
    assert!((track[track.len() - 1] + notch).abs() < 1.0, "the rows went the notch up, to the point: {}", track[track.len() - 1]);
}

/// A Thread whose rows all fit in the pane has nothing to scroll: a notch is not taken, nothing moves and no frame is asked for.
#[gpui_kit::test]
fn a_thread_that_fits_the_pane_is_not_moved_by_a_notch_and_asks_for_no_frame(cx: &mut TestAppContext) {
    let opened = Scene { name: "short", history: finished(1), later: Vec::new(), front: true, find: false }.open(cx, BIG);
    let mut seen = opened.draw(cx);
    notches(&opened, cx, 1.0);
    notches(&opened, cx, -1.0);
    let track = gone(&opened, cx, &mut seen, &[0, 17, 50, 100]);
    assert!(track.iter().all(|by| by.abs() < 0.5), "nothing moves: {track:?}");
    let view = opened.view.clone();
    assert!(!cx.update(|cx| view.read(cx).list.read(cx).wheel_goes()), "no move is begun");
}

/// What a glide of three notches costs the list over 200 ms in a Thread of `turns` turns: how many rows it was asked for, how many times the rows were
/// changed, and how far the reader went.
fn glide_cost(cx: &mut TestAppContext, turns: usize) -> (usize, u64, f32, usize) {
    let opened = thread(turns).open(cx, BIG);
    opened.put(cx, Start::Above(400.0));
    opened.settle(cx, 300);
    let (view, generation) = (opened.view.clone(), cx.update(|cx| opened.view.read(cx).list.read(cx).generation()));
    let items = cx.update(|cx| view.read(cx).terminal.read(cx).chat().expect("a conversation").items.len());
    let mut seen = opened.draw(cx);
    rows_asked::take();
    notches(&opened, cx, 3.0);
    let track = gone(&opened, cx, &mut seen, &[17; 12]);
    let asked = rows_asked::take();
    let again = cx.update(|cx| view.read(cx).list.read(cx).generation());
    (asked, again - generation, track[track.len() - 1], items)
}

/// A glide of a long Thread costs the list no more rows than one of a short Thread, and does not change the rows: the work of a frame is the pane's, not
/// the Thread's (the slots of the items are kept between frames, and the list only asks for what it draws).
#[gpui_kit::test]
fn a_glide_in_a_thread_of_twenty_thousand_items_costs_a_frame_no_more_than_in_a_short_one(cx: &mut TestAppContext) {
    let (short_asked, short_changed, short_went, short_items) = glide_cost(cx, 30);
    // The turns that make twenty thousand items, as many as the short Thread has for each of its turns.
    let turns = (20_000 * 30usize).div_ceil(short_items) + 1;
    let (long_asked, long_changed, long_went, long_items) = glide_cost(cx, turns);
    eprintln!("a glide of three notches: {short_items} items: {short_asked} rows asked; {long_items} items: {long_asked} rows asked");
    assert!(long_items >= 20_000, "the Thread is long: {long_items} items");
    assert!(short_went > 60.0 && long_went > 60.0, "the glides went the three notches (78 points), the short one {short_went}, the long one {long_went}");
    assert_eq!((short_changed, long_changed), (0, 0), "no frame of a glide changes the rows");
    assert!(long_asked <= short_asked + short_asked / 4 + 8, "the long Thread asked for {long_asked} rows against {short_asked} of the short one: the glide cost grows with the Thread");
    assert!(long_asked < 600, "and {long_asked} rows are far from the {long_items} that a frame that builds them all would ask for");
}
