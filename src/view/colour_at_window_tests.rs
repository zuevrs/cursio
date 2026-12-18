//! What the pane tells the sheet that edits a look about the cell that was pressed (`colour_at.rs`): the colour of the look that the program gave the cell, by what it printed
//! and not by how the cell looks, and none where the colour is the program's own.
use super::ground_window_tests::Pane;
use crate::theme::custom::edit::{Slot, Well};
use crate::theme::custom::spots::Owner;
use crate::window_spots::Found;
use gpui_kit::TestAppContext;

/// What the pane answers at the middle of the cell at this column and row of its screen.
fn at_cell(pane: &Pane, cx: &mut TestAppContext, col: usize, row: usize) -> Option<Found> {
    cx.update(|cx| {
        let view = pane.view.read(cx);
        let (origin, cell) = (view.geometry.bounds.origin, view.geometry.cell);
        let x = f32::from(origin.x) + (col as f32 + 0.5) * f32::from(cell.width);
        let y = f32::from(origin.y) + view.geometry.shift + (row as f32 + 0.5) * f32::from(cell.height);
        view.colour_at(x, y, cx)
    })
}

fn owner(pane: &Pane, cx: &mut TestAppContext, col: usize, row: usize) -> Option<Owner> {
    at_cell(pane, cx, col, row).expect("a cell of the pane").owner
}

#[gpui_kit::test]
fn a_letter_is_the_colour_of_the_look_that_the_program_gave_it(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1, false);
    // "red" at columns 0 to 2, a blank, "true" in a colour of three channels at 4 to 7, a blank, "plain" at 9 to 13, "bold" at 15 to 18 in the bright green.
    pane.print(cx, "\x1b[31mred\x1b[0m \x1b[38;2;250;10;10mtrue\x1b[0m plain \x1b[92mbold\x1b[0m\r\n");
    pane.draw(cx);
    assert_eq!(owner(&pane, cx, 0, 0), Some(Owner::Colour(Slot::Ansi(1))), "the red of the look");
    assert_eq!(owner(&pane, cx, 2, 0), Some(Owner::Colour(Slot::Ansi(1))));
    assert_eq!(owner(&pane, cx, 4, 0), None, "a colour of three channels is the program's own, however much it looks like the look's red");
    assert_eq!(owner(&pane, cx, 9, 0), Some(Owner::TEXT), "a letter that the program did not colour is the text");
    assert_eq!(owner(&pane, cx, 15, 0), Some(Owner::Colour(Slot::Ansi(10))), "the bright green");
    assert_eq!(owner(&pane, cx, 3, 0), Some(Owner::BACKGROUND), "a cell with no letter is the ground");
}

#[gpui_kit::test]
fn the_cell_under_the_cursor_is_the_cursor_and_a_ground_that_the_program_gave_is_that_colour(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 2, false);
    // A letter on a blue ground, and then the line is ended: the cursor is at the start of the next line.
    pane.print(cx, "\x1b[44mab\x1b[0m\r\n");
    pane.draw(cx);
    assert_eq!(owner(&pane, cx, 0, 0), Some(Owner::Colour(Slot::Ansi(4))), "the ground of the cell is the blue of the look");
    assert_eq!(owner(&pane, cx, 0, 1), Some(Owner::Colour(Slot::Well(Well::Cursor))), "the cursor is on top of what is under it");
}

#[gpui_kit::test]
fn a_point_beside_the_text_of_the_pane_has_no_answer_of_its_own(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 3, false);
    pane.draw(cx);
    let outside = cx.update(|cx| {
        let view = pane.view.read(cx);
        let bounds = view.geometry.bounds;
        let (x, y) = (f32::from(bounds.origin.x + bounds.size.width) + 40.0, f32::from(bounds.origin.y) + 4.0);
        view.colour_at(x, y, cx)
    });
    assert_eq!(outside, None, "the part's own colour answers there, which is the ground of the window");
    let found = at_cell(&pane, cx, 0, 0).expect("a cell");
    assert!(found.w > 0.0 && found.h > 0.0, "the cell has a box to be outlined");
}
