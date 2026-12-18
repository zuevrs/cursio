//! What a cell of the pane is drawn with, for the sheet that edits a look (`window_spots`): the pane leaves a finder with its mark, and the sheet asks it at the point
//! that was pressed. The answer is read from the cell as the program set it (`theme::custom::spots::owner_of_cell`), never from the colour of a pixel.

use super::*;
use crate::theme::custom::spots::owner_of_cell;
use crate::window_spots::{Finder, Found};
use alacritty_terminal::term::cell::Flags;

impl TerminalView {
    /// The finder for the pane's mark, made only while a sheet is open that wants it. It asks the pane as it stands when the press comes, not as it was drawn.
    pub(super) fn colour_finder(&self, cx: &mut Context<Self>) -> Option<Finder> {
        crate::window_spots::watched().then(|| {
            let pane = cx.entity();
            Rc::new(move |x: f32, y: f32, cx: &App| pane.read(cx).colour_at(x, y, cx)) as Finder
        })
    }

    /// What is drawn at this point of the window, where it is a cell of the pane: the colour of the look that the cell is drawn with (none where the program chose its own),
    /// and the cell's own box. None where the point is not on the pane's text.
    pub(super) fn colour_at(&self, x: f32, y: f32, cx: &App) -> Option<Found> {
        let position = point(px(x), px(y));
        if !self.geometry.bounds.contains(&position) {
            return None;
        }
        let (col, row) = self.cell_at(position, cx);
        // Both of these hold the screen for a moment: the cell is read after they let go of it.
        let (at, _) = self.grid_point(position, cx);
        let (fg, bg, inverse, blank, on_cursor, selected) = {
            let term = self.terminal.read(cx).term.lock();
            let grid = term.grid();
            if at.line < grid.topmost_line() || at.line > grid.bottommost_line() || at.column.0 >= grid.columns() {
                return None;
            }
            let cell = &grid[at];
            let blank = cell.c == ' ' || cell.c == '\0';
            let on_cursor = term.mode().contains(TermMode::SHOW_CURSOR) && grid.cursor.point == at;
            let selected = term.selection.as_ref().and_then(|selection| selection.to_range(&term)).is_some_and(|range| range.contains(at));
            (cell.fg, cell.bg, cell.flags.contains(Flags::INVERSE), blank, on_cursor, selected)
        };
        let (cell_w, cell_h) = (f32::from(self.geometry.cell.width), f32::from(self.geometry.cell.height));
        Some(Found {
            owner: owner_of_cell(fg, bg, inverse, blank, on_cursor, selected),
            x: f32::from(self.geometry.bounds.origin.x) + col as f32 * cell_w,
            y: f32::from(self.geometry.bounds.origin.y) + self.geometry.shift + row as f32 * cell_h,
            w: cell_w,
            h: cell_h,
        })
    }
}
