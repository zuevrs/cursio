//! The room that a pane needs for a page to stand BESIDE the Thread that asked for it: two least widths and the gap between.
//!
//! A FILE no longer asks this. The file is read in the work panel, at the right of the tree (`card/preview.rs`, `files_view::files_split`), so it never takes room from its Thread and no
//! width of the window makes it cover one: the panel's own rule (half of the room, least `PANEL_LEAST`, given back to the panes under `PANES_LEAST`) is the only one. What this file
//! still holds is the rule of a PAGE of the Browser beside its Thread (`browser_view/pane.rs`, `browser_fits_beside`). The change that is looked at (`peek.rs`) lies over the panes and
//! does not ask it today; the next pack, which moves that change into the panel the way the file went, settles what is left of the numbers.
//!
//! The rule is two least widths and the gap between: the Thread keeps `THREAD_LEAST` (its words wrap in a column that reads, and the foot of its field keeps the model, the thinking level
//! and Send in one row), the page keeps `FILE_LEAST` (a head and a line worth reading). The pictures that set the numbers were drawn for `build9_file_beside`.

use super::*;

/// The least width the Thread keeps beside a page.
pub(super) const THREAD_LEAST: f32 = 400.0;
/// The least width a page keeps beside its Thread.
pub(super) const FILE_LEAST: f32 = 440.0;
/// The room a pane needs for a page beside its Thread: the two least widths and the gap between them.
pub(super) const BESIDE_LEAST: f32 = THREAD_LEAST + GAP + FILE_LEAST;
/// And the height: the Thread's field and a few of its rows, the page's head and a few of its lines.
pub(super) const BESIDE_LEAST_HEIGHT: f32 = 360.0;

/// Whether a pane of this size has the room for a page beside its Thread.
pub(super) fn has_room(pane: Rect) -> bool {
    pane.w >= BESIDE_LEAST && pane.h >= BESIDE_LEAST_HEIGHT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(w: f32) -> Rect {
        Rect::new(12.0, 60.0, w, 700.0)
    }

    #[test]
    fn a_pane_has_the_room_from_the_two_least_widths_and_the_gap_and_not_a_point_less() {
        assert_eq!(BESIDE_LEAST, THREAD_LEAST + GAP + FILE_LEAST);
        assert!(has_room(pane(BESIDE_LEAST)));
        assert!(!has_room(pane(BESIDE_LEAST - 1.0)));
        // A pane that is wide and low has no room either: the Thread's field and the page's head would take it all.
        assert!(!has_room(Rect::new(0.0, 0.0, 1200.0, BESIDE_LEAST_HEIGHT - 1.0)));
        assert!(has_room(Rect::new(0.0, 0.0, 1200.0, BESIDE_LEAST_HEIGHT)));
    }
}
