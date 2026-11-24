//! The lean of a carried row (b3345, Rex Beta's way). The pill that follows the pointer while a tab is carried over the list leans like a card held at one point: the quicker the
//! pointer goes the further it leans, and it swings a little past and back when the pointer stops. This is the arithmetic of that and the state of one carry, with no window in it,
//! so that every case is a test: `HookGhost` asks for the angle each time it is drawn and turns what it paints by it, about the pointer.
//!
//! The numbers are Rex's, read from its code: the speed that is read from the pointer follows the pointer at 18 in a second, a card leans one degree for each 300 points a second
//! of that speed and never more than 4, and the angle rides a spring of a stiffness of 260 and a damping of 18 on a unit mass, which goes about 12 per cent past its end and is
//! over in about half a second. Its signs are not read from the code but from how a card behaves: it trails the pointer, so the end of it that is farthest from the hand lags.

use crate::design::springs::{Glide, Spring};
use std::time::Instant;

/// Rex's spring for the lean, in the table's numbers before its knob: `springs::SPEED` makes a stiffness four times and a damping twice what is here, which is 260 and 18.
pub const SPRING: Spring = Spring::new(65.0, 9.0);

/// How many degrees a card leans for each point a second of the pointer's speed: one for every 300.
pub const DEGREES_PER_SPEED: f32 = 1.0 / 300.0;

/// The most a card leans, in degrees, either way.
pub const MOST: f32 = 4.0;

/// How quickly the speed that is read follows the pointer's own: a reading goes `RATE` times its time of the way to what the pointer does now, and never more than all of it.
pub const RATE: f32 = 18.0;

/// A speed under this, in points a second, is a pointer at rest.
const STILL: f32 = 1.0;

/// The longest time that one reading of the pointer stands for, in seconds: a window that did not draw for longer was not looking, and how far the pointer went in that time is
/// not a speed.
const LONGEST: f32 = 0.1;

/// The shortest time that is read, in seconds: two draws a moment apart, with an event of the pointer between them, make a speed of what the events happened to be and not of
/// the hand, so a reading waits until it has this long to go over.
const SHORTEST: f32 = 0.002;

/// Where a card is held, as far as its own size from its middle: -1 is its left edge or its top and 1 its right edge or its bottom. It is never taken past them: a card held far
/// outside of itself leans as one held at its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub across: f32,
    pub down: f32,
}

impl Hold {
    /// A card held up and to the left of it, which is where the pointer is to the pill that follows it.
    pub const AT_ITS_CORNER: Hold = Hold { across: -1.0, down: -1.0 };
}

/// How far a card held at `hold` leans, in degrees, while the pointer goes at `speed` (right and down, in points a second). A turn clockwise on the screen is positive, and the card
/// trails: held at its left end and pulled down, its right end lags behind and is the higher. A move across the card (`speed.1` for a card that lies along a row) leans it twice as
/// far as a move along it. A speed that is not a number leans it not at all.
pub fn lean(hold: Hold, speed: (f32, f32)) -> f32 {
    let degrees = (hold.across * speed.1 - 0.5 * hold.down * speed.0) * DEGREES_PER_SPEED;
    if degrees.is_nan() { 0.0 } else { degrees.clamp(-MOST, MOST) }
}

/// Where `point` goes when a card is turned `degrees` about `pivot`: clockwise on the screen for a positive angle, the screen's own lines running down.
pub fn turned(point: (f32, f32), pivot: (f32, f32), degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (point.0 - pivot.0, point.1 - pivot.1);
    (pivot.0 + x * cos - y * sin, pivot.1 + x * sin + y * cos)
}

/// One carry: the speed that was read from the pointer and the angle on its spring.
#[derive(Clone, Debug)]
pub struct Swing {
    hold: Hold,
    /// The angle in degrees, and the lean it is going to.
    angle: Glide<1>,
    /// Where the pointer was seen last and when.
    seen: Option<(Instant, (f32, f32))>,
    /// The pointer's speed as it is read, smoothed (points a second).
    speed: (f32, f32),
}

impl Swing {
    /// A card held at `hold` that is level and at rest at `now`.
    pub fn new(hold: Hold, now: Instant) -> Swing {
        Swing { hold, angle: Glide::resting(SPRING, [0.0], now), seen: None, speed: (0.0, 0.0) }
    }

    /// Says where the card is held from now on: the place on it that the pointer has is read again in every frame, and a card that is moved by the pointer's own hand keeps it.
    pub fn hold_at(&mut self, hold: Hold) {
        self.hold = hold;
    }

