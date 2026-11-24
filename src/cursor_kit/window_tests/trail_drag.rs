//! The trail of a cursor that jumped (`cursor_trail`) while the pane's size is dragged (b4011). A pane that is made taller pulls rows of its history in above the text, and the cursor, which is on its text,
//! goes down by the rows that the grid gained: the cell it is on changes at every frame of the drag, though the program did not move it. That is no jump of the cursor, and no trail is lit for it.
use super::*;

/// The window made one row taller (a row of the pane's cell height) a frame after the last, and drawn: the grid gains one row.
fn gain_a_row(cx: &mut TestAppContext, pane: &Pane) {
    let row = cx.update(|cx| f32::from(pane.view.read(cx).geometry.cell.height));
    cx.update_window(pane.handle, |_, window, cx| {
        let now = window.viewport_size();
        window.resize(gpui_kit::size(now.width, now.height + px(row)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    pass(cx, ms(16));
    pane.draw(cx);
}

/// What the cursor leaves fading, as the pane has it now.
fn trail_now(cx: &mut TestAppContext, pane: &Pane) -> usize {
    cx.update(|cx| pane.view.read(cx).cursor.trail_at(clock(cx)).len())
}

#[gpui_kit::test]
fn the_rows_that_the_grid_gains_while_the_size_of_the_pane_is_dragged_move_the_cursor_and_light_no_trail(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.keys(cx, Keys { trail: true, ..Keys::default() });
    // A screen that is full, with history above it and the cursor on its last row: each row that the pane gains is pulled from the history, and the cursor goes down with the text.
    pane.feed(cx, &(0..300).map(|line| format!("line {line}\r\n")).collect::<String>());
    pane.draw(cx);
    // The lines that were printed moved the cursor, and that did light a trail (the program moved it); it fades within the life of a trail, and the pane is at rest after that.
    pass(cx, crate::cursor_kit::trail::LIFE + ms(40));
    pane.draw(cx);
    assert_eq!(trail_now(cx, &pane), 0, "a pane at rest holds no trail once the one of the lines that were printed has faded");
    let mut cells = Vec::new();
    let mut lit_at = Vec::new();
    for frame in 0..10 {
        gain_a_row(cx, &pane);
        cells.push(pane.cell(cx).1);
        if trail_now(cx, &pane) > 0 {
            lit_at.push(frame);
        }
    }
    cells.dedup_by(|later, earlier| (*later - *earlier).abs() < 0.01);
    assert!(cells.len() >= 4, "the cursor's cell was a different one in several frames of the drag, or there is nothing to measure: {cells:?}");
    assert!(lit_at.is_empty(), "the frames of the drag in which a trail was lit, though no program moved the cursor: {lit_at:?}");
}
