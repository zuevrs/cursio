//! The offset that keeps the first row of a scrolled-back pane where it is when a fold comes or goes (`long_fold::offset_keeping_top`), as
//! arithmetic on stretches: no terminal and no window (fix104 g3).

use super::long_fold::{Hidden, Screen, offset_keeping_top};

/// A grid with 3,000 lines of history over a pane of 24 rows.
const TOP: i32 = -3_000;
const FOOT: i32 = 23;
const ROWS: usize = 24;

fn stretch(first: i32, last: i32, key: u64) -> Hidden {
    Hidden { first, last, key }
}

#[test]
fn with_nothing_folded_the_offset_is_how_far_the_first_row_is_over_the_foot() {
    for first in [-2_999, -1_500, -500, -24, -23] {
        assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, first), (-first) as usize, "first row {first}");
    }
}

#[test]
fn a_fold_under_the_first_row_takes_its_lines_out_of_the_walk_but_one() {
    // The stretch is 1,001 lines and one row, so the pane reaches 1,000 lines further down than it did.
    let hidden = [stretch(-2_000, -1_000, 1)];
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -2_010), 2_010 - 1_000);
    // A first row under the fold sees nothing of it.
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -500), 500);
}

#[test]
fn a_first_row_among_the_lines_a_fold_leaves_out_is_the_row_of_the_fold() {
    let hidden = [stretch(-2_000, -1_000, 1)];
    let at_first = offset_keeping_top(&hidden, TOP, FOOT, ROWS, -2_000);
    let in_the_middle = offset_keeping_top(&hidden, TOP, FOOT, ROWS, -1_500);
    let at_last = offset_keeping_top(&hidden, TOP, FOOT, ROWS, -1_000);
    assert_eq!(at_first, in_the_middle, "the pane has the same rows for every line the fold stands for");
    assert_eq!(in_the_middle, at_last);
    // The row of the fold, then the 23 rows under it: the last of them is the line -999 + 22.
    assert_eq!(at_first, 23 + 977);
}

#[test]
fn a_fold_that_comes_gives_less_offset_and_a_fold_that_goes_gives_it_back() {
    let hidden = [stretch(-2_000, -1_000, 1)];
    let with = offset_keeping_top(&hidden, TOP, FOOT, ROWS, -2_005);
    let without = offset_keeping_top(&[], TOP, FOOT, ROWS, -2_005);
    assert!(with < without, "the pane's last row is further down the grid when the fold is in: {with} against {without}");
    assert_eq!(without, 2_005, "and with the fold gone the first row is where it was before it came: as far over the foot as its line");
}

#[test]
fn a_pane_that_has_not_its_rows_below_the_first_one_is_at_the_foot() {
    // Lines 10 to 23 are 14 rows: nothing to scroll back to from a first row there.
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, 10), 0);
    // Lines 0 to 23 are the 24 rows of the pane at the foot, which is offset 0 and not a pane that ran out.
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, 0), 0);
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, -1), 1);
}

#[test]
fn a_fold_that_leaves_the_pane_short_makes_it_the_pane_at_the_foot() {
    // The fold reaches to line 10, so 13 lines (11 to 23) are under it: from line -55 the pane is 5 rows, the row of the fold and those 13, and
    // 19 rows are not 24.
    let hidden = [stretch(-50, 10, 1)];
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -55), 0);
    // From line -60 they are 10, the row of the fold and the 13: 24 rows, which is the pane at the foot as it is drawn.
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -60), 0);
    // One line further up the pane has its 24 rows and the last line of the grid is under it.
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -61), 1);
    assert_eq!(offset_keeping_top(&hidden, TOP, FOOT, ROWS, -70), 10);
}

#[test]
fn nothing_to_count_is_the_foot() {
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, 0, -100), 0, "a pane of no rows");
    assert_eq!(offset_keeping_top(&[], 5, 4, ROWS, -100), 0, "a grid of no lines");
}

#[test]
fn a_line_that_is_not_in_the_grid_is_the_nearest_one_that_is() {
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, -9_000), (-TOP) as usize, "over the oldest line");
    assert_eq!(offset_keeping_top(&[], TOP, FOOT, ROWS, 900), 0, "under the last");
}

/// The first line that the pane's first row stands for, once the pane is scrolled to `offset`.
fn first_row_at(hidden: &[Hidden], offset: usize) -> i32 {
    Screen::new(hidden.to_vec(), TOP, FOOT, ROWS as i32 - 1 - offset as i32, ROWS).lines().expect("the pane has rows").0
}

#[test]
fn the_pane_at_the_offset_has_the_wanted_row_first_wherever_the_folds_are() {
    // Three stretches given in the wrong order, one of which overlaps another (the screen does not trust a stretch that does, and this
    // takes the same ones): the property holds for every first row, those at the ends of the stretches included.
    let hidden = [stretch(-1_500, -1_000, 2), stretch(-2_400, -2_000, 1), stretch(-1_400, -1_100, 3)];
    let kept = Screen::new(hidden.to_vec(), TOP, FOOT, 0, 0).hidden;
    assert_eq!(kept.len(), 2, "the overlapping one is not one of the folds");
    let mut firsts: Vec<i32> = (-2_990..=-30).step_by(7).collect();
    firsts.extend([-2_401, -2_400, -2_399, -2_001, -2_000, -1_999, -1_501, -1_500, -1_499, -1_001, -1_000, -999]);
    for first in firsts {
        let wanted = kept.iter().find(|stretch| stretch.holds(first)).map_or(first, |stretch| stretch.first);
        let offset = offset_keeping_top(&hidden, TOP, FOOT, ROWS, first);
        assert!(offset > 0, "first row {first} has its rows under it");
        assert_eq!(first_row_at(&hidden, offset), wanted, "the first row of the pane that was asked for at {first}");
    }
}
