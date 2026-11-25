//! What the vertical list keeps of the glides of its rows from one frame to the next (`sidebar::morph` is the arithmetic of them).
//!
//! The list is drawn through `&self`, so what it keeps is in cells, as the plate's is (`PlateMemory`). Each frame the list says, for every row, which form it is in
//! (`Workspace::side_row_shape`) and is told how tall that row and the parts of it are in this frame; the row, the lines of its busy panes and the rows after it are
//! drawn at those heights, so that what lies under a row that opens slides with it.
//!
//! This is one move of the list with the fold of a heading (`list_motion.rs`) and the well of a tab's panes (`each_rows.rs`, the chevron): the height of a row in a frame is what
//! its glide says here, and a row that a fold puts away or brings back is that height cut to the fold's share; the lines of a well that opens or shuts are the lines of busy panes
//! that come and go; and the list asks for its next frame once for all of them (`Workspace::render_sidebar`, `wants_frame`).
//!
//! A row is remembered for the frame after only if the frame drew it. A row that was not drawn in the frame before (a tab just opened, a heading that was folded,
//! a list that was in the strip or away) has no memory and is at rest in its form, so nothing glides that nobody saw change.
//!
//! The lines of the busy panes of a row that has just lost them are no longer in its data, and they fade as they go: the last of them are kept with the row.

use crate::sidebar::morph::{Morph, Parts, Shape};
use crate::sidebar::Each;
use crate::widgets;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// What is kept of one row.
struct Kept {
    morph: Morph,
    /// The pass of the window (`MorphMemory::passes`) that drew it.
    seen: u64,
    /// The lines of its busy panes as they were last, drawn while they go.
    lines: Rc<Vec<Each>>,
}

/// The glides of the rows of the list, by the tab's own number.
#[derive(Default)]
pub(super) struct MorphMemory {
    rows: RefCell<HashMap<u64, Kept>>,
    /// How many times the window has been drawn (`follow_sidebar`, once for each).
    passes: Cell<u64>,
    /// Whether a row of this pass is still on its way: the window asks for another frame.
    busy: Cell<bool>,
    /// The number of the last turn of the funnel that the list has been told of (`Sidebar::swaps`).
    turns: Cell<u64>,
}

impl MorphMemory {
    /// The window is drawn once more.
    pub(super) fn pass(&self) {
        self.passes.set(self.passes.get() + 1);
        self.busy.set(false);
    }

    /// The funnel has turned the list to the other view when `serial` is not the number it was told last (`list_motion::SWAP`). That move is the fade of the whole list and moves no
    /// row (`list_motion_window_tests` pins it), so the rows take the forms they have in the other view at once, and none glides from the form it had in this one.
    pub(super) fn view_turned(&self, serial: u64) {
        if self.turns.replace(serial) != serial {
            self.rows.borrow_mut().clear();
        }
    }

    /// The row of `tab` in this frame: it is in `shape`, and has `lines` for its busy panes. It follows what the frame before left of it (`Morph::follow`) and is kept for the
    /// frame after. Asking again in the same frame says the same.
    pub(super) fn step(&self, tab: u64, shape: Shape, lines: &[Each], now: Instant) -> Parts {
        let passes = self.passes.get();
        let mut rows = self.rows.borrow_mut();
        let before = rows.remove(&tab).filter(|kept| kept.seen + 1 >= passes);
        let (morph, kept) = match before {
            Some(kept) => (Some(kept.morph), Some(kept.lines)),
            None => (None, None),
        };
        let morph = Morph::follow(morph, shape, now);
        let parts = morph.drawn(now);
        // The lines that a row has are kept for the frames in which it has none; what it kept is not copied again while it is the same.
        let lines = if lines.is_empty() {
            kept.unwrap_or_default()
        } else {
            match kept {
                Some(old) if old.as_slice() == lines => old,
                _ => Rc::new(lines.to_vec()),
            }
        };
        if parts.moving {
            self.busy.set(true);
        }
        rows.insert(tab, Kept { morph, seen: passes, lines });
        parts
    }

    /// The rows that this frame did not draw are forgotten.
    pub(super) fn sweep(&self) {
        let passes = self.passes.get();
        self.rows.borrow_mut().retain(|_, kept| kept.seen == passes);
    }

    /// Whether the window must be drawn again for a row that is on its way: motion is wanted, no script holds the clock, and some row has not come to its end. The list asks for the frame
    /// itself, together with a fold that is on its way, so that the two are one ask.
    pub(super) fn wants_frame(&self) -> bool {
        self.busy.get() && widgets::moves() && !widgets::step_mode()
    }

    /// The lines of the busy panes that the row of `tab` last had: what the group that is going is drawn from.
    pub(super) fn lines_of(&self, tab: u64) -> Rc<Vec<Each>> {
        self.rows.borrow().get(&tab).map(|kept| kept.lines.clone()).unwrap_or_default()
    }

    /// What the last frame drew of the row of `tab` at `now`: a test asks what the list did.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn parts_of(&self, tab: u64, now: Instant) -> Option<Parts> {
        self.rows.borrow().get(&tab).map(|kept| kept.morph.drawn(now))
    }
}
