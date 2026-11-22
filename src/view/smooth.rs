//! Scrolling a pane by the pixel (`smooth_scroll`), and the soft pull past its ends (`overscroll`).
//!
//! A pane that scrolls by whole rows has one number to say where its view is: the grid's display offset. Here the view also has a
//! `shift`, how far below its row the rows are drawn: from nothing up to one row's height. The grid is told only whole rows; the shift
//! is the rest, and the element draws every row that much lower (and the row above the top one, which shows in the strip that opens).
//!
//! Three things move the shift, and each ends on a whole row:
//! - a trackpad (and the momentum the system adds to it) moves it by exactly what the fingers moved; when no event has come for
//!   `HOME_AFTER` it settles on the nearest row in `SETTLE_FOR`, so a pane is at rest within 150 ms of the last event;
//! - a wheel that steps in whole rows (`glide`): the rows are owed, and a frame pays a part of what is still owed (an exponential
//!   glide, `GLIDE_TAU`: most of it in 120 ms), so a notch is never a jump;
//! - a pull past the top or the bottom of the history (`overscroll`, a trackpad only): the pane gives less and less of what the fingers
//!   move (`pulled`), never past `MOST_PULL` points, and springs back in `SPRING_FOR` once the fingers are still.
//!
//! This holds arithmetic and a little state; it reads no clock of its own (the view tells it the time, which in a scripted run is the
//! virtual clock) and knows no terminal (the view tells it how many rows lie above and below what is shown, `Room`, and applies the
//! whole rows it gives back). With the shift at nothing the drawing is what a pane that scrolls by rows draws, byte for byte.

use std::time::{Duration, Instant};

/// How far the pane gives past the top or the bottom of the history, in points: a soft edge, never a gap that reads as a fault.
pub const MOST_PULL: f32 = 24.0;
/// How long no event of a hand may have come before the view goes to a row: events of a trackpad and of its momentum are a frame
/// apart, so this is a silence.
pub const HOME_AFTER: Duration = Duration::from_millis(50);
/// How long the view takes to settle on a row once it is still. With `HOME_AFTER` the pane is at rest in 150 ms of the last event.
pub const SETTLE_FOR: Duration = Duration::from_millis(100);
/// How long a pull takes to spring back once the hand is still. With `HOME_AFTER` it is back in 250 ms of the last event.
pub const SPRING_FOR: Duration = Duration::from_millis(200);
/// The time in which most of what a wheel step owes is paid: the glide is exponential, so three of these cover 95% (120 ms).
const GLIDE_TAU: Duration = Duration::from_millis(40);
/// A frame that comes later than this after the one before it counts as this long, so that a window that was away does not pay
/// everything at once when it is looked at again.
const MOST_STEP: Duration = Duration::from_millis(50);
/// What a glide has left that is less than this many points is paid at once.
const GLIDE_END: f32 = 0.5;
/// A shift nearer to a row than this many points is at that row: it is made so without a move to see.
const AT_REST: f32 = 0.01;

/// How many rows lie each way beyond what the pane shows, which says where the view may go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    /// Rows of the history above the top row on view: how many whole rows the view may still move back.
    pub back: usize,
    /// Rows below the bottom row on view, which is the display offset: how many whole rows it may still move forward.
    pub forward: usize,
}

/// A move of the view in one direction towards a row, or the spring of a pull back to nothing.
#[derive(Clone, Copy, Debug)]
struct Homing {
    shift_from: f32,
    shift_to: f32,
    pull_from: f32,
    began: Instant,
    length: Duration,
}

/// Where the rows of a pane are drawn, in points below where whole rows would put them, and what is left of the moves that make it
/// change. Positive is down: the rows of an older part of the history come in at the top.
#[derive(Clone, Debug, Default)]
pub struct Smooth {
    /// The part of a row that the rows are lower than their line: `0.0 <= shift < cell height`.
    shift: f32,
    /// How far a pull past an end of the history has the rows given: positive at the top (down), negative at the bottom (up).
    /// While it is not nothing, `shift` is.
    pull: f32,
    /// What a wheel's steps still owe, in points; positive is back into the history.
    pending: f32,
    /// When the last event of a hand (a trackpad or its momentum) came.
    hand: Option<Instant>,
    /// When the last frame was worked out, which is what a glide's share is measured from.
    last: Option<Instant>,
    homing: Option<Homing>,
    /// Whether a hand may pull the view past an end of the history.
    pub elastic: bool,
}

