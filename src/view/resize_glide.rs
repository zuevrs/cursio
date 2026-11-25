//! A pane while its size is being changed (`[terminal] resize_anchors_bottom`, `resize_slides_rows` and `resize_rewrap`).
//!
//! The grid of a pane is whole rows and whole columns, and a divider that is dragged changes the pane's size by the point. Each frame the grid
//! takes the size that fits, and the screen jumps: a row is pulled out of the history at the top, or pushed into it, and a change of width wraps
//! the lines in other places. Three things make that quieter, and each is a setting:
//!
//! - `anchors`: while the pane's height changes, the last line of a shell's screen stays against the lower edge, and what the grid gains or loses
//!   at the top comes into view or goes out by the point. The grid moves its lines by whole rows (alacritty pulls them out of the history when the
//!   pane grows and pushes them in when it shrinks, so the cursor on the last row stays on the last row), the rows are drawn `offset` points lower, and the
//!   offset follows the room that is left under the last row, so the picture is the same one a frame later. When the pane has been still for `REST_AFTER` the offset eases back to nothing.
//!   A grid that pulls nothing out of a history when it grows (`Seen::pulls`: a console's, which is the grid of every pane on Windows, gains blank rows under its last line instead) has
//!   nothing for the room that a taller pane gives: there a taller pane leaves the lines on their rows, and only a shorter one is anchored.
//! - `slides`: where the lines do move on the screen (the cursor is not on the last row, or the screen is not a shell's and the grid gained rows
//!   from the history), the offset keeps the line where it was and lets go of it in `SLIDE_TAU`: the lines glide into their new places.
//! - `rewrap`: while the width is changing frame after frame, the grid takes a new width at most once in `REWRAP_EVERY` and when the pane has been still,
//!   and each time the old lines dissolve into the new in `FADE_FOR` (the picture of the frame before is painted over the new one, see `dissolve`).
//!   A single change of width, and the first of a drag, is taken at once.
//!
//! This holds arithmetic and a little state; it reads no clock of its own (the element tells it the time, which in a scripted run is the virtual
//! clock) and knows no terminal (the element tells it what the grid looks like after the frame's resize, `Seen`). With nothing on, or with
//! the offset at nothing and no width held, the drawing is what a pane that is resized without any of this draws, byte for byte.

use super::dissolve::Picture;
use crate::resize_look::{ResizeLook, ResizeRewrap};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long the size of the pane must have stood still before a drag of it is over: the offset then goes back to nothing, and a width that
/// was held is taken. A drag of a hand makes a new size at every frame, so this is a silence.
pub const REST_AFTER: Duration = Duration::from_millis(60);
/// The time in which most of the offset that is left after a drag is paid back: the ease is exponential, so three of these cover 95% (100 ms).
const EASE_TAU: Duration = Duration::from_millis(33);
/// The time in which most of a slide is paid: three of these are 135 ms.
const SLIDE_TAU: Duration = Duration::from_millis(45);
/// How often at the most the grid takes a new width while the width of the pane is changing at every frame.
pub const REWRAP_EVERY: Duration = Duration::from_millis(140);
/// How long one dissolve from the old lines to the new takes. It is shorter than `REWRAP_EVERY`, so that a dissolve is over when the next width is taken.
pub const FADE_FOR: Duration = Duration::from_millis(110);
/// Two changes of the width that come this close are one drag; a change that comes later than this after the one before is a first.
const GESTURE_GAP: Duration = Duration::from_millis(40);
/// A frame that comes later than this after the one before counts as this long, so that a window that was away does not pay everything at once.
const MOST_STEP: Duration = Duration::from_millis(50);
/// A size that differs by less than this many points from the one before is the same one.
const SAME: f32 = 0.01;
/// An offset of less than this many points is nothing.
const NEGLIGIBLE: f32 = 0.05;
/// How far above its line the rows may be drawn at the most, in rows: what a drag leaves of a fast pull is cut here, since nothing is behind it.
const MOST_UP: f32 = 2.0;