    /// Reads the pointer, which is at `at` (the window's points) at `now`, and says the angle the card is at, in degrees. Where the card has come to the lean it is going to, that
    /// lean is the angle exactly.
    pub fn angle(&mut self, at: (f32, f32), now: Instant) -> f32 {
        // A pointer that is nowhere is not read at all, and the one before it stands.
        if at.0.is_finite() && at.1.is_finite() {
            match self.seen {
                None => self.seen = Some((now, at)),
                Some((then, was)) => {
                    let span = now.saturating_duration_since(then).as_secs_f32();
                    if span >= SHORTEST {
                        // A window that was not drawn for a while did not see the pointer go, so what it went is not a speed.
                        let read = if span > LONGEST { (0.0, 0.0) } else { ((at.0 - was.0) / span, (at.1 - was.1) / span) };
                        let by = (span * RATE).min(1.0);
                        self.speed = (self.speed.0 + (read.0 - self.speed.0) * by, self.speed.1 + (read.1 - self.speed.1) * by);
                        if self.speed.0.abs() < STILL && self.speed.1.abs() < STILL {
                            self.speed = (0.0, 0.0);
                        }
                        self.seen = Some((now, at));
                    }
                }
            }
        }
        self.angle.retarget([lean(self.hold, self.speed)], now);
        if self.angle.settled(now) { self.angle.target()[0] } else { self.angle.at(now)[0] }
    }