impl Smooth {
    /// How far the rows are drawn below their line, in points: negative while the view is pulled up past the live screen.
    pub fn drawn(&self) -> f32 {
        self.shift + self.pull
    }

    /// Whether anything is moving or still has to settle: the window needs a frame for each of them, and for no other reason.
    pub fn active(&self) -> bool {
        self.pending != 0.0 || self.homing.is_some() || self.shift != 0.0 || self.pull != 0.0
    }

    /// Back to whole rows at once: a program took the mouse, the person typed, the setting went off.
    pub fn reset(&mut self) {
        let elastic = self.elastic;
        *self = Smooth { elastic, ..Smooth::default() };
    }

    /// The rows the grid is to move by for a hand that moved `dy` points (positive: the content goes down, older rows come in at
    /// the top). Returns them: positive is back into the history.
    pub fn push(&mut self, dy: f32, now: Instant, cell_h: f32, room: Room) -> i32 {
        self.hand = Some(now);
        self.homing = None;
        self.last = Some(now);
        self.shift_by(dy, cell_h, room, self.elastic).0
    }

    /// Whole rows that a wheel's steps owe, in points (rows times the row's height): paid by `advance` over the frames that follow.
    pub fn glide(&mut self, owed: f32, now: Instant) {
        if !owed.is_finite() {
            return;
        }
        if !self.active() {
            self.last = Some(now);
        }
        self.homing = None;
        self.pending += owed;
    }

    /// Works the state out for the frame at `now` and returns the whole rows that the grid is to move by (positive: back into the
    /// history): what a glide pays, and the row that a settling ends on.
    pub fn advance(&mut self, now: Instant, cell_h: f32, room: Room) -> i32 {
        let step_of_time = self.last.map_or(Duration::ZERO, |last| now.saturating_duration_since(last)).min(MOST_STEP);
        self.last = Some(now);
        let mut rows = 0;
        // After a jump of the offset by some other means there may be nothing above the view to show in the strip that a shift opens.
        if room.back == 0 {
            self.shift = 0.0;
        }
        if self.pending != 0.0 {
            let step = if self.pending.abs() < GLIDE_END {
                self.pending
            } else {
                self.pending * (1.0 - (-step_of_time.as_secs_f32() / GLIDE_TAU.as_secs_f32()).exp())
            };
            self.pending -= step;
            let (moved, hit_an_end) = self.shift_by(step, cell_h, room, false);
            rows += moved;
            if hit_an_end {
                self.pending = 0.0;
            }
        }
        // What is left after the rows that were just given: how much room there is now.
        let room = Room {
            back: (room.back as i32 - rows).max(0) as usize,
            forward: (room.forward as i32 + rows).max(0) as usize,
        };
        let still = self.pending == 0.0 && self.hand.is_none_or(|at| now.saturating_duration_since(at) >= HOME_AFTER);
        if still && self.homing.is_none() && (self.shift != 0.0 || self.pull != 0.0) {
            let near_a_row = self.shift < AT_REST || cell_h - self.shift < AT_REST;
            if self.pull == 0.0 && near_a_row {
                // So near the next row that it is that row.
                if cell_h - self.shift < AT_REST && room.back > 0 {
                    rows += 1;
                }
                self.shift = 0.0;
            } else {
                let up_a_row = self.shift >= cell_h / 2.0 && room.back > 0;
                self.homing = Some(Homing {
                    shift_from: self.shift,
                    shift_to: if up_a_row { cell_h } else { 0.0 },
                    pull_from: self.pull,
                    began: now,
                    length: if self.pull != 0.0 { SPRING_FOR } else { SETTLE_FOR },
                });
            }
        }
        if let Some(homing) = self.homing {
            let t = now.saturating_duration_since(homing.began).as_secs_f32() / homing.length.as_secs_f32();
            if t >= 1.0 {
                if homing.shift_to >= cell_h && room.back > 0 {
                    rows += 1;
                }
                self.shift = 0.0;
                self.pull = 0.0;
                self.homing = None;
            } else {
                let eased = 1.0 - (1.0 - t).powi(3);
                self.shift = homing.shift_from + (homing.shift_to - homing.shift_from) * eased;
                self.pull = homing.pull_from * (1.0 - eased);
            }
        }
        rows
    }

