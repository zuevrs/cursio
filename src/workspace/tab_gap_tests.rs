//! The gap that the strip opens for a carried tab (`t2`, `tab_gap.rs`): where it is, which chips it passed and how far they sit from their places.
//! The window's part (the pointer over a chip, Escape, the drop) is `tab_drag_gui.sh` and the window tests in `drag_drop_tests.rs`.

use super::glide::STRIP_GAP;
use super::tab_gap::Gap;
use crate::tabs;
use std::time::{Duration, Instant};

fn gap(from: usize) -> Gap {
    Gap::new(9, false, from, Instant::now())
}

fn pins(pinned: usize, total: usize) -> Vec<bool> {
    (0..total).map(|ix| ix < pinned).collect()
}

#[test]
fn a_gap_begins_where_the_tab_stood_and_nothing_is_off_its_place() {
    let g = gap(2);
    assert_eq!((g.at, g.was, g.from), (2, 2, 2));
    for ix in 0..5 {
        assert_eq!(g.offset(ix, tabs::GAP), 0.0, "chip {ix}");
    }
    assert!(!g.sliding(Instant::now()), "nothing has changed, so nothing slides");
}

#[test]
fn a_gap_that_goes_right_sets_the_chips_it_passed_back_to_the_right_by_its_width_and_one_space() {
    let t0 = Instant::now();
    let mut g = Gap::new(9, false, 1, t0);
    g.room = 120.0;
    assert!(g.aim(3, &pins(0, 5), t0));
    assert_eq!((g.at, g.was, g.target), (3, 1, 3));
    // The tab stood at 1; the chips at 2 and 3 are the first two of the others after it, and they stood to the right of the gap until now.
    assert_eq!(g.offset(0, tabs::GAP), 0.0);
    assert_eq!(g.offset(2, tabs::GAP), 124.0);
    assert_eq!(g.offset(3, tabs::GAP), 124.0);
    assert_eq!(g.offset(4, tabs::GAP), 0.0);
}

#[test]
fn a_gap_that_goes_left_sets_the_chips_it_passed_back_to_the_left() {
    let t0 = Instant::now();
    let mut g = Gap::new(9, false, 3, t0);
    g.room = 100.0;
    assert!(g.aim(1, &pins(0, 5), t0));
    assert_eq!((g.at, g.was), (1, 3));
    assert_eq!(g.offset(0, tabs::GAP), 0.0);
    assert_eq!(g.offset(1, tabs::GAP), -104.0);
    assert_eq!(g.offset(2, tabs::GAP), -104.0);
    assert_eq!(g.offset(4, tabs::GAP), 0.0);
}

#[test]
fn the_pointer_over_the_same_place_again_moves_nothing_and_says_so() {
    let t0 = Instant::now();
    let mut g = gap(1);
    assert!(g.aim(3, &pins(0, 5), t0));
    let changes = g.changes;
    assert!(!g.aim(3, &pins(0, 5), t0), "the gap is there already");
    assert_eq!(g.changes, changes);
}

#[test]
fn a_pinned_tab_keeps_its_gap_among_the_pinned_and_one_that_is_not_among_the_rest() {
    let t0 = Instant::now();
    // Two pinned tabs of five. The first is carried over the last chip of the row: it lands second, and no further.
    let mut g = Gap::new(9, true, 0, t0);
    assert!(g.aim(4, &pins(2, 5), t0));
    assert_eq!(g.at, 1);
    assert_eq!(g.target, 4, "the chip that is under the pointer is the one a drop names");
    // The last tab carried over the first chip lands first among the others, not among the pinned.
    let mut g = Gap::new(9, false, 4, t0);
    assert!(g.aim(0, &pins(2, 5), t0));
    assert_eq!(g.at, 2);
}

#[test]
fn closing_goes_back_to_where_the_tab_stood_and_a_gap_that_never_left_has_nothing_to_close() {
    let t0 = Instant::now();
    let mut g = gap(2);
    assert!(!g.close(t0), "it never left: there is nothing to slide back");
    assert!(g.aim(4, &pins(0, 5), t0));
    assert!(g.close(t0));
    assert_eq!((g.at, g.was, g.closing), (2, 4, true));
}

#[test]
fn the_chips_are_on_their_way_for_the_time_of_the_move_and_no_longer() {
    let t0 = Instant::now();
    let mut g = gap(0);
    g.aim(2, &pins(0, 4), t0);
    assert!(g.sliding(t0));
    assert!(g.sliding(t0 + STRIP_GAP.time - Duration::from_millis(1)));
    assert!(!g.sliding(t0 + STRIP_GAP.time));
    // Out of the gap's hands it ends exactly: 1 at the end, 0 at the start.
    assert_eq!(g.along(t0), 0.0);
    assert_eq!(g.along(t0 + STRIP_GAP.time), 1.0);
}

