//! The arithmetic of a cursor that glides (`cursor_glide`, `glide.rs`) as data: where the cursor is on the way from one cell to the next, how long the way takes, which moves are
//! flights, and the frames that a flight asks for. What the window paints from them is `window_tests/glide_walk.rs`, and how a pane sets and ends a flight is `window_tests/glide_state.rs`.
use super::glide::{self, Flight, Spot};
use super::{FRAME, Keys};
use crate::config::TerminalConfig;
use crate::testkit::small::ms;
use std::time::{Duration, Instant};

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_keys_of_a_pane_carry_the_setting_and_say_none_where_the_file_says_nothing() {
    assert!(!Keys::default().glide, "no glide until the file asks for one");
    assert!(Keys::of(&TerminalConfig { cursor_glide: true, ..TerminalConfig::default() }).glide);
    assert!(!Keys::of(&TerminalConfig { cursor_glide: false, ..TerminalConfig::default() }).glide);
}

#[test]
fn a_flight_takes_longer_the_farther_it_goes_and_never_more_than_a_hundred_and_twenty_milliseconds() {
    assert!(glide::LONGEST <= ms(120), "the longest flight is {:?}", glide::LONGEST);
    assert!(glide::SHORTEST > Duration::ZERO && glide::SHORTEST < glide::LONGEST, "there is a least that is not nothing, and a most that is more");
    let times: Vec<Duration> = (0..=400).map(|tenths| glide::time(tenths as f32 / 10.0)).collect();
    assert!(times.windows(2).all(|pair| pair[0] <= pair[1]), "the time never falls as the distance grows");
    assert!(times.iter().all(|time| *time >= glide::SHORTEST && *time <= glide::LONGEST), "{times:?}");
    assert_eq!(times[0], glide::SHORTEST, "a step of no length is the least");
    assert_eq!(glide::time(10_000.0), glide::LONGEST, "a very long way is the most");
    assert!(glide::time(3.0) > glide::time(1.0), "and the time does grow with the distance on the way between");
    assert!(glide::time(f32::NAN) <= glide::LONGEST, "a distance that is not a number takes no more than the most");
}

#[test]
fn a_row_is_farther_than_a_column_in_how_far_a_flight_goes() {
    let from = Spot::of((4, 10));
    assert!(near(glide::distance(from, Spot::of((4, 13))), 3.0), "three cells along the row");
    assert!(near(glide::distance(from, Spot::of((5, 10))), glide::ROW), "one row down counts for a row's worth of cells");
    assert!(near(glide::distance(from, Spot::of((6, 13))), (9.0 + (2.0 * glide::ROW).powi(2)).sqrt()), "and a diagonal is the straight way between");
    assert_eq!(glide::distance(from, from), 0.0);
}

#[test]
fn a_move_glides_along_its_row_whatever_the_distance_and_down_or_up_by_a_few_rows_and_no_more() {
    assert!(glide::glides((3, 5), (3, 6)), "a letter typed");
    assert!(glide::glides((3, 5), (3, 400)), "the end of a long line, along the row");
    assert!(glide::glides((3, 5), (3 + glide::MOST_ROWS, 5)) && glide::glides((3 + glide::MOST_ROWS, 5), (3, 5)), "a few rows, either way");
    assert!(!glide::glides((3, 5), (4 + glide::MOST_ROWS, 5)) && !glide::glides((4 + glide::MOST_ROWS, 5), (3, 5)), "one more is a jump, either way");
    assert!(!glide::glides((3, 5), (3, 5)), "the cell it is on is no move");
}

/// A move to another row glides only where it lands within a few cells of where it was along the row: the newline of a short line is a short slide down, and the newline of a long one
/// would sweep a block back across the whole line, so it is the jump that it always was.
#[test]
fn a_move_to_another_row_glides_only_when_it_lands_near_where_it_was_along_the_row() {
    let near_enough = glide::MOST_COLUMNS_BETWEEN_ROWS;
    assert!(glide::glides((3, near_enough), (4, 0)), "a newline after a short line: a short slide down");
    assert!(!glide::glides((3, near_enough + 1), (4, 0)), "one cell farther along the line is a jump");
    assert!(!glide::glides((3, 40), (4, 0)), "a newline after a long line sweeps no block back across it");
    assert!(!glide::glides((3, 2), (4, 2 + near_enough + 1)) && glide::glides((3, 2), (4, 2 + near_enough)), "and the same going the other way along the row");
    assert!(glide::glides((3, 20), (4, 20)) && glide::glides((4, 20), (3, 20)), "straight up or down is the nearest there is");
    assert!(glide::glides((3, 20), (3, 20 + 4 * near_enough)), "along its own row the distance is no matter");
}

/// The time of a flight that begins at `began`, as a test stands in the middle of it.
fn at(began: Instant, after: u64) -> Instant {
    began + ms(after)
}