    /// Moves the view by `dy` points, within `room`: returns the whole rows that the grid is to move by and whether an end was met.
    /// What is left past an end is a pull (when the hand may) or nothing.
    fn shift_by(&mut self, dy: f32, cell_h: f32, room: Room, pulls: bool) -> (i32, bool) {
        if !dy.is_finite() || cell_h < 1.0 {
            return (0, false);
        }
        let mut dy = dy;
        // A move away from a pull lets the pull go first, and what is left of it is an ordinary move.
        if self.pull != 0.0 && dy * self.pull < 0.0 {
            let released = dy.abs().min(self.pull.abs());
            self.pull -= released.copysign(self.pull);
            dy -= released.copysign(dy);
        }
        if dy == 0.0 {
            return (0, false);
        }
        let total = self.shift + dy;
        let mut rows = (total / cell_h).floor() as i32;
        let mut shift = total - rows as f32 * cell_h;
        if shift >= cell_h {
            // A move of more rows than a count holds is already the greatest count (the cast of a float is held to it), and the row that the rest makes does not wrap it round.
            rows = rows.saturating_add(1);
            shift -= cell_h;
        }
        let (back, forward) = (room.back as i32, room.forward as i32);
        let mut past = 0.0;
        if rows > back || (rows == back && shift > 0.0) {
            // Further back than the history goes.
            past = (rows - back) as f32 * cell_h + shift;
            rows = back;
            shift = 0.0;
        } else if rows < -forward {
            // Further on than the live screen.
            past = (rows + forward) as f32 * cell_h + shift;
            rows = -forward;
            shift = 0.0;
        }
        self.shift = shift;
        if past != 0.0 && pulls {
            self.pull = pulled(self.pull, past);
        }
        (rows, past != 0.0)
    }
}