/// What the grid and the pane look like after a frame's resize, as far as the offset is concerned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The rows of the grid.
    pub rows: usize,
    /// The height of the pane's body, in points, and of one row.
    pub height: f32,
    pub cell_h: f32,
    /// The row the cursor is on, for the live screen of a pane that is not on its program's own screen; none for the others, which this leaves alone.
    pub cursor: Option<usize>,
    /// Whether the grid, made taller, pulls lines down out of its history and takes the cursor of a shell down with them. Alacritty's does; a console's does not (it has no history, and the grid of
    /// a pane on Windows is given the size as a console's is: `os_pty::resize_grid`), so there the lines stay on their rows and the rows that are gained are blank, under the last.
    pub pulls: bool,
}

impl Seen {
    /// The room under the last row, in points.
    fn slack(&self) -> f32 {
        (self.height - self.rows as f32 * self.cell_h).max(0.0)
    }
}

/// The width the grid is to have at a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    pub cols: usize,
    /// Whether a width that fits is held back for a later frame, which has to be asked for.
    pub waiting: bool,
}

#[derive(Default)]
pub struct Glide {
    look: ResizeLook,
    /// What the last frame's grid looked like.
    prev: Option<Seen>,
    /// How far below their lines the rows are drawn, in points; negative is above.
    offset: f32,
    /// Whether the offset is that of the last line held against the lower edge (and so is not paid back while the pane is dragged).
    glued: bool,
    /// When the height or the rows of the pane last changed.
    changed_at: Option<Instant>,
    /// When the offset was last worked out, which is what a decay's share is measured from.
    stepped: Option<Instant>,
    /// The width the grid was last asked to be, and the width of the pane then.
    cols: Option<usize>,
    wide: f32,
    /// When the width of the pane last changed, and how many changes in a row came within `GESTURE_GAP` of the one before.
    wide_at: Option<Instant>,
    run: u32,
    /// When the grid last took a width, and whether a width is held back now.
    taken_at: Option<Instant>,
    waiting: bool,
    /// The picture of the last frame, the one a dissolve starts from, and when that dissolve began.
    last: Option<Rc<Picture>>,
    old: Option<Rc<Picture>>,
    fade: Option<Instant>,
}

impl Glide {
    /// What the three settings say now. A change of any of them goes to whole rows and columns at once.
    pub fn set_look(&mut self, look: ResizeLook) {
        if self.look != look {
            *self = Glide { look, ..Glide::default() };
        }
    }

    /// How far below their lines the rows are drawn now, in points: nothing for a pane at rest.
    pub fn drawn(&self) -> f32 {
        self.offset
    }

    /// The width that the grid was last asked to be: what a width that is held back is held at.
    #[cfg(test)]
    pub fn held(&self) -> Option<usize> {
        self.cols
    }

    /// The width the grid is to have at the frame at `now`, for a pane `width` points wide that has room for `fits` columns. It is `fits`, except while
    /// the width of the pane changes at every frame (a divider or the edge of the window is being dragged) and `rewrap` is on: then it stays what it was
    /// until `REWRAP_EVERY` has gone by since it last changed, or the pane has been still.
    pub fn columns(&mut self, fits: usize, width: f32, now: Instant) -> Columns {
        self.waiting = false;
        let held = match self.cols {
            Some(held) if self.look.rewrap != ResizeRewrap::Off && width.is_finite() => held,
            _ => {
                self.cols = Some(fits);
                self.wide = if width.is_finite() { width } else { 0.0 };
                self.run = 0;
                return Columns { cols: fits, waiting: false };
            }
        };
        if (width - self.wide).abs() > SAME {
            let close = self.wide_at.is_some_and(|at| now.saturating_duration_since(at) <= GESTURE_GAP);
            self.run = if close { self.run + 1 } else { 1 };
            self.wide = width;
            self.wide_at = Some(now);
        }
        if fits == held {
            return Columns { cols: held, waiting: false };
        }
        let still = self.wide_at.is_none_or(|at| now.saturating_duration_since(at) >= REST_AFTER);
        let due = self.taken_at.is_none_or(|at| now.saturating_duration_since(at) >= REWRAP_EVERY);
        if self.run >= 2 && !still && !due {
            self.waiting = true;
            return Columns { cols: held, waiting: true };
        }
        // The grid takes the width that fits, and the frame before is what dissolves into it.
        self.cols = Some(fits);
        self.taken_at = Some(now);
        self.old = self.last.clone();
        self.fade = self.old.is_some().then_some(now);
        Columns { cols: fits, waiting: false }
    }

