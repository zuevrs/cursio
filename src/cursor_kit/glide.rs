//! The glide of a cursor (`cursor_glide`, off unless it is asked for): a cursor that moves goes from its cell to the next on the window's own ease and does not stand
//! on one and then on the other. It is arithmetic of two places and a time, so that the numbers are pinned by tests that need no window; `element.rs` draws the cursor
//! where `Cursor::glide_at` says it is, and the cursor's one task asks for a frame only while a flight is on its way.
//!
//! The ease and the times are the window's own (`design::motion`), as the fade of a blink takes `Move::COME`: the curve is the one things arrive on, and a flight takes
//! the quickest time the window has (`INSTANT`) for a step of one cell, a little more for each cell past it, and never more than `FOLLOW_LONG`'s 120 ms.

use super::FRAME;
use crate::design::motion::{self, Curve};
use std::time::{Duration, Instant};

/// A cursor that moves by more rows than this has jumped, and shows no glide: a flight down a screen is a streak across the text it crosses, and what the eye wants of
/// a move that far is where the cursor is now. Along its own row there is no such limit: a glide to the end of a line crosses one line of text and takes no more than `LONGEST`.
pub const MOST_ROWS: usize = 3;

/// How far along the row a move to another row may go and still glide. A flight from the end of a long line to the start of the next (the newline after a command, the wrap of a
/// line that is being typed) sweeps a block back across the text it leaves behind, and what the eye wants of that move is where the cursor is now; one that lands near where it was
/// (a short command, a prompt that is a few cells wide) is a short slide down.
pub const MOST_COLUMNS_BETWEEN_ROWS: usize = 8;

/// How many cells a row counts for in how far a flight goes: a cell of a terminal is about twice as tall as it is wide.
pub const ROW: f32 = 2.0;

/// The ease of a flight: the curve that things arrive on in this window.
pub const CURVE: Curve = motion::FOLLOW_LONG.curve;

/// How long a flight of one cell takes, which is the least: the quickest move of the window, so that a letter typed is followed at once.
pub const SHORTEST: Duration = motion::INSTANT;

/// How long a flight takes at the most, however far it goes: the window's longest quick move.
pub const LONGEST: Duration = motion::FOLLOW_LONG.time;

/// How much longer a flight takes for each cell that it goes past the first.
pub const PER_CELL: Duration = Duration::from_millis(5);

/// A place of the cursor on the screen, in cells: a whole number of them while it rests on a cell, and between two cells while it is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub row: f32,
    pub column: f32,
}

impl Spot {
    /// The place of a cell, given as (row, column).
    pub fn of(cell: (usize, usize)) -> Spot {
        Spot { row: cell.0 as f32, column: cell.1 as f32 }
    }
}

/// How far it is from one place to the other, in cells, a row counting for `ROW` of them.
pub fn distance(from: Spot, to: Spot) -> f32 {
    ((to.column - from.column).powi(2) + ((to.row - from.row) * ROW).powi(2)).sqrt()
}

/// How long a flight of `distance` cells takes: `SHORTEST` for one cell or less, `PER_CELL` more for each cell past the first, and never more than `LONGEST`.
pub fn time(distance: f32) -> Duration {
    // `max` and `min` give the other number where one is not a number, so a distance that is none takes the least time (a `clamp` would hand a Duration a NaN).
    #[allow(clippy::manual_clamp)]
    let past = (distance - 1.0).max(0.0).min(1_000.0);
    (SHORTEST + PER_CELL.mul_f32(past)).min(LONGEST)
}

/// Whether a move of the cursor from one cell to another glides: it is on the same row, or at most `MOST_ROWS` rows from it and at most `MOST_COLUMNS_BETWEEN_ROWS` cells along. A
/// move to the cell it is on is no move.
pub fn glides(from: (usize, usize), to: (usize, usize)) -> bool {
    let rows = from.0.abs_diff(to.0);
    from != to && rows <= MOST_ROWS && (rows == 0 || from.1.abs_diff(to.1) <= MOST_COLUMNS_BETWEEN_ROWS)
}

/// One flight of the cursor: from the place where it began to a cell, when it began and how long it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    from: Spot,
    to: (usize, usize),
    began: Instant,
    time: Duration,
}

impl Flight {
    /// A flight that begins at `now` from `from` and goes to the cell `to`. A cursor that is on a flight when its target changes begins the new one from where it is
    /// (`at`), so that nothing is queued behind the old one and the cursor does not jump to a place it was not seen at.
    pub fn begin(from: Spot, to: (usize, usize), now: Instant) -> Flight {
        Flight { from, to, began: now, time: time(distance(from, Spot::of(to))) }
    }

    /// The cell the flight goes to.
    #[cfg(test)]
    pub fn to(&self) -> (usize, usize) {
        self.to
    }

    /// How long the flight takes from its beginning to its end.
    #[cfg(test)]
    pub fn time(&self) -> Duration {
        self.time
    }

    /// Whether the flight has run its time at `now`: the cursor is on its cell.
    pub fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.began) >= self.time
    }

    /// Where the cursor is at `now`: on the straight line from where the flight began to its cell, as far along as the curve says the time is. It is where the flight began at
    /// its beginning and exactly on the cell from the end of its time on, so that a cursor never rests between two cells.
    pub fn at(&self, now: Instant) -> Spot {
        let age = now.saturating_duration_since(self.began);
        let end = Spot::of(self.to);
        if age >= self.time {
            return end;
        }
        let way = CURVE.at(age.as_secs_f32() / self.time.as_secs_f32());
        Spot { row: self.from.row + (end.row - self.from.row) * way, column: self.from.column + (end.column - self.from.column) * way }
    }

    /// How long it is from `now` to the next frame of the flight: the steps of `FRAME` counted from its beginning, and its end, so that the last frame is the one that has
    /// the cursor on its cell. None once it is over: a flight that has run its time asks for nothing.
    ///
    /// The steps are fixed by the beginning of the flight, never by the time of the frame that asks: a frame that the window draws for another reason asks for the same
    /// next time as the one before it, so it moves no timer and adds no frame (as the trail's and the flash's `next_frame` do).
    pub fn next_frame(&self, now: Instant) -> Option<Duration> {
        let age = now.saturating_duration_since(self.began);
        if age >= self.time {
            return None;
        }
        let steps = age.as_nanos() / FRAME.as_nanos() + 1;
        let step = Duration::from_nanos((steps * FRAME.as_nanos()) as u64);
        Some(step.min(self.time) - age)
    }
}