#[test]
fn the_other_tabs_are_counted_without_the_carried_one() {
    let g = gap(2);
    assert_eq!(g.among_others(0), 0);
    assert_eq!(g.among_others(1), 1);
    assert_eq!(g.among_others(3), 2);
    assert_eq!(g.among_others(4), 3);
}

/// Six tabs; the chosen are at 1, 3 and 4 (the ids 7, 9 and 8) and the one that is carried is the one at 3.
fn block_gap(t0: Instant) -> Gap {
    Gap::new(9, false, 3, t0).carrying(vec![(7, 1), (9, 3), (8, 4)])
}

#[test]
fn a_block_is_counted_out_of_the_row_and_the_gap_begins_after_the_others_that_stood_before_the_carried_tab() {
    let g = block_gap(Instant::now());
    assert_eq!((g.at, g.was), (2, 2), "tabs 0 and 2 are the others before the carried tab; tab 1 is carried with it");
    assert_eq!([0, 2, 5].map(|ix| g.among_others(ix)), [0, 1, 2], "the others are counted without all three");
    assert!(g.has(7) && g.has(8) && g.has(9) && !g.has(1), "who is carried is told by id");
    assert!(g.carries_place(1) && g.carries_place(4) && !g.carries_place(2), "and which chips leave the row by place");
    for ix in 0..6 {
        assert_eq!(g.offset(ix, tabs::GAP), 0.0, "chip {ix}: nothing is off its place yet");
    }
}

#[test]
fn a_block_carried_forward_stands_after_the_chip_it_is_over_and_one_carried_back_before_it() {
    let t0 = Instant::now();
    let mut g = block_gap(t0);
    // Over the last chip (5, after the carried one): the block lands after all three others.
    assert!(g.aim(5, &pins(0, 6), t0));
    assert_eq!((g.at, g.target), (3, 5));
    // Over the first (0, before it): the block lands before all of them.
    assert!(g.aim(0, &pins(0, 6), t0));
    assert_eq!((g.at, g.was, g.target), (0, 3, 0));
    // The chips the gap passed on its way back are the others at 0 to 2 of the others: tabs 0, 2 and 5.
    g.room = 200.0;
    assert_eq!(g.offset(0, tabs::GAP), -204.0, "tab 0 is the first of the others and was before the gap");
    assert_eq!(g.offset(2, tabs::GAP), -204.0);
    assert_eq!(g.offset(5, tabs::GAP), -204.0);
}

#[test]
fn the_chips_of_a_block_say_how_wide_they_were_one_by_one_and_the_gap_is_all_of_them_with_the_spaces_between() {
    let mut g = block_gap(Instant::now());
    assert!(g.measure(3, 60.0, tabs::GAP));
    assert!(g.measure(1, 80.0, tabs::GAP));
    assert!(!g.measure(1, 80.0, tabs::GAP), "a chip that has said it is not asked again");
    assert!(!g.measure(2, 50.0, tabs::GAP), "a chip that is not carried says nothing of the gap");
    assert!(g.measure(4, 50.0, tabs::GAP));
    assert_eq!(g.room, 60.0 + 80.0 + 50.0 + 2.0 * tabs::GAP);
    // One tab carried alone is measured as it always was.
    let mut one = gap(2);
    assert!(one.measure(2, 92.0, tabs::GAP));
    assert_eq!(one.room, 92.0);
}

#[test]
fn a_block_that_goes_back_closes_to_where_the_carried_tab_stood_among_the_others() {
    let t0 = Instant::now();
    let mut g = block_gap(t0);
    assert!(!g.close(t0), "it never left");
    assert!(g.aim(5, &pins(0, 6), t0));
    assert!(g.close(t0));
    assert_eq!((g.at, g.was, g.closing, g.target), (2, 3, true, 3));
}

#[test]
fn a_block_of_pinned_tabs_keeps_its_gap_among_the_pinned() {
    let t0 = Instant::now();
    // Three pinned tabs of six, the first two carried together: over the last chip they land after the third pinned tab at the latest, which is the first of the others.
    let mut g = Gap::new(9, true, 0, t0).carrying(vec![(9, 0), (8, 1)]);
    assert!(g.aim(5, &pins(3, 6), t0));
    assert_eq!(g.at, 1, "after the one pinned tab that stays, and not among the three that are not pinned");
}