/// How long a pull is after the fingers went `past` points further than an end of the history, when it was `pull` points long. The next
/// point of the fingers is worth `(1 - pull / MOST_PULL)^2` of a point, so the pull gives less the longer it is and never reaches
/// `MOST_PULL`; this is that law worked out whole (`24 x / (24 + x)` from nothing), so that the same move of the fingers pulls the
/// same however it is cut into events (one of 30 points is not a pull to the limit). Positive at the top, negative at the bottom, as
/// `past` is.
fn pulled(pull: f32, past: f32) -> f32 {
    let free = 1.0 - (pull.abs() / MOST_PULL).min(1.0);
    if free <= 0.0 || !past.is_finite() {
        return pull;
    }
    let free = 1.0 / (1.0 / free + past.abs() / MOST_PULL);
    (MOST_PULL * (1.0 - free)).copysign(past)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: f32 = 17.0;
    const FRAME: Duration = Duration::from_micros(16_667);

    fn room(back: usize, forward: usize) -> Room {
        Room { back, forward }
    }

    /// The position of the view in points from the bottom of the history: what has to be continuous whatever the frames do.
    struct Pane {
        state: Smooth,
        /// The display offset, which is what the grid holds: the state's rows are applied to it.
        offset: i32,
        history: i32,
        now: Instant,
    }

    impl Pane {
        fn new(offset: i32, history: i32, elastic: bool) -> Pane {
            let state = Smooth { elastic, ..Smooth::default() };
            Pane { state, offset, history, now: Instant::now() }
        }

        fn room(&self) -> Room {
            room((self.history - self.offset) as usize, self.offset as usize)
        }

        /// Where the content is, in points of history from the live screen, drawn shift included.
        fn at(&self) -> f32 {
            self.offset as f32 * CELL + self.state.drawn()
        }

        fn apply(&mut self, rows: i32) {
            self.offset += rows;
            assert!((0..=self.history).contains(&self.offset), "the grid went out of its history: {}", self.offset);
        }

        fn hand(&mut self, dy: f32) {
            let rows = self.state.push(dy, self.now, CELL, self.room());
            self.apply(rows);
        }

        fn frame(&mut self) {
            self.now += FRAME;
            let rows = self.state.advance(self.now, CELL, self.room());
            self.apply(rows);
        }

        fn frames(&mut self, until: Duration) {
            let end = self.now + until;
            while self.now < end {
                self.frame();
            }
        }

        fn at_rest(&self) -> bool {
            !self.state.active() && self.state.drawn() == 0.0
        }
    }

    #[test]
    fn a_hand_moves_the_pane_by_what_it_moved_and_the_grid_by_whole_rows() {
        let mut pane = Pane::new(5, 100, false);
        pane.hand(4.0);
        assert_eq!((pane.offset, pane.state.drawn()), (5, 4.0));
        pane.hand(14.0);
        // 18 points: one row and a point.
        assert_eq!(pane.offset, 6);
        assert!((pane.state.drawn() - 1.0).abs() < 1e-4, "{}", pane.state.drawn());
        pane.hand(-3.0);
        // Back across the row line: the row comes back, and the shift is what is left of it.
        assert_eq!(pane.offset, 5);
        assert!((pane.state.drawn() - 15.0).abs() < 1e-4, "{}", pane.state.drawn());
        assert!((pane.at() - (5.0 * CELL + 4.0 + 14.0 - 3.0)).abs() < 1e-3, "{}", pane.at());
        pane.hand(-16.0);
        // A point short of the row it was in: that row is given back as well.
        assert_eq!(pane.offset, 4);
        assert!((pane.state.drawn() - 16.0).abs() < 1e-4, "{}", pane.state.drawn());
        assert!((pane.at() - (5.0 * CELL + 4.0 + 14.0 - 3.0 - 16.0)).abs() < 1e-3, "{}", pane.at());
    }

    #[test]
    fn nothing_a_hand_does_is_a_jump() {
        let mut pane = Pane::new(40, 1000, false);
        let mut seed = 7u32;
        let mut expected = pane.at();
        for _ in 0..2000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let dy = ((seed >> 8) % 90) as f32 - 45.0;
            pane.hand(dy);
            // The ends of the history stop the hand (there is no elastic here): the view is where the hand would have it, within them.
            expected = (expected + dy).clamp(0.0, 1000.0 * CELL);
            assert!((pane.at() - expected).abs() < 0.05, "the view moved by other than the hand: {} against {}", pane.at(), expected);
            assert!((0.0..CELL).contains(&pane.state.drawn()), "shift {}", pane.state.drawn());
        }
    }

    #[test]
    fn a_pane_that_is_not_pushed_any_more_settles_on_the_nearest_row_within_150_ms() {
        for (from, row) in [(0.3, 0), (0.49, 0), (0.51, 1), (0.9, 1)] {
            let mut pane = Pane::new(10, 100, false);
            pane.hand(from * CELL);
            let last = pane.now;
            // 150 ms, and the frame that finds it so: a frame is what looks.
            while pane.now.duration_since(last) < Duration::from_millis(150) + FRAME {
                pane.frame();
            }
            assert!(pane.at_rest(), "from {from}: shift {}", pane.state.drawn());
            assert_eq!(pane.offset, 10 + row, "from {from}");
        }
    }

    #[test]
    fn settling_is_a_slide_and_never_a_jump() {
        let mut pane = Pane::new(10, 100, false);
        pane.hand(0.8 * CELL);
        let mut before = pane.at();
        let last = pane.now;
        while pane.now.duration_since(last) < Duration::from_millis(200) {
            pane.frame();
            let now = pane.at();
            // At 60 frames a second, a row is 17 points: no frame may cover a third of one.
            assert!((now - before).abs() < CELL / 3.0, "{} to {}", before, now);
            before = now;
        }
        assert!(pane.at_rest());
    }

    #[test]
    fn a_hand_that_comes_back_while_a_pane_settles_goes_on_from_where_it_was() {
        let mut pane = Pane::new(10, 100, false);
        pane.hand(0.7 * CELL);
        pane.frames(HOME_AFTER + Duration::from_millis(30));
        assert!(pane.state.homing.is_some(), "it began to settle");
        let was = pane.at();
        pane.hand(5.0);
        assert!((pane.at() - was - 5.0).abs() < 1e-3);
        assert!(pane.state.homing.is_none(), "a new event stops the settling");
    }

    #[test]
    fn the_steps_of_a_wheel_are_paid_in_frames_and_end_on_a_whole_row() {
        for rows in [1, 3, 8, -2, -7] {
            let mut pane = Pane::new(50, 1000, false);
            let start = pane.at();
            pane.state.glide(rows as f32 * CELL, pane.now);
            let mut before = start;
            let began = pane.now;
            let mut most = 0.0f32;
            while pane.state.active() {
                pane.frame();
                most = most.max((pane.at() - before).abs());
                before = pane.at();
                assert!(pane.now.duration_since(began) < Duration::from_millis(600), "{rows} rows never ended");
            }
            assert_eq!(pane.offset, 50 + rows);
            assert_eq!(pane.state.drawn(), 0.0);
            // A first frame covers a share, not the whole of it (for a step of one row the share is nearly all of the row, though).
            if rows.abs() >= 3 {
                assert!(most < rows.abs() as f32 * CELL * 0.6, "{rows} rows: the busiest frame moved {most}");
            }
        }
    }

    #[test]
    fn most_of_a_wheel_step_is_covered_in_120_ms() {
        let mut pane = Pane::new(50, 1000, false);
        pane.state.glide(4.0 * CELL, pane.now);
        pane.frames(Duration::from_millis(120));
        let covered = (pane.at() - 50.0 * CELL) / (4.0 * CELL);
        assert!((0.9..1.0).contains(&covered), "covered {covered}");
    }

    #[test]
    fn the_end_of_the_history_stops_a_wheel_and_a_hand_without_elastic() {
        let mut pane = Pane::new(98, 100, false);
        pane.state.glide(10.0 * CELL, pane.now);
        pane.frames(Duration::from_millis(600));
        assert_eq!(pane.offset, 100);
        assert!(pane.at_rest());
        pane.hand(30.0);
        assert_eq!((pane.offset, pane.state.drawn()), (100, 0.0), "no pull while it is off");
        let mut live = Pane::new(1, 100, false);
        live.hand(-40.0);
        assert_eq!((live.offset, live.state.drawn()), (0, 0.0));
    }

    #[test]
    fn the_pull_past_an_end_is_soft_and_never_longer_than_24_points() {
        for (offset, sign) in [(100, 1.0f32), (0, -1.0)] {
            let mut pane = Pane::new(offset, 100, true);
            let mut last = 0.0f32;
            for _ in 0..200 {
                pane.hand(sign * 9.0);
                let pull = pane.state.drawn() * sign;
                assert!(pull >= last - 1e-4, "the pull gives way as the hand goes on: {pull} after {last}");
                assert!(pull <= MOST_PULL + 1e-4, "{pull}");
                last = pull;
            }
            assert!(last > MOST_PULL * 0.9, "a long push takes the pull nearly to its limit: {last}");
            assert_eq!(pane.offset, offset);
        }
    }

    #[test]
    fn a_pull_is_the_same_however_the_fingers_move_is_cut_into_events() {
        // 30 points in one event, in two, in ten: the same pull, and a soft one (24 x / (24 + x) = 13.3 of 30).
        let mut ends = Vec::new();
        for events in [1, 2, 10, 30] {
            let mut pull = 0.0f32;
            for _ in 0..events {
                pull = pulled(pull, 30.0 / events as f32);
            }
            ends.push(pull);
        }
        assert!(ends.iter().all(|end| (end - ends[0]).abs() < 1e-3), "{ends:?}");
        assert!((ends[0] - 24.0 * 30.0 / 54.0).abs() < 1e-3, "{ends:?}");
        // The other way it is the same, and a pull at its limit takes nothing more.
        assert!((pulled(0.0, -30.0) + ends[0]).abs() < 1e-3);
        assert_eq!(pulled(MOST_PULL, 50.0), MOST_PULL);
        assert!(pulled(23.9, 1000.0) < MOST_PULL);
    }

    #[test]
    fn a_pull_springs_back_to_nothing_within_250_ms_and_the_pane_ends_where_it_was() {
        let mut pane = Pane::new(100, 100, true);
        for _ in 0..30 {
            pane.hand(10.0);
        }
        assert!(pane.state.drawn() > 20.0);
        let last = pane.now;
        let mut before = pane.state.drawn();
        while pane.now.duration_since(last) < Duration::from_millis(250) + FRAME {
            pane.frame();
            let now = pane.state.drawn();
            assert!(now <= before + 1e-4, "the spring goes one way: {before} then {now}");
            before = now;
        }
        assert!(pane.at_rest(), "pull {}", pane.state.drawn());
        assert_eq!(pane.offset, 100);
    }

    #[test]
    fn a_hand_that_goes_back_lets_the_pull_go_before_it_moves_the_view() {
        let mut pane = Pane::new(100, 100, true);
        for _ in 0..10 {
            pane.hand(10.0);
        }
        let pull = pane.state.drawn();
        pane.hand(-(pull + 20.0));
        assert_eq!(pane.state.pull, 0.0, "nothing is pulled any more");
        assert!((pane.at() - (100.0 * CELL - 20.0)).abs() < 1e-3, "the rest of the move was an ordinary one: {}", pane.at());
    }

    #[test]
    fn a_pull_at_the_live_screen_moves_the_rows_up_and_comes_back() {
        let mut pane = Pane::new(0, 100, true);
        for _ in 0..8 {
            pane.hand(-10.0);
        }
        assert!(pane.state.drawn() < -10.0, "the rows went up: {}", pane.state.drawn());
        pane.frames(Duration::from_millis(300));
        assert!(pane.at_rest());
    }

    #[test]
    fn a_wheel_never_pulls_even_with_overscroll_on() {
        let mut pane = Pane::new(100, 100, true);
        pane.state.glide(5.0 * CELL, pane.now);
        pane.frames(Duration::from_millis(400));
        assert!(pane.at_rest());
        assert_eq!(pane.offset, 100);
    }

    #[test]
    fn a_shift_has_nothing_above_to_show_when_the_history_is_gone() {
        let mut pane = Pane::new(3, 3, false);
        pane.hand(5.0);
        assert_eq!(pane.state.drawn(), 0.0, "at the top there is no strip to open");
        let mut pane = Pane::new(2, 10, false);
        pane.hand(5.0);
        pane.history = 2;
        pane.offset = 2;
        pane.frame();
        assert_eq!(pane.state.drawn(), 0.0, "the history was cleared under a shifted view");
    }

    #[test]
    fn whatever_the_hand_and_the_wheel_do_the_pane_ends_at_rest_on_a_row() {
        let mut seed = 99u32;
        for round in 0..40 {
            let mut pane = Pane::new(30, 80, round % 2 == 0);
            for _ in 0..60 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                match (seed >> 12) % 4 {
                    0 => pane.hand(((seed >> 4) % 70) as f32 - 35.0),
                    1 => pane.state.glide((((seed >> 6) % 7) as f32 - 3.0) * CELL, pane.now),
                    _ => pane.frame(),
                }
            }
            pane.frames(Duration::from_millis(900));
            assert!(pane.at_rest(), "round {round}: {:?}", pane.state);
            assert!((0..=80).contains(&pane.offset));
        }
    }

    #[test]
    fn a_frame_that_comes_late_does_not_pay_everything_at_once() {
        let mut pane = Pane::new(50, 1000, false);
        pane.state.glide(10.0 * CELL, pane.now);
        pane.now += Duration::from_secs(5);
        let rows = pane.state.advance(pane.now, CELL, pane.room());
        pane.apply(rows);
        assert!(pane.at() - 50.0 * CELL < 10.0 * CELL, "one late frame took all of {}", pane.at() - 50.0 * CELL);
    }

    #[test]
    fn nothing_that_is_not_a_number_moves_the_view() {
        let mut pane = Pane::new(5, 10, true);
        pane.hand(f32::NAN);
        pane.hand(f32::INFINITY);
        pane.state.glide(f32::NAN, pane.now);
        assert_eq!((pane.offset, pane.state.drawn()), (5, 0.0));
        assert!(!pane.state.active());
    }

    #[test]
    fn reset_is_whole_rows_at_once_and_keeps_the_switch() {
        let mut pane = Pane::new(5, 100, true);
        pane.hand(9.0);
        pane.state.glide(CELL, pane.now);
        pane.state.reset();
        assert!(!pane.state.active());
        assert_eq!(pane.state.drawn(), 0.0);
        assert!(pane.state.elastic, "the setting is not the state's to lose");
    }
}

#[cfg(test)]
mod huge_move_tests;
