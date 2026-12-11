//! The easing of the rows of a Thread when the pane's width changes, as arithmetic (`scroller/reflow.rs`): which rows are given a box, what the box is, how it goes to the
//! height that its row has and when it is let go, with the time and what the list says given by hand. A window draws the same (`window_tests/reflow_ease.rs`); here there is no window.

use crate::chat_ui::scroller::reflow::{Frame, MOST, Reflow};
use std::time::{Duration, Instant};

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// A frame of a pane `width` wide, `ms` after `start`, that may show a move.
fn open(start: Instant, ms: u64, width: f32) -> Frame {
    Frame { width, now: at(start, ms), moves: true, front: true, continues: true }
}

/// What the list says of the rows that were on the screen when it was last laid out: the rows 3, 4 and 5, 40, 100 and 60 points tall.
const SEEN: [(usize, f32); 3] = [(3, 40.0), (4, 100.0), (5, 60.0)];

/// A list that was laid out at 800 points, and asked for no row.
fn laid_out(start: Instant) -> Reflow {
    let mut reflow = Reflow::default();
    reflow.begin_frame(open(start, 0, 800.0), || panic!("no row is asked for before the width has changed"));
    reflow
}

/// A pane that went from 800 to 500 points at 16 ms, with `SEEN` on the screen: every row has its box.
fn changed(start: Instant) -> Reflow {
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 500.0), || SEEN.to_vec());
    reflow
}

/// A frame that goes on at the width `width` that the last frame had: no row is asked for.
fn go_on(reflow: &mut Reflow, start: Instant, ms: u64, width: f32) {
    reflow.begin_frame(open(start, ms, width), || panic!("the width has not changed"));
}

/// A change of the width gives each row that was on the screen a box as tall as the row was, and none to the rows that were not.
#[test]
fn a_change_of_the_width_gives_each_row_that_was_on_the_screen_a_box_as_tall_as_it_was() {
    let start = Instant::now();
    let mut reflow = changed(start);
    for (row, old) in SEEN {
        assert!(reflow.eases(row), "row {row} has a box");
        assert_eq!(reflow.lay(row, at(start, 16)), Some(old), "row {row} is as tall as it was in the frame that changes the pane");
    }
    assert!(!reflow.eases(2) && !reflow.eases(6), "the rows that were not on the screen have none");
    assert_eq!(reflow.lay(6, at(start, 16)), None);
}

/// Nothing is asked of the list in the first frame, while the width stands, or for a change that is only the layout's last bit.
#[test]
fn no_row_has_a_box_in_the_first_frame_or_while_the_width_stands() {
    let start = Instant::now();
    let mut reflow = Reflow::default();
    reflow.begin_frame(open(start, 0, 800.0), || panic!("the list has not been laid out yet"));
    reflow.begin_frame(open(start, 16, 800.0), || panic!("the width is the same"));
    reflow.begin_frame(open(start, 32, 800.004), || panic!("a width that near is the same"));
    assert_eq!(reflow.on_their_way(), 0);
}

/// Motion not wanted, a window that is not in front and a list that was not drawn in the frame before change the heights at once: no box, and the boxes that were are let go.
#[test]
fn a_frame_that_may_not_show_a_move_gives_no_box_and_lets_go_of_the_boxes_that_were() {
    for (moves, front, continues) in [(false, true, true), (true, false, true), (true, true, false)] {
        let start = Instant::now();
        let mut reflow = laid_out(start);
        reflow.begin_frame(Frame { moves, front, continues, ..open(start, 16, 500.0) }, || panic!("a frame that may show no move asks for no row"));
        assert_eq!(reflow.on_their_way(), 0, "motion {moves}, in front {front}, drawn before {continues}");
    }
    let start = Instant::now();
    let mut reflow = changed(start);
    assert_eq!(reflow.on_their_way(), 3);
    reflow.begin_frame(Frame { moves: false, ..open(start, 32, 450.0) }, || panic!("no row is asked for"));
    assert_eq!(reflow.on_their_way(), 0, "the boxes that were on their way are let go when motion is not wanted");
}