    /// Whether the window must draw again for the card to come to rest: the pointer is still read as moving, or the angle has not got to where it goes.
    pub fn wants_frame(&self, now: Instant) -> bool {
        self.speed != (0.0, 0.0) || !self.angle.settled(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn a_card_leans_one_degree_for_every_300_points_a_second_and_never_more_than_four() {
        let at_the_left = Hold { across: -1.0, down: 0.0 };
        assert!(near(lean(at_the_left, (0.0, 300.0)), -1.0));
        assert!(near(lean(at_the_left, (0.0, 600.0)), -2.0));
        assert_eq!(lean(at_the_left, (0.0, 30_000.0)), -MOST);
        assert_eq!(lean(at_the_left, (0.0, -30_000.0)), MOST);
        assert_eq!(lean(at_the_left, (0.0, f32::NAN)), 0.0);
        assert_eq!(lean(at_the_left, (0.0, 0.0)), 0.0);
        // The same number as Rex's, which has it in radians: 5.817764e-05 for each point a second.
        assert!((DEGREES_PER_SPEED.to_radians() - 5.817_764e-5).abs() < 1e-9);
    }

    #[test]
    fn a_move_along_the_card_leans_it_half_as_far_as_a_move_across_it() {
        let across = lean(Hold { across: -1.0, down: 0.0 }, (0.0, 300.0));
        let along = lean(Hold { across: 0.0, down: -1.0 }, (300.0, 0.0));
        assert!(near(across.abs(), 1.0) && near(along.abs(), 0.5), "{across} {along}");
    }

    #[test]
    fn the_card_trails_the_pointer_whichever_way_it_goes() {
        let pivot = (0.0, 0.0);
        // Held at its left end and pulled down: the far end (a point to the right of the hand) is the higher. Pulled up, the lower.
        let left = Hold { across: -1.0, down: 0.0 };
        assert!(turned((100.0, 0.0), pivot, lean(left, (0.0, 600.0))).1 < -1.0);
        assert!(turned((100.0, 0.0), pivot, lean(left, (0.0, -600.0))).1 > 1.0);
        // Held at its right end the far end is on the left, and it trails there too: pulled down, it is the higher.
        let right = Hold { across: 1.0, down: 0.0 };
        assert!(turned((-100.0, 0.0), pivot, lean(right, (0.0, 600.0))).1 < -1.0);
        // Held at its top and pulled to the right: what is below the hand lags to the left. Pulled to the left, to the right.
        let top = Hold { across: 0.0, down: -1.0 };
        assert!(turned((0.0, 30.0), pivot, lean(top, (600.0, 0.0))).0 < -0.1);
        assert!(turned((0.0, 30.0), pivot, lean(top, (-600.0, 0.0))).0 > 0.1);
        // Held at its bottom and pulled to the left: what is above the hand lags to the right.
        let bottom = Hold { across: 0.0, down: 1.0 };
        assert!(turned((0.0, -30.0), pivot, lean(bottom, (-600.0, 0.0))).0 > 0.1);
    }

    #[test]
    fn a_turn_is_about_the_pivot_and_a_whole_turn_of_zero_moves_nothing() {
        assert_eq!(turned((7.0, 3.0), (7.0, 3.0), 4.0), (7.0, 3.0), "the pivot stays");
        let (x, y) = turned((12.0, 5.0), (2.0, 5.0), 0.0);
        assert!(near(x, 12.0) && near(y, 5.0));
        // A quarter turn clockwise on the screen takes what is to the right of the pivot to below it.
        let (x, y) = turned((10.0, 0.0), (0.0, 0.0), 90.0);
        assert!(near(x, 0.0) && near(y, 10.0), "{x} {y}");
    }

    #[test]
    fn a_carry_at_rest_stays_level_and_asks_for_no_frame() {
        let t0 = Instant::now();
        let mut swing = Swing::new(Hold::AT_ITS_CORNER, t0);
        for frame in 0..30u64 {
            assert_eq!(swing.angle((100.0, 100.0), t0 + Duration::from_millis(16 * frame)), 0.0);
        }
        assert!(!swing.wants_frame(t0 + Duration::from_millis(500)));
    }

    #[test]
    fn a_carry_leans_with_the_pointer_and_comes_level_again_when_the_pointer_stops() {
        let t0 = Instant::now();
        let mut swing = Swing::new(Hold::AT_ITS_CORNER, t0);
        // The pointer goes down 10 points a frame of 16 ms, which is 625 points a second: the lean it is going to is 2.08 degrees against the clock, for the card trails the hand
        // that holds it at its upper left.
        let mut angle = 0.0;
        for frame in 0..40u64 {
            angle = swing.angle((100.0, 100.0 + 10.0 * frame as f32), t0 + Duration::from_millis(16 * frame));
        }
        assert!((-MOST..-1.0).contains(&angle), "it leans while the pointer goes: {angle}");
        assert!(swing.wants_frame(t0 + Duration::from_millis(16 * 39)), "and asks to be drawn again");
        // The pointer stops: the frames go on without it and the card comes level.
        let stopped = (100.0, 100.0 + 10.0 * 39.0);
        let mut left = false;
        for frame in 40..200u64 {
            angle = swing.angle(stopped, t0 + Duration::from_millis(16 * frame));
            left |= !swing.wants_frame(t0 + Duration::from_millis(16 * frame));
        }
        assert_eq!(angle, 0.0, "level again");
        assert!(left && !swing.wants_frame(t0 + Duration::from_millis(16 * 199)), "and it asks for no more frames");
    }

    #[test]
    fn the_spring_goes_a_little_past_what_it_is_going_to_and_comes_back() {
        let t0 = Instant::now();
        let glide = Glide::between(SPRING, [0.0], [2.0], t0);
        let peak = (0..1500u64).map(|ms| glide.at(t0 + Duration::from_millis(ms))[0]).fold(0.0f32, f32::max);
        assert!(peak > 2.1 && peak < 2.4, "a little past: {peak}");
        assert!(glide.settled(t0 + Duration::from_millis(1500)), "and over by a second and a half");
        assert!(!glide.settled(t0 + Duration::from_millis(50)));
    }

    #[test]
    fn a_pause_longer_than_a_frame_is_no_speed() {
        let t0 = Instant::now();
        let mut swing = Swing::new(Hold::AT_ITS_CORNER, t0);
        swing.angle((0.0, 0.0), t0);
        // Two seconds later the pointer is 500 points away: nothing saw it go, so nothing leans.
        assert_eq!(swing.angle((0.0, 500.0), t0 + Duration::from_secs(2)), 0.0);
        assert!(!swing.wants_frame(t0 + Duration::from_secs(2)));
    }

    #[test]
    fn a_pointer_that_is_nowhere_is_no_lean_and_a_clock_that_stands_is_no_division() {
        let t0 = Instant::now();
        let mut swing = Swing::new(Hold::AT_ITS_CORNER, t0);
        swing.angle((0.0, 0.0), t0);
        assert_eq!(swing.angle((0.0, 500.0), t0), 0.0, "the same instant is no time to have gone in");
        assert_eq!(swing.angle((f32::NAN, f32::NAN), t0 + Duration::from_millis(16)), 0.0);
        assert!(!swing.wants_frame(t0 + Duration::from_millis(16)), "and it is not a speed that goes on for ever");
    }

    #[test]
    fn two_draws_a_moment_apart_are_not_read_as_a_speed() {
        let t0 = Instant::now();
        let mut swing = Swing::new(Hold::AT_ITS_CORNER, t0);
        swing.angle((0.0, 0.0), t0);
        // Five points in fifty millionths of a second would be a hundred thousand points a second: it is the order of two events between two draws, not of a hand.
        assert_eq!(swing.angle((0.0, 5.0), t0 + Duration::from_micros(50)), 0.0);
        assert!(!swing.wants_frame(t0 + Duration::from_micros(50)));
        // The reading is made over the time that has gone since the one that stood (10 points in 16 ms), and the card begins to lean from the draw after it.
        let _ = swing.angle((0.0, 10.0), t0 + Duration::from_millis(16));
        let angle = swing.angle((0.0, 20.0), t0 + Duration::from_millis(32));
        assert!((-MOST..0.0).contains(&angle), "a reading is made once there is time to read: {angle}");
    }
}
