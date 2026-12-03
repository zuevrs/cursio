//! The moves of `glide.rs` against the numbers that the study read from Tern 0.9.5 (`research18_tern_tabs_panes`, `small_things.tsv`): one row
//! for each move, so that a move that is changed is a change of this table and says so.

use super::glide::*;
use crate::design::motion::Curve;
use crate::layout::Rect;
use std::time::{Duration, Instant};

#[test]
fn every_move_has_the_time_and_the_curve_that_tern_has() {
    // What it is, Tern's milliseconds, Tern's curve, and ours.
    let table = [
        ("the box of a drop glides between zones", 140, OUT, DROP_BOX),
        ("the box of a drop comes in", 220, OUT, DROP_IN),
        ("the strip opens a gap for a carried tab", 320, OUT, STRIP_GAP),
        ("a carried pane dims", 200, EASE, LIFT_DIM),
        ("a card arrives in the pile", 420, OUT, CARD_ARRIVE),
        ("the pocket grows under a pane", 220, OUT, POCKET),
        ("a card of the hand goes to its place", 300, OUT, HAND_GLIDE),
        ("the pile fades", 250, EASE, PILE_FADE),
    ];
    for (what, milliseconds, curve, ours) in table {
        assert_eq!(ours.time, Duration::from_millis(milliseconds), "{what}: the time");
        assert_eq!(ours.curve, curve, "{what}: the curve");
    }
    assert_eq!(BELL, Duration::from_millis(500), "the bell lights a pane for half a second");
    assert_eq!((LIFT_OPACITY, PILE_DODGE_OPACITY, POCKET_GROWS_TO, CARD_ARRIVE_FROM), (0.5, 0.28, 1.45, 70.0));
    assert_eq!((HAND_RISE_POINTED, HAND_RISE_CHOSEN), (8.0, 16.0));
}

#[test]
fn tern_out_is_the_curve_the_frame_calls_out_quint_and_its_ease_is_its_own() {
    assert_eq!(OUT, Curve(0.16, 1.0, 0.3, 1.0));
    assert_eq!(EASE, Curve(0.2, 0.7, 0.2, 1.0));
}

#[test]
fn a_move_starts_at_nothing_ends_at_the_whole_and_never_goes_back() {
    for motion in [DROP_BOX, DROP_IN, STRIP_GAP, LIFT_DIM, CARD_ARRIVE, POCKET, HAND_GLIDE] {
        assert_eq!(along(motion, Duration::ZERO), 0.0, "{motion:?} starts at nothing");
        assert_eq!(along(motion, motion.time), 1.0, "{motion:?} ends at the whole");
        assert_eq!(along(motion, motion.time * 3), 1.0, "{motion:?} stays at the end");
        let mut last = 0.0;
        for step in 0..=20 {
            let at = along(motion, motion.time * step / 20);
            assert!(at >= last, "{motion:?}: {at} after {last}");
            last = at;
        }
    }
}

#[test]
fn a_move_that_takes_no_time_is_done() {
    let none = crate::design::motion::Move { time: Duration::ZERO, curve: OUT };
    assert_eq!(along(none, Duration::ZERO), 1.0);
}

#[test]
fn a_rectangle_glides_side_by_side_and_ends_where_it_was_going() {
    let (from, to) = (Rect::new(0.0, 0.0, 100.0, 80.0), Rect::new(50.0, 40.0, 200.0, 20.0));
    assert_eq!(lerp_rect(from, to, 0.0), from);
    assert_eq!(lerp_rect(from, to, 1.0), to);
    assert_eq!(lerp_rect(from, to, 0.5), Rect::new(25.0, 20.0, 150.0, 50.0));
}

// ---- the rows of the vertical tab list (b4260): logic only, no time or curve of the list is pinned here ----

#[test]
fn the_rows_of_one_change_take_one_start_and_fade_in_together_whatever_their_number() {
    let t0 = Instant::now();
    let mut arrivals = Arrivals::default();
    arrivals.pass(&[1, 2], t0, true);
    assert_eq!(arrivals.clear_of(1, t0), None, "the tabs that the window had when the list was first looked at are no arrival");
    let t1 = t0 + Duration::from_secs(30);
    arrivals.pass(&[1, 2, 3, 4, 5], t1, true);
    for share in [0.0_f32, 0.1, 0.4, 0.75, 0.99] {
        let now = t1 + ROW_IN.time.mul_f32(share);
        let clear = arrivals.clear_of(3, now).expect("a new row is on its way in");
        assert_eq!(arrivals.clear_of(4, now), Some(clear), "the second row of the change is as clear as the first at {share}");
        assert_eq!(arrivals.clear_of(5, now), Some(clear), "and the third");
        assert_eq!(arrivals.clear_of(1, now), None, "a row that was there is whole");
    }
    assert_eq!(arrivals.clear_of(3, t1), Some(0.0), "a row comes in from nothing");
}

