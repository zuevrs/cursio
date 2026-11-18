//! A disclosure of a row that the list lays out for its overdraw only plays no move (`motion::out_of_sight`, `Disclosures::look`, b2475): nobody sees such a row ease, and the height
//! that the list keeps of it is the one of the first frame of the move, which the hand that comes to the row takes for its own (`window_tests/scroll_walks.rs`, the swipes).

use crate::chat_ui::motion::{Disclosures, out_of_sight};
use crate::widgets::Tempo;
use std::time::{Duration, Instant};

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// A line of work that was looked at shut, and pressed open 400 ms later: what a run of the Thread is when the reader comes to it a moment after.
fn pressed_open(start: Instant) -> Disclosures {
    let mut all = Disclosures::default();
    assert_eq!(all.look("fold-7", false, Tempo::OPEN, at(start, 0), true), None, "the first look is no move");
    all.touched("fold-7", at(start, 400));
    all
}

#[test]
fn a_change_that_is_first_seen_by_a_row_that_is_out_of_sight_is_drawn_as_it_is_and_is_no_move_when_the_row_comes_into_sight() {
    let start = Instant::now();
    let mut all = pressed_open(start);
    // The list lays the row out for its overdraw: it is drawn open, at once.
    assert_eq!(out_of_sight(true, || all.look("fold-7", true, Tempo::OPEN, at(start, 500), true)), None, "out of sight the change is no move");
    // A frame later the hand has brought it into sight: it is open, and nothing eases.
    assert_eq!(all.look("fold-7", true, Tempo::OPEN, at(start, 516), true), None, "in sight it is as it is, and no move begins now");
    assert_eq!(all.look("fold-7", true, Tempo::OPEN, at(start, 600), true), None, "and none after it");
    // What it does from there is a move, as it is for any row: it is shut by a press in sight a moment later.
    all.touched("fold-7", at(start, 700));
    let shut = all.look("fold-7", false, Tempo::OPEN, at(start, 716), true).expect("a change that is seen in sight is a move");
    assert!(!shut.open && shut.from > 0.99, "it goes from open to shut: {shut:?}");
}

#[test]
fn the_same_change_seen_by_a_row_in_sight_is_a_move_so_that_what_the_row_that_is_out_of_sight_leaves_out_is_the_move_and_nothing_else() {
    let start = Instant::now();
    let mut all = pressed_open(start);
    let moving = all.look("fold-7", true, Tempo::OPEN, at(start, 500), true).expect("in sight, a change a moment after the press is a move");
    assert!(moving.open && moving.from < 0.01, "it opens from shut: {moving:?}");
}

#[test]
fn a_move_that_is_on_its_way_goes_on_when_another_row_of_the_same_disclosure_is_laid_out_out_of_sight() {
    let start = Instant::now();
    let mut all = pressed_open(start);
    // The line of the run is in sight and begins the move; the rows of the run that are under the foot of the box are laid out for the overdraw in the same frame, and the next.
    let began = all.look("fold-7", true, Tempo::OPEN, at(start, 500), true).expect("the line, in sight, moves");
    let under = out_of_sight(true, || all.look("fold-7", true, Tempo::OPEN, at(start, 500), true));
    assert_eq!(under, Some(began), "a row of it that is out of sight is drawn at the same point of the same move, not whole");
    let later = all.look("fold-7", true, Tempo::OPEN, at(start, 540), true).expect("and the line goes on");
    assert_eq!(later.epoch, began.epoch, "the line's move was not cut short by the look that was out of sight");
}

#[test]
fn a_look_out_of_sight_leaves_the_state_it_found_after_it_even_where_the_row_cannot_be_made() {
    let start = Instant::now();
    let mut all = pressed_open(start);
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| out_of_sight(true, || -> u8 { panic!("a row that cannot be made") })));
    assert!(made.is_err());
    assert!(all.look("fold-7", true, Tempo::OPEN, at(start, 500), true).is_some(), "the guard is gone with the panic: a row that is in sight moves again");
    // Rows that are laid out inside one another take their own state back when each is done.
    let mut other = pressed_open(start);
    out_of_sight(true, || {
        out_of_sight(false, || assert!(other.look("fold-7", true, Tempo::OPEN, at(start, 500), true).is_some(), "the inner row is in sight"));
    });
    let mut third = pressed_open(start);
    out_of_sight(false, || out_of_sight(true, || ()));
    assert!(third.look("fold-7", true, Tempo::OPEN, at(start, 500), true).is_some(), "and the outer one is as it was");
}