/// The box of a row that grows from 100 to 148 points goes from where it was to where it is over `FOLLOW_LONG` (more than a line: 120 ms), quick at first and never going back on
/// its way, ends within a hundredth of a point of the height of the row (the layout does not measure to the last bit), and is let go in the frame that finds it there.
#[test]
fn the_box_goes_from_the_old_height_to_the_new_one_in_a_tenth_of_a_second_and_a_little_more_and_ends_on_it() {
    let start = Instant::now();
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 500.0), || vec![(4, 100.0)]);
    let mut shown = Vec::new();
    let mut ended = None;
    for ms in (16..=200).step_by(17) {
        if ms > 16 {
            go_on(&mut reflow, start, ms, 500.0);
        }
        shown.push(reflow.lay(4, at(start, ms)).unwrap_or(f32::NAN));
        if !reflow.see(4, 148.0, at(start, ms)) && ended.is_none() {
            ended = Some(ms);
        }
        if ended.is_some() {
            break;
        }
    }
    eprintln!("a row of 100 points that grows to 148: {shown:.1?}");
    assert_eq!(shown[0], 100.0, "the box is as tall as the row was in the frame that changes the pane");
    assert!(shown[1] > 105.0 && shown[1] < 143.0, "17 ms after, it is on its way: {}", shown[1]);
    assert!(shown.windows(2).all(|pair| pair[1] >= pair[0]), "and never goes back: {shown:?}");
    assert!(shown.iter().all(|height| (100.0..=148.0).contains(height)), "and never goes past either end: {shown:?}");
    let ended = ended.expect("the move ends");
    assert!((120..=160).contains(&ended), "it is over in 120 ms, not at {ended} ms");
    let last = *shown.last().unwrap();
    assert!((last - 148.0).abs() <= 0.01, "and ends on the height of the row, to a hundredth of a point: {last}");
    assert!(!reflow.eases(4), "the box is let go in the frame that finds it there");
}

/// A row that shrinks goes down the same way: from 148 to 100, never back up.
#[test]
fn a_row_that_shrinks_comes_down_to_its_new_height_and_not_back_up() {
    let start = Instant::now();
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 900.0), || vec![(4, 148.0)]);
    let mut shown = Vec::new();
    for ms in (16..=200).step_by(17) {
        if ms > 16 {
            go_on(&mut reflow, start, ms, 900.0);
        }
        shown.push(reflow.lay(4, at(start, ms)).unwrap_or(f32::NAN));
        if !reflow.see(4, 100.0, at(start, ms)) {
            break;
        }
    }
    assert_eq!(shown[0], 148.0);
    assert!(shown.windows(2).all(|pair| pair[1] <= pair[0]), "it never goes back up: {shown:?}");
    let last = *shown.last().unwrap();
    assert!((last - 100.0).abs() <= 0.01, "and ends on the height of the row, to a hundredth of a point: {last}");
    assert!(!reflow.eases(4));
}

/// A row that says it is as tall as it was has nothing to move, and is let go in its first frame; one that changes by exactly `MOST` still moves, and one that changes by more is let go
/// at once with one more frame wanted, to be drawn as tall as it is.
#[test]
fn a_row_that_did_not_change_is_let_go_and_a_change_of_more_than_the_most_is_drawn_whole_in_the_next_frame() {
    let start = Instant::now();
    let mut reflow = changed(start);
    assert!(!reflow.see(3, 40.0, at(start, 16)), "a row that is as tall as it was has no move, and wants no frame");
    assert!(!reflow.eases(3), "and its box is let go");
    assert!(reflow.see(4, 100.0 + MOST, at(start, 16)), "a change of exactly the most still moves");
    assert!(reflow.eases(4));
    let mut reflow = changed(start);
    reflow.lay(5, at(start, 16));
    assert!(reflow.see(5, 60.0 + MOST + 1.0, at(start, 16)), "a change of more than the most wants a frame to be drawn whole");
    assert!(!reflow.eases(5), "and its box is let go at once");
}

/// Whichever row asks first asks for the frame; the others do not ask again in that frame, and the next frame asks again.
#[test]
fn a_frame_is_asked_for_once_in_a_frame() {
    let start = Instant::now();
    let mut reflow = changed(start);
    assert!(reflow.see(3, 80.0, at(start, 16)), "the first row that moves asks for the next frame");
    assert!(!reflow.see(4, 148.0, at(start, 16)), "the second does not ask again");
    assert!(!reflow.see(5, 100.0, at(start, 16)), "nor the third");
    go_on(&mut reflow, start, 33, 500.0);
    assert!(reflow.see(3, 80.0, at(start, 33)), "and the next frame asks again");
}

/// A row that was not drawn in a frame left the screen on its way: it is as tall as it is from the next frame, and the rows that were drawn go on.
#[test]
fn a_row_that_left_the_screen_is_let_go_in_the_next_frame() {
    let start = Instant::now();
    let mut reflow = changed(start);
    reflow.see(3, 80.0, at(start, 16));
    reflow.see(4, 148.0, at(start, 16));
    go_on(&mut reflow, start, 33, 500.0);
    assert!(reflow.eases(3) && reflow.eases(4), "the rows that were drawn go on");
    assert!(!reflow.eases(5), "the row that was not drawn is let go");
}

