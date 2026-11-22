//! Where a pane that is carried along a row of tabs puts its tab (`pane_drop`): on a tab, or at a place before the first tab, between two of them or after the last. The answer is a function of
//! where the pointer is and where the tabs stand, so it is read here without a window, once for the chips of the strip (along x) and once for the rows of the list (along y): the same function
//! answers both. `workspace/pane_place_tests.rs` has the windows that draw the line and the gap from it and make the drop.

use super::*;

/// Three chips of a strip, 4 points apart: 20 to 100, 104 to 184 and 188 to 268.
const CHIPS: [(f32, f32); 3] = [(20.0, 100.0), (104.0, 184.0), (188.0, 268.0)];

/// Three rows of a list, one under the other with none between: 0 to 40, 40 to 80 and 80 to 124.
const ROWS: [(f32, f32); 3] = [(0.0, 40.0), (40.0, 80.0), (80.0, 124.0)];

#[test]
fn a_pointer_before_between_and_after_the_chips_of_the_strip_is_at_the_place_there() {
    assert_eq!(pane_drop(5.0, &CHIPS), PaneDrop::At(0), "before the first chip");
    assert_eq!(pane_drop(19.9, &CHIPS), PaneDrop::At(0), "just before it");
    assert_eq!(pane_drop(102.0, &CHIPS), PaneDrop::At(1), "in the gap between the first and the second");
    assert_eq!(pane_drop(186.0, &CHIPS), PaneDrop::At(2), "in the gap between the second and the third");
    assert_eq!(pane_drop(268.0, &CHIPS), PaneDrop::At(3), "where the last chip ends");
    assert_eq!(pane_drop(300.0, &CHIPS), PaneDrop::At(3), "after the last chip, on the plus or the free end");
    assert_eq!(pane_drop(10_000.0, &CHIPS), PaneDrop::At(3), "far after it");
}

#[test]
fn a_pointer_on_a_chip_is_on_it_and_a_chip_ends_where_its_gap_begins() {
    assert_eq!(pane_drop(20.0, &CHIPS), PaneDrop::On(0), "its first point is on it");
    assert_eq!(pane_drop(60.0, &CHIPS), PaneDrop::On(0));
    assert_eq!(pane_drop(99.9, &CHIPS), PaneDrop::On(0), "its last point is on it");
    assert_eq!(pane_drop(100.0, &CHIPS), PaneDrop::At(1), "the gap begins where the chip ends");
    assert_eq!(pane_drop(104.0, &CHIPS), PaneDrop::On(1), "and the next chip where the gap does");
    assert_eq!(pane_drop(230.0, &CHIPS), PaneDrop::On(2));
}

#[test]
fn a_pointer_before_between_and_after_the_rows_of_the_list_is_at_the_place_there() {
    // The list's rows touch, so the places between them are the room that the list holds open (a gap, which is a span between two rows), the room above the first and the room under the last.
    let rows = [(10.0, 50.0), (58.0, 98.0), (98.0, 138.0)];
    assert_eq!(pane_drop(4.0, &rows), PaneDrop::At(0), "above the first row");
    assert_eq!(pane_drop(30.0, &rows), PaneDrop::On(0), "on the first row");
    assert_eq!(pane_drop(54.0, &rows), PaneDrop::At(1), "in the gap that is held open between the first and the second");
    assert_eq!(pane_drop(78.0, &rows), PaneDrop::On(1));
    assert_eq!(pane_drop(98.0, &rows), PaneDrop::On(2), "rows that touch have no place between them");
    assert_eq!(pane_drop(138.0, &rows), PaneDrop::At(3), "under the last row");
    assert_eq!(pane_drop(500.0, &rows), PaneDrop::At(3), "in the room that the list leaves under its rows");
    assert_eq!(pane_drop(40.0, &ROWS), PaneDrop::On(1), "the row that begins where the one before ends");
    assert_eq!(pane_drop(124.0, &ROWS), PaneDrop::At(3));
}

#[test]
fn the_strip_and_the_list_get_the_same_answer_for_the_same_shape() {
    // The same tabs along x or along y: the answers are the same for every pointer, since the unit is the row's own.
    let along_y: Vec<(f32, f32)> = CHIPS.iter().map(|&(start, end)| (start + 1000.0, end + 1000.0)).collect();
    for pointer in [0.0, 19.0, 20.0, 50.0, 100.0, 102.0, 104.0, 150.0, 186.0, 200.0, 268.0, 400.0] {
        assert_eq!(pane_drop(pointer, &CHIPS), pane_drop(pointer + 1000.0, &along_y), "at {pointer}");
    }
}

#[test]
fn a_row_with_no_tab_is_a_place_and_the_end_of_it_is_the_number_of_tabs() {
    assert_eq!(pane_drop(0.0, &[]), PaneDrop::At(0), "no tab: the first place is the last");
    assert_eq!(pane_drop(-50.0, &[]), PaneDrop::At(0));
    assert_eq!(pane_drop(50.0, &[(0.0, 100.0)]), PaneDrop::On(0), "one tab");
    assert_eq!(pane_drop(150.0, &[(0.0, 100.0)]), PaneDrop::At(1), "after the only tab");
    for count in 0..6usize {
        let spans: Vec<(f32, f32)> = (0..count).map(|n| (n as f32 * 84.0, n as f32 * 84.0 + 80.0)).collect();
        assert_eq!(pane_drop(1e6, &spans), PaneDrop::At(count), "after {count} tabs the place is {count}");
    }
}

#[test]
fn walking_the_pointer_along_the_row_goes_through_the_places_in_the_order_of_the_row() {
    // Every tab and every place between is met once, in order: At(0), On(0), At(1), On(1), At(2), On(2), At(3).
    let mut met: Vec<PaneDrop> = Vec::new();
    for step in 0..=300 {
        let answer = pane_drop(step as f32, &CHIPS);
        if met.last() != Some(&answer) {
            met.push(answer);
        }
    }
    assert_eq!(
        met,
        vec![PaneDrop::At(0), PaneDrop::On(0), PaneDrop::At(1), PaneDrop::On(1), PaneDrop::At(2), PaneDrop::On(2), PaneDrop::At(3)],
        "the pointer goes along the row and meets places and tabs by turns"
    );
}
