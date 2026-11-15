//! The plate of the vertical tab list (`build289_vertical_list_glide`, the owner's A841): the fill of the tab in front is ONE piece that lies under the
//! rows and glides to the row a person picks, as the rail's lit square does (`rail_ui`). It used to be the background of the row itself, so it jumped from
//! row to row and nothing showed where it had gone.
//!
//! This is the arithmetic of it, with no window in it, so that every case is a test (`plate_tests.rs`). The plate has the place of the chosen row in
//! points from the top of what the list holds, as the model counts it: the heights of the rows, the headings and the picture of a tab that was closed a
//! moment ago, never the boxes of the last frame. It is right in the first frame of a list, and the same number on every machine. A frame says which tab is
//! in front and where its row stands, and `Plate::follow` says what the plate does about it:
//!
//! - A different tab in front is a pick. The plate goes from where it is to the new row on the spring that the rail's square rides (`springs::SETTLE`),
//!   its top and its height together, so a pick between a row of 32 points and one of 46 takes the height on the way too. A second pick that comes before
//!   the first has ended turns the plate where it is and at the speed it has (`Glide::retarget`).
//! - The same tab in front with its row somewhere else is a change of layout and not a pick: a heading that folds, a tab that closes above it, a row that
//!   is put back after a drag. The plate goes with its row at once, whether it is at rest or on its way, and what it has still to go is what it had.
//!   Only a different tab glides.
//! - No tab in front, or no row for it (its heading is folded, it is gone), is no plate; the one that comes back is at rest under its row.
//!
//! Where motion is not wanted (`widgets::moves`: a scripted run, Reduce motion) `Plate::drawn` is the place of the row at once, as every move of the
//! window is; at rest the plate asks for no frame.

use crate::design::springs::{self, Glide};
use std::time::Instant;

/// Where a plate lies: points from the top of what the list holds, and how tall it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub top: f32,
    pub height: f32,
}

impl Spot {
    pub fn new(top: f32, height: f32) -> Spot {
        Spot { top, height }
    }

    fn numbers(self) -> [f32; 2] {
        [self.top, self.height]
    }

    fn of(numbers: [f32; 2]) -> Spot {
        Spot { top: numbers[0], height: numbers[1] }
    }
}

/// The plate: the tab whose row it is at, or on its way to, and the move it makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// The tab whose row the plate is at or going to.
    pub tab: u64,
    /// The move, in the places that the list had when it began.
    glide: Glide<2>,
    /// How far the list has moved the row since the move's numbers were set, in the move's own numbers. The plate is the move and this, so a row that the layout
    /// carries away takes the whole of the move with it.
    carried: [f32; 2],
}

impl Plate {
    /// A plate at rest under the row of `tab`, with nowhere to go.
    pub fn at_rest(tab: u64, row: Spot, now: Instant) -> Plate {
        Plate { tab, glide: Glide::resting(springs::SETTLE, row.numbers(), now), carried: [0.0; 2] }
    }

    /// What the plate does about a frame of the list: `before` is the plate of the frame before (none when that frame had none), `chosen` the tab in front and
    /// where its row stands now (none when no row is in front). Told the same frame twice it changes nothing, so a list that is built twice in one pass of the
    /// window is no harm.
    pub fn follow(before: Option<Plate>, chosen: Option<(u64, Spot)>, now: Instant) -> Option<Plate> {
        let (tab, row) = chosen?;
        let Some(mut plate) = before else {
            return Some(Plate::at_rest(tab, row, now));
        };
        let row = row.numbers();
        if plate.tab == tab {
            // The same tab: the row is where the list put it, and the move is only told how far that is from where it ends.
            let end = plate.glide.target();
            plate.carried = std::array::from_fn(|ix| row[ix] - end[ix]);
        } else {
            // Another tab: the move turns where it is toward the new row, as far from it as the row has been carried (none, at rest).
            plate.tab = tab;
            plate.glide.retarget(std::array::from_fn(|ix| row[ix] - plate.carried[ix]), now);
        }
        // A move that is over is the row itself: what the layout has carried is folded into it, so that the next pick begins exactly at the row.
        if plate.glide.settled(now) { Some(Plate::at_rest(tab, Spot::of(row), now)) } else { Some(plate) }
    }

    /// Where the spring has the plate at `now`, with no regard for whether motion is wanted: what a test reads (the window draws `drawn`).
    #[cfg(test)]
    pub fn at(&self, now: Instant) -> Spot {
        self.shifted(self.glide.at(now))
    }

    /// Where the plate is drawn at `now`: where the spring has it, or the row itself where motion is not wanted and once the move is over.
    pub fn drawn(&self, now: Instant) -> Spot {
        self.shifted(self.glide.drawn(now))
    }

    /// Whether the plate is on the row and has stopped, at `now`.
    pub fn settled(&self, now: Instant) -> bool {
        self.glide.settled(now)
    }

    /// Whether the window must ask for another frame: motion is wanted, no script holds the clock, and the plate is not on its row yet.
    pub fn wants_frame(&self, now: Instant) -> bool {
        self.glide.wants_frame(now)
    }

    fn shifted(&self, numbers: [f32; 2]) -> Spot {
        Spot::of(std::array::from_fn(|ix| numbers[ix] + self.carried[ix]))
    }
}

/// A plate that lies inside what the list holds, `content` points of it: its top is never above the first row and its foot never below the last. The spring takes a
/// small step past its end, and a scrolled box counts every child that it has, drawn out of the line or not, so a plate that stood out would make the list longer than
/// its rows. A list shorter than the plate shortens it.
pub fn within(spot: Spot, content: f32) -> Spot {
    let content = content.max(0.0);
    let height = spot.height.clamp(0.0, content);
    Spot { top: spot.top.clamp(0.0, content - height), height }
}