#[test]
fn a_row_comes_in_and_never_goes_back_and_is_whole_for_good_when_its_fade_is_over() {
    let t0 = Instant::now();
    let mut arrivals = Arrivals::default();
    arrivals.pass(&[1], t0, true);
    arrivals.pass(&[1, 2], t0, true);
    let mut last = -1.0;
    for step in 0..ROW_IN.time.as_millis() as u32 {
        let now = t0 + Duration::from_millis(u64::from(step));
        assert!(arrivals.running(now), "the window asks for frames while a row comes in");
        let clear = arrivals.clear_of(2, now).expect("on its way in");
        assert!((0.0..=1.0).contains(&clear) && clear + 1e-4 >= last, "{clear} after {last}");
        last = clear;
    }
    let over = t0 + ROW_IN.time;
    assert_eq!((arrivals.clear_of(2, over), arrivals.running(over)), (None, false), "over: whole, and no more frames asked for");
    // A pass that comes after it is over drops the change: scrolling away and back much later draws the row as any other.
    arrivals.pass(&[1, 2], over + Duration::from_secs(60), true);
    assert_eq!(arrivals.clear_of(2, over + Duration::from_secs(60)), None);
}

#[test]
fn a_later_change_begins_its_own_fade_and_does_not_cut_the_one_before() {
    let t0 = Instant::now();
    let mut arrivals = Arrivals::default();
    arrivals.pass(&[1], t0, true);
    arrivals.pass(&[1, 2], t0, true);
    let half = t0 + ROW_IN.time / 2;
    let second_before = arrivals.clear_of(2, half).expect("the first change is half done");
    arrivals.pass(&[1, 2, 3], half, true);
    assert_eq!(arrivals.clear_of(2, half), Some(second_before), "the next change leaves the fade of the first where it was");
    assert_eq!(arrivals.clear_of(3, half), Some(0.0), "and begins its own from nothing");
    let later = half + ROW_IN.time / 4;
    let (a, b) = (arrivals.clear_of(2, later).expect("still on"), arrivals.clear_of(3, later).expect("on its way"));
    assert!(a > second_before && b > 0.0 && a > b, "the first goes on and is ahead of the second: {a} {b}");
    let first_over = t0 + ROW_IN.time;
    assert_eq!(arrivals.clear_of(2, first_over), None, "the first ends on its own start");
    assert!(arrivals.clear_of(3, first_over).is_some(), "while the second is still on its way");
}

#[test]
fn no_row_fades_in_where_motion_is_not_wanted_and_a_tab_that_came_unseen_is_not_one_later() {
    let t0 = Instant::now();
    let mut arrivals = Arrivals::default();
    arrivals.pass(&[1], t0, false);
    arrivals.pass(&[1, 2], t0, false);
    assert_eq!((arrivals.clear_of(2, t0), arrivals.running(t0)), (None, false), "motion is not wanted: the row is whole at once");
    arrivals.pass(&[1, 2], t0 + Duration::from_secs(1), true);
    assert_eq!(arrivals.clear_of(2, t0 + Duration::from_secs(1)), None, "and when motion is wanted again the tab is one that the list knows");
    arrivals.pass(&[1, 2, 3], t0 + Duration::from_secs(2), true);
    assert!(arrivals.clear_of(3, t0 + Duration::from_secs(2)).is_some(), "a tab that comes now does fade in");
    arrivals.pass(&[1, 3], t0 + Duration::from_secs(2), true);
    assert!(arrivals.clear_of(3, t0 + Duration::from_secs(2)).is_some(), "a row that stays in the list goes on");
}

#[test]
fn a_closed_row_is_kept_until_its_fade_ends_and_goes_with_the_last_of_its_moves() {
    assert!(LEAVING >= ROW_OUT.time && LEAVING >= ROW_GLIDE.time, "the picture is not let go of before its fade or the glide of the rows under it is over");
    assert_eq!(going(Duration::ZERO), Some(Going { room: 1.0, clear: 1.0 }), "at the moment it is closed it is as it was");
    assert_eq!(going(LEAVING), None, "and it is let go of when the later move ends");
    let (mut room, mut clear) = (1.0_f32, 1.0_f32);
    for step in 0..LEAVING.as_millis() as u64 {
        let age = Duration::from_millis(step);
        let now = going(age).expect("kept while the moves go on");
        assert!(now.room <= room + 1e-4 && now.clear <= clear + 1e-4, "it only goes: {now:?} after {room} {clear}");
        if age < ROW_OUT.time {
            assert!(now.clear > 0.0, "the picture is there, fading, until its own fade ends: {age:?}");
        }
        (room, clear) = (now.room, now.clear);
    }
    assert!(room >= 0.0 && clear >= 0.0, "and what is left of it never goes below nothing: {room} {clear}");
}

#[test]
fn a_pass_over_a_list_of_tens_of_thousands_of_tabs_is_made_in_a_moment_and_still_names_the_ones_that_came() {
    // The tabs of the pass before were a list that each tab of this one was looked up in: 60 000 tabs were some two billion comparisons in a frame (each of the tabs scans half of the list), and a
    // frame is every one of them. A set is looked in once for each tab: a few milliseconds, where the list took seconds.
    let t0 = Instant::now();
    let mut arrivals = Arrivals::default();
    let had: Vec<u64> = (0..60_000).collect();
    arrivals.pass(&had, t0, true);
    let now: Vec<u64> = (0..60_100).collect();
    let began = Instant::now();
    arrivals.pass(&now, t0, true);
    let took = began.elapsed();
    assert!(took < crate::testkit::slack_for(Duration::from_millis(250)), "a pass over 60 000 tabs took {took:?}");
    assert_eq!(arrivals.clear_of(60_050, t0), Some(0.0), "a tab that came is on its way in");
    assert_eq!(arrivals.clear_of(59_999, t0), None, "and one that was there is whole");
}