    /// How far below their lines the rows are to be drawn at the frame at `now`, once the grid has taken the frame's size (`Seen`).
    pub fn offset(&mut self, seen: Seen, now: Instant) -> f32 {
        let step = self.stepped.map_or(Duration::ZERO, |last| now.saturating_duration_since(last)).min(MOST_STEP);
        self.stepped = Some(now);
        let prev = self.prev.replace(seen);
        let usable = (self.look.anchors || self.look.slides)
            && seen.cursor.is_some()
            && seen.cell_h.is_finite()
            && seen.cell_h >= 1.0
            && seen.height.is_finite();
        if !usable {
            self.offset = 0.0;
            self.glued = false;
            self.changed_at = None;
            return 0.0;
        }
        let Some(prev) = prev else { return self.offset };
        let moved = (seen.height - prev.height).abs() > SAME || seen.rows != prev.rows;
        if moved {
            self.changed_at = Some(now);
            self.glued = false;
            if let (Some(before), Some(after)) = (prev.cursor, seen.cursor) {
                let last_row = before.saturating_add(1) == prev.rows && after.saturating_add(1) == seen.rows;
                // A grid that pulls no line down when it grows has nothing for the room that a taller pane gives: its last line stays on its row and the room is under it.
                let anchored = seen.pulls || seen.height <= prev.height + SAME;
                if self.look.anchors && last_row && anchored {
                    // The lines went with the lower edge, by whole rows in the grid and by the point in the pane: the offset is what is left.
                    self.offset += seen.slack() - prev.slack();
                    self.glued = true;
                } else if self.look.slides {
                    // The line the cursor is on moved by what the grid moved its lines: it is held where it was.
                    self.offset -= (after as f32 - before as f32) * seen.cell_h;
                }
            }
        }
        let live = self.changed_at.is_some_and(|at| now.saturating_duration_since(at) < REST_AFTER);
        let tau = if !live {
            Some(EASE_TAU)
        } else if self.glued {
            None
        } else if self.look.slides {
            Some(SLIDE_TAU)
        } else {
            Some(EASE_TAU)
        };
        if let Some(tau) = tau {
            self.offset *= (-step.as_secs_f32() / tau.as_secs_f32()).exp();
        }
        self.offset = if self.offset.is_finite() && self.offset.abs() >= NEGLIGIBLE {
            self.offset.clamp(-MOST_UP * seen.cell_h, seen.cell_h - SAME)
        } else {
            0.0
        };
        self.offset
    }

    /// Whether the pane needs another frame for what this works out: an offset to pay back, a drag that may go on, a width that is held back or a
    /// dissolve that is not over. A pane at rest asks for none.
    pub fn active(&self, now: Instant) -> bool {
        self.offset != 0.0
            || self.waiting
            || self.changed_at.is_some_and(|at| now.saturating_duration_since(at) < REST_AFTER)
            || self.fade.is_some_and(|at| now.saturating_duration_since(at) < FADE_FOR)
    }

    /// The picture the frame that was just made drew, which a dissolve at a later frame starts from.
    pub fn keep(&mut self, picture: Rc<Picture>) {
        self.last = Some(picture);
    }

    /// The old picture and how much of it is left (1 at the start of a dissolve, 0 at its end) at the frame at `now`; none when no dissolve is going.
    pub fn dissolving(&mut self, now: Instant) -> Option<(Rc<Picture>, f32)> {
        let began = self.fade?;
        let t = now.saturating_duration_since(began).as_secs_f32() / FADE_FOR.as_secs_f32();
        let old = match &self.old {
            Some(old) if t < 1.0 => Rc::clone(old),
            _ => {
                self.fade = None;
                self.old = None;
                return None;
            }
        };
        Some((old, 1.0 - t * t * (3.0 - 2.0 * t)))
    }
}