#[test]
fn a_flight_lies_between_its_two_cells_goes_one_way_only_and_ends_exactly_on_the_cell() {
    let began = Instant::now();
    // Right and down, left and up, along a row, along a column, and a diagonal.
    let ways = [((0, 3), (0, 4)), ((2, 40), (3, 0)), ((5, 30), (4, 2)), ((3, 8), (3, 8 + 70)), ((1, 5), (4, 5)), ((6, 6), (3, 20))];
    for (from, to) in ways {
        let flight = Flight::begin(Spot::of(from), to, began);
        let (low_row, high_row) = (from.0.min(to.0) as f32, from.0.max(to.0) as f32);
        let (low_column, high_column) = (from.1.min(to.1) as f32, from.1.max(to.1) as f32);
        assert_eq!(flight.at(began), Spot::of(from), "{from:?} to {to:?}: it begins where it was");
        let mut before = flight.at(began);
        for step in 0..=(glide::LONGEST.as_millis() as u64 + 40) {
            let now = flight.at(at(began, step));
            assert!(now.row >= low_row - 1e-4 && now.row <= high_row + 1e-4, "{from:?} to {to:?}, {step} ms: row {} is outside {low_row} to {high_row}", now.row);
            assert!(now.column >= low_column - 1e-4 && now.column <= high_column + 1e-4, "{from:?} to {to:?}, {step} ms: column {}", now.column);
            // It goes the one way along each axis and never back.
            let (drow, dcolumn) = (now.row - before.row, now.column - before.column);
            assert!(drow * (to.0 as f32 - from.0 as f32) >= -1e-4, "{from:?} to {to:?}, {step} ms: it went back along the rows");
            assert!(dcolumn * (to.1 as f32 - from.1 as f32) >= -1e-4, "{from:?} to {to:?}, {step} ms: it went back along the columns");
            before = now;
        }
        assert!(!flight.is_over(at(began, flight.time().as_millis() as u64 - 1)));
        assert!(flight.is_over(at(began, flight.time().as_millis() as u64)));
        assert_eq!(flight.at(at(began, flight.time().as_millis() as u64)), Spot::of(to), "{from:?} to {to:?}: exactly on the cell at the end of its time");
        assert_eq!(flight.at(at(began, 5_000)), Spot::of(to), "and it stays there");
    }
}

#[test]
fn a_flight_that_is_asked_about_a_time_before_it_began_is_where_it_began() {
    let began = Instant::now() + ms(1_000);
    let flight = Flight::begin(Spot::of((0, 0)), (0, 10), began);
    assert_eq!(flight.at(began - ms(300)), Spot::of((0, 0)));
    assert!(!flight.is_over(began - ms(300)));
}

#[test]
fn a_new_target_begins_from_where_the_cursor_is_with_no_jump_and_nothing_queued() {
    let began = Instant::now();
    let first = Flight::begin(Spot::of((0, 3)), (0, 40), began);
    for halfway in [1u64, 10, 25, 60, 90, glide::LONGEST.as_millis() as u64 - 1] {
        let now = at(began, halfway);
        let here = first.at(now);
        // The cursor is sent somewhere else, even back where it came from.
        for target in [(0, 3), (0, 60), (2, 41), (1, 0)] {
            let second = Flight::begin(here, target, now);
            assert_eq!(second.at(now), here, "{halfway} ms, then {target:?}: the new flight begins exactly where the old one had brought the cursor");
            let a_moment_later = second.at(now + ms(1));
            let step = glide::distance(here, a_moment_later);
            assert!(step < 6.0, "{halfway} ms, then {target:?}: a millisecond later it has moved {step} cells at the most: no jump");
            assert_eq!(second.at(now + second.time()), Spot::of(target), "and it ends on the new cell, not on the old one");
        }
    }
}

#[test]
fn the_frames_of_a_flight_are_a_frame_apart_from_its_beginning_and_the_last_is_its_end() {
    let began = Instant::now();
    let flight = Flight::begin(Spot::of((0, 3)), (0, 4), began);
    assert_eq!(flight.next_frame(began), Some(FRAME), "a frame after it began");
    assert_eq!(flight.next_frame(at(began, 5)), Some(ms(11)), "to the step, which is fixed by the beginning of the flight");
    // Taken from the start, frames come at 16, 32 ... and the last is exactly the end; then no more.
    let mut now = began;
    let mut asked = Vec::new();
    while let Some(wait) = flight.next_frame(now) {
        now += wait;
        asked.push(now.duration_since(began));
    }
    let end = flight.time();
    assert_eq!(asked.last(), Some(&end), "the last frame is the end of the flight");
    assert!(asked.windows(2).all(|pair| pair[1] - pair[0] <= FRAME && pair[1] > pair[0]), "{asked:?}");
    assert!(asked.iter().take(asked.len() - 1).all(|at| at.as_nanos() % FRAME.as_nanos() == 0), "every one before the end is on a step: {asked:?}");
    assert_eq!(flight.next_frame(at(began, end.as_millis() as u64)), None, "a flight that is over asks for nothing");
    assert_eq!(flight.next_frame(at(began, 10_000)), None);
    // A frame that was drawn for another reason, at any time, asks for the step that comes next and not one of its own: that is a time on a step, or the end.
    for time in [1u64, 7, 17, 33, 49] {
        let wait = flight.next_frame(at(began, time)).expect("a flight is on its way");
        let due = Duration::from_millis(time) + wait;
        assert!(due.as_nanos().is_multiple_of(FRAME.as_nanos()) || due == end, "{time} ms: the next frame is at {due:?}");
        assert!(wait > Duration::ZERO && due <= end);
    }
}

#[test]
fn two_frames_in_one_step_of_a_flight_ask_for_the_very_same_time() {
    let began = Instant::now();
    let flight = Flight::begin(Spot::of((0, 0)), (0, 30), began);
    // Between two steps the time that is asked for is the one time, so that a task that is asleep for it is never moved by a frame that came for another reason.
    let first = at(began, 33);
    let second = at(began, 47);
    assert_eq!(first + flight.next_frame(first).unwrap(), second + flight.next_frame(second).unwrap());
}