/// A new change of the width while the rows are on their way goes on from where they are: the box does not jump, and ends on the height of the row at the last width.
#[test]
fn a_change_of_the_width_on_the_way_goes_on_from_where_the_box_is() {
    let start = Instant::now();
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 500.0), || vec![(4, 100.0)]);
    reflow.lay(4, at(start, 16));
    reflow.see(4, 148.0, at(start, 16));
    go_on(&mut reflow, start, 50, 500.0);
    let on_the_way = reflow.lay(4, at(start, 50)).expect("a box");
    assert!(on_the_way > 100.0 && on_the_way < 148.0);
    reflow.see(4, 148.0, at(start, 50));
    reflow.begin_frame(open(start, 66, 450.0), || vec![(4, 148.0)]);
    let lay = reflow.lay(4, at(start, 66)).expect("the box is kept");
    assert!(lay > on_the_way && lay < 148.0, "the box goes on from where it was, and is not given the old height again: {lay} after {on_the_way}");
    assert!(reflow.see(4, 172.0, at(start, 66)), "the row is taller at the new width, and the box goes on to that");
    let first = reflow.lay(4, at(start, 66)).expect("a box");
    assert!((first - lay).abs() < 0.01, "from where it is: {first} after {lay}");
    reflow.begin_frame(open(start, 400, 450.0), || panic!("the width has not changed"));
    assert_eq!(reflow.lay(4, at(start, 400)), Some(172.0));
    assert!(!reflow.see(4, 172.0, at(start, 400)));
}

/// The rows from a place on are other rows when the list took some out or put some in there: they are let go, and the rows before it go on. A list that is started again lets go of all.
#[test]
fn rows_that_the_list_changed_are_let_go() {
    let start = Instant::now();
    let mut reflow = changed(start);
    reflow.forget_from(4);
    assert!(reflow.eases(3) && !reflow.eases(4) && !reflow.eases(5), "the rows from 4 on are let go");
    reflow.clear();
    assert_eq!(reflow.on_their_way(), 0, "and a list that is started again lets go of all");
}

/// The box answers for the change of the pane's width and for no more. While the change is young (the time of the longest move) a row may still say another height than the box was going to,
/// for it may wrap again once the first lines are laid out, and the box goes on to that from where it is; once the pane has stood still for that time, a row that says another height is
/// doing it by itself (the answer that is written at the end of the Thread, the room that the list keeps under its last row), and the box is let go: it would lag a move behind the row in every
/// frame in which the row changes, and a room that comes under the last row would sit inside it, out of the list's reckoning, until the move had gone by.
#[test]
fn a_box_is_let_go_when_the_row_says_another_height_after_the_pane_has_stood_still_for_a_move() {
    let start = Instant::now();
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 500.0), || vec![(4, 100.0)]);
    reflow.lay(4, at(start, 16));
    assert!(reflow.see(4, 154.0, at(start, 16)), "the row is taller at the new width, and the box is on its way");
    go_on(&mut reflow, start, 60, 500.0);
    reflow.lay(4, at(start, 60)).expect("a box");
    assert!(reflow.see(4, 170.0, at(start, 60)), "the change is young: the row says another height, and the box goes on to that");
    assert!(reflow.eases(4));
    go_on(&mut reflow, start, 400, 500.0);
    assert_eq!(reflow.lay(4, at(start, 400)), Some(170.0), "the move is over");
    assert!(!reflow.see(4, 208.0, at(start, 400)), "the pane has stood still for a long while and the row says another height: no frame is wanted for a box");
    assert!(!reflow.eases(4), "the box is let go, and the row is as tall as it says from the next frame");
}

/// A row that is written in while its pane's change is only just over (the end of the Thread, which gets a line in most frames) is held for the time of one move and no longer: it is
/// not held for as long as it grows.
#[test]
fn a_row_that_grows_in_every_frame_is_held_for_the_time_of_a_move_and_no_longer() {
    let start = Instant::now();
    let mut reflow = laid_out(start);
    reflow.begin_frame(open(start, 16, 500.0), || vec![(4, 100.0)]);
    let mut natural = 120.0;
    let mut held_until = None;
    for ms in (16..=700).step_by(17) {
        if ms > 16 {
            go_on(&mut reflow, start, ms, 500.0);
        }
        if reflow.lay(4, at(start, ms)).is_none() {
            held_until = Some(ms);
            break;
        }
        reflow.see(4, natural, at(start, ms));
        natural += 6.0;
    }
    let held_until = held_until.expect("the box is let go though the row goes on growing");
    assert!((130..=200).contains(&held_until), "it is let go once the time of a move has gone by since the change of the pane, not at {held_until} ms");
}
