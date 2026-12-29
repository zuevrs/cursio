//! The row of a window's bar, or of its first head, and where the card of a tip begins for what stands in it (`pack_head_and_bar_leftovers_1130`, row 3: the foot pack's criticism).
//!
//! A tip stands beside its element where the element is in a panel and under or over it elsewhere (`tip_spot`), by where the element is in the window. A button of the bar at the window's
//! foot is in none of the places that rule knows: its tip stood at the button's side, in the bar's row, over the buttons next to it. The window that has a bar (or heads that are its top row)
//! says each frame where that row is and where a card standing clear of its holders begins (`Workspace::note_bar_rows`, the same place that a menu of the bar begins at, `opens_from.rs`), and the
//! tip of an element whose middle is in the row stands there: on the side of the panes, never beside the element, whatever x the element is at.

use super::*;
use gpui_kit::WindowId;
use std::collections::HashMap;

/// One row of a window and where the cards of what stands in it begin, in real points from the window's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarRow {
    /// The row's first and last line: an element whose middle is between them is in it.
    pub top: f32,
    pub bottom: f32,
    /// How far across the window the row runs: a list of the tabs at a side has its own first row, whose buttons keep the tips of a panel's.
    pub from: f32,
    pub to: f32,
    /// The panes lie under the row's holders (a bar along the top, the head of a pane) and not over them (a bar at the foot).
    pub below: bool,
    /// The edge of the card that is nearest the holders: its top edge where the panes lie below, its bottom edge where they lie above.
    pub line: f32,
}

impl BarRow {
    /// Whether an element whose middle is at `(across, down)` stands in the row.
    pub fn holds(self, across: f32, down: f32) -> bool {
        down >= self.top && down < self.bottom && across >= self.from && across <= self.to
    }

    /// Where the card stands for an element drawn from `left` to `right`: on the row's line, centred on the element where it fits and against its near edge where a card as wide as the widest would not.
    fn spot(self, left: f32, right: f32, window_width: f32, wide: f32) -> Spot {
        // The menu line can still be inside the header's band. A tooltip clears the entire band.
        let (side, line) = if self.top == 0.0 {
            (TipSide::Below, self.bottom + lens(TIP_BESIDE))
        } else if self.below {
            (TipSide::Below, self.line)
        } else {
            (TipSide::Above, self.line)
        };
        Spot { side, line, along: along_width(left, right, window_width, wide) }
    }
}

thread_local! {
    // A window is one thread's, and a tip is built on it; the rows are kept by window so that two windows (one with its bar along the top and one with it at the foot) do not tell each other's.
    static ROWS: RefCell<HashMap<WindowId, Vec<BarRow>>> = RefCell::new(HashMap::new());
}

/// The rows of `window` as this frame laid them out: none where it has no bar and its heads are not the top row (a window with nothing of the kind, a settings window).
pub fn note_bar_rows(window: &Window, rows: Vec<BarRow>) {
    note(window.window_handle().window_id(), rows);
}

fn note(id: WindowId, rows: Vec<BarRow>) {
    ROWS.with(|all| {
        let mut all = all.borrow_mut();
        if rows.is_empty() {
            all.remove(&id);
        } else {
            all.insert(id, rows);
        }
    });
}

/// A window that is closed has no rows, and nothing would say so: a window that is gone never notes its rows again, and the registry would keep those of every window that the program opened
/// (`caption::pill::forget_closed_windows` calls this for each window that closes).
pub fn forget_bar_rows(window: WindowId) {
    ROWS.with(|all| all.borrow_mut().remove(&window));
}

/// Whether the registry holds rows of this window.
#[cfg(test)]
pub fn has_bar_rows(window: WindowId) -> bool {
    ROWS.with(|all| all.borrow().contains_key(&window))
}

