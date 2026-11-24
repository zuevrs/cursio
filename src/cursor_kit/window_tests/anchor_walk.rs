//! Where the rows of a pane are painted when the pane is not a whole number of rows tall (`grid_anchor`, b3505, experimental). The test platform draws no picture, so what is read is what the
//! window was given to draw: the block of the cursor, which is a whole cell, is found by its fill, and its place is where the grid is. The program is told what the screen holds, and that is
//! the same for both anchors. What number `bottom` moves the rows by is `font_cells_anchor_tests.rs`; what is held here is that the window moves them by it, and that `top` is where they were.
use super::*;
use crate::config::GridAnchor;
use alacritty_terminal::grid::Dimensions;
use gpui_kit::size;

/// The window is this wide and this high, and two frames are drawn at it, as they are while an edge is dragged.
fn resize(pane: &Pane, cx: &mut TestAppContext, width: f32, height: f32) {
    cx.update_window(pane.handle, |_, window, cx| {
        window.resize(size(px(width), px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The height the grid of the pane has and the height of one cell, in points, as the last frame laid them out.
fn room(pane: &Pane, cx: &mut TestAppContext) -> (f32, f32) {
    pane.draw(cx);
    cx.update(|cx| {
        let geometry = pane.view.read(cx).geometry;
        (f32::from(geometry.bounds.size.height), f32::from(geometry.cell.height))
    })
}

/// What the height of a pane leaves under its last whole row.
fn spare_of(height: f32, cell: f32) -> f32 {
    height - (height / cell).floor() * cell
}

/// The rows and the columns that the pane's screen has: what the program is told.
fn told(pane: &Pane, cx: &mut TestAppContext) -> (usize, usize) {
    cx.update(|cx| {
        let terminal = pane.terminal.read(cx);
        let term = terminal.term.lock();
        (term.screen_lines(), term.columns())
    })
}

fn anchored(pane: &Pane, cx: &mut TestAppContext, anchor: GridAnchor) {
    cx.update(|cx| pane.view.update(cx, |view, cx| view.set_anchor(anchor, cx)));
}

/// Where the block of the cursor is painted, in points from the top of the window: the quad in the cursor's colour that is a whole cell.
fn block_y(pane: &Pane, cx: &mut TestAppContext) -> f32 {
    pane.draw(cx);
    let (_, _, w, h) = pane.cell(cx);
    let accent = pane.accent();
    cx.update_window(pane.handle, |_, window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter_map(|quad| {
                let fill = quad.background.as_solid()?;
                let (quad_w, quad_h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
                let ink = (fill.h, fill.s, fill.l) == (accent.h, accent.s, accent.l);
                (ink && near(quad_w, w) && near(quad_h, h)).then_some(quad.bounds.origin.y.0 / scale)
            })
            .next()
    })
    .expect("the window is open")
    .expect("the cursor is painted as a block of one cell")
}

/// A pane in a window that is `extra` points taller than a whole number of rows.
fn pane_with_spare(cx: &mut TestAppContext, extra: f32) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    let mut window_height = 400.0;
    resize(&pane, cx, 700.0, window_height);
    // The grid has the height of the window less what lies round it, so the height of the window is moved by what is wanted.
    let (height, cell) = room(&pane, cx);
    window_height += extra - spare_of(height, cell);
    resize(&pane, cx, 700.0, window_height);
    let (height, cell) = room(&pane, cx);
    let left = spare_of(height, cell);
    assert!((left - extra).abs() < 0.05, "the window is laid out with {extra} points to spare: {left} (the grid is {height} high, a cell {cell})");
    pane
}

#[gpui_kit::test]
fn bottom_paints_the_rows_lower_by_the_spare_height_and_top_puts_them_back(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = pane_with_spare(cx, 7.5);
    let (height, cell) = room(&pane, cx);
    let (spare, screen) = (spare_of(height, cell), told(&pane, cx));
    let top = block_y(&pane, cx);
    anchored(&pane, cx, GridAnchor::Bottom);
    let bottom = block_y(&pane, cx);
    let moved = bottom - top;
    assert!(moved > 0.0 && moved <= spare + 0.01, "the rows are lower, and by no more than the spare height: {moved} of {spare}");
    assert!(spare - moved < 1.0 + 0.01, "all of the spare height but a device pixel is above the rows now: {moved} of {spare}");
    assert_eq!(told(&pane, cx), screen, "the program is told the same size for either anchor");
    anchored(&pane, cx, GridAnchor::Top);
    assert!(near(block_y(&pane, cx), top), "top is where the rows were");
}

#[gpui_kit::test]
fn a_pane_that_is_a_whole_number_of_rows_is_painted_where_it_was_whatever_the_anchor(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // No spare height at all: the window lays out in device pixels, so a fraction of one cannot be asked of it (`font_cells_anchor_tests` holds the rounding down).
    let pane = pane_with_spare(cx, 0.0);
    let top = block_y(&pane, cx);
    anchored(&pane, cx, GridAnchor::Bottom);
    assert!(near(block_y(&pane, cx), top), "there is no height to take down, and the rows do not move");
}

#[gpui_kit::test]
fn the_anchor_goes_with_the_pane_it_is_set_on_and_a_pane_that_has_never_been_set_is_at_the_top(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = pane_with_spare(cx, 7.5);
    assert_eq!(cx.update(|cx| pane.view.read(cx).anchor), GridAnchor::Top, "a pane is at the top until it is told otherwise");
    let top = block_y(&pane, cx);
    anchored(&pane, cx, GridAnchor::Bottom);
    assert_eq!(cx.update(|cx| pane.view.read(cx).anchor), GridAnchor::Bottom);
    assert!(block_y(&pane, cx) > top, "and it is drawn lower for it, the frame after");
}
