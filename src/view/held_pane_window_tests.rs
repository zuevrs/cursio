//! A pane that another window holds smaller than this window's space (`cede`; build108, t4) has a grid with fewer columns and rows than the
//! element lays out. What the element draws above the first row while the pane moves by the pixel, and the cell that the pointer is over, must
//! stay inside the grid the pane really has: a column or a line beyond it is a panic in the screen's own indexing, or a selection that no
//! program made.
use super::smooth_window_tests::{history, points, shift, with_smooth_pane};
use super::wheel_window_tests::Pane;
use super::*;
use gpui_kit::{TestAppContext, point, px};

/// Shows the pane the picture of another window's size twice (the first is asked about, the second is its answer) and gives that size.
fn held_smaller(cx: &mut TestAppContext, pane: &Pane) -> (u16, u16) {
    let own = cx.update(|cx| pane.terminal.read(cx).size());
    let other = (own.0.saturating_sub(30).max(20), own.1.saturating_sub(8).max(6));
    for _ in 0..2 {
        cx.update(|cx| pane.terminal.read(cx).picture_for_test(other.0, other.1, "the other window's text\r\n"));
        pane.draw(cx);
    }
    assert_eq!(cx.update(|cx| pane.terminal.read(cx).ceded()), Some(other), "the pane is held at the other window's size");
    other
}

#[gpui_kit::test]
fn the_strip_above_the_first_row_of_a_pane_held_narrower_than_its_window_is_made_of_the_columns_the_grid_has(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 3010, false, |cx, pane| {
        let other = held_smaller(cx, pane);
        assert!(history(cx, pane) > 20, "the pane has a history to open the strip on");
        points(cx, pane, 5.0);
        pane.draw(cx);
        assert!(shift(cx, pane) > 0.0, "the pane is shifted, so the strip is drawn");
        assert_eq!(cx.update(|cx| pane.terminal.read(cx).term.lock().columns()), other.0 as usize, "and the grid is still the other window's");
    });
}

#[gpui_kit::test]
fn the_pointer_beside_the_grid_of_a_held_pane_is_over_its_last_column_and_row(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 3020);
    let other = held_smaller(cx, &pane);
    let geometry = cx.update(|cx| pane.view.read(cx).geometry);
    // The right edge and the foot of the space the window has: beside the program's screen, and under it.
    let beyond = point(geometry.bounds.origin.x + geometry.bounds.size.width - px(2.0), geometry.bounds.origin.y + geometry.bounds.size.height - px(2.0));
    let (col, row) = cx.update(|cx| pane.view.read(cx).cell_at(beyond, cx));
    assert_eq!((col, row), (other.0 as usize - 1, other.1 as usize - 1), "the last cell the grid has, not the last the window has");
    let (at, _) = cx.update(|cx| pane.view.read(cx).grid_point(beyond, cx));
    assert!(at.column.0 < other.0 as usize, "{at:?}");
}