/// The full top band also protects cards whose anchors are in the sidebar outside the band.
pub(crate) fn header_bottom(window: &Window) -> f32 {
    let id = window.window_handle().window_id();
    ROWS.with(|all| all.borrow().get(&id)
        .and_then(|rows| rows.iter().find(|row| row.top == 0.0))
        .map_or(0.0, |row| row.bottom))
}

/// The place of the card of an element drawn at `on` (left, top, width, height, in real points) in `window` of `size`, when the element stands in one of the window's rows.
pub(super) fn spot_in_row(window: &Window, on: (f32, f32, f32, f32), size: (f32, f32), wide: f32) -> Option<Spot> {
    let id = window.window_handle().window_id();
    let (across, down) = (on.0 + on.2 / 2.0, on.1 + on.3 / 2.0);
    ROWS.with(|all| all.borrow().get(&id).and_then(|rows| rows.iter().find(|row| row.holds(across, down)).map(|row| row.spot(on.0, on.0 + on.2, size.0, wide))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_element_is_in_a_row_when_its_middle_is_between_the_rows_lines() {
        let row = BarRow { top: 0.0, bottom: 46.0, from: 220.0, to: 1280.0, below: true, line: 44.0 };
        assert!(row.holds(600.0, 23.0));
        assert!(row.holds(600.0, 0.0));
        assert!(!row.holds(600.0, 46.0), "the row's foot is the first line of what is under it");
        assert!(!row.holds(600.0, 300.0));
        // A list of the tabs at the left has its own first row, and the buttons in it are not the bar's.
        assert!(!row.holds(100.0, 23.0));
    }

    #[test]
    fn the_card_of_a_button_in_a_row_stands_on_the_rows_line_on_the_side_of_the_panes_at_any_x() {
        let below = BarRow { top: 0.0, bottom: 46.0, from: 0.0, to: 1280.0, below: true, line: 44.0 };
        let above = BarRow { top: 700.0, bottom: 742.0, from: 0.0, to: 1280.0, below: false, line: 662.0 };
        for x in [10.0, 300.0, 600.0, 1200.0] {
            let spot = below.spot(x, x + 24.0, 1280.0, 240.0);
            assert_eq!((spot.side, spot.line), (TipSide::Below, below.bottom + lens(TIP_BESIDE)), "a button at {x} along the top");
            let flipped = BarRow { below: false, ..below };
            assert_eq!(flipped.spot(x, x + 24.0, 1280.0, 240.0), spot, "a top header cannot open upward");
            let spot = above.spot(x, x + 24.0, 1280.0, 240.0);
            assert_eq!((spot.side, spot.line), (TipSide::Above, 662.0), "a button at {x} at the foot");
        }
    }

    #[test]
    fn the_rows_of_a_window_that_closes_are_forgotten_and_the_rows_of_another_window_are_not() {
        let (one, two) = (WindowId::from(1), WindowId::from(2));
        let row = BarRow { top: 0.0, bottom: 46.0, from: 0.0, to: 1280.0, below: true, line: 44.0 };
        note(one, vec![row]);
        note(two, vec![row]);
        forget_bar_rows(one);
        assert!(!has_bar_rows(one), "the window that closed has no rows");
        assert!(has_bar_rows(two), "the other window keeps its own");
        forget_bar_rows(one);
        assert!(has_bar_rows(two), "a window that is forgotten twice is no trouble");
    }

    #[test]
    fn a_card_wider_than_the_room_beside_the_window_edge_lines_up_with_the_buttons_edge_and_not_out_of_the_window() {
        let row = BarRow { top: 0.0, bottom: 46.0, from: 0.0, to: 1280.0, below: true, line: 44.0 };
        // The last button of a window 1280 wide: a card 240 wide centred on it would run out, so it ends at the button's right edge.
        assert_eq!(row.spot(1232.0, 1256.0, 1280.0, 240.0).along, Along::End(1256.0));
        // One near the left edge begins at the button's left edge.
        assert_eq!(row.spot(4.0, 28.0, 1280.0, 240.0).along, Along::Start(4.0));
    }
}
