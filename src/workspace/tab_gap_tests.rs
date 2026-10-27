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
