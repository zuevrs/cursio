//! What the pointer does to the field, as arithmetic of what it did and when (the owner's video: the field answers a hand).
//!
//! The law that the video fits, read frame by frame: the lit places are RINGS that begin at the pointer's place and travel out (`engine::Ring::spark`), not a
//! patch that follows the pointer or a swell under it. One begins about every half second while the pointer moves over the pane (it must be a few points
//! from where the last began), one about every second while it rests over the pane (for a few seconds: a hand that stays is still heard from), none
//! while it is outside, and the faster it goes the stronger and the wider the ring is. The place of the pointer itself is dark once the ring has left it,
//! and nothing stays lit where the pointer rested.
//!
//! This file keeps only what the pointer has done: where it is, how fast it goes, the rings it has sent and how much of the field it holds. It reads no
//! clock and makes no frame; the pane's listeners tell it what they hear with the field's own time, and the frame asks for the wake at its time. The
//! rings it gives are told to the engine (`Field::with_wake`), which lights the cells.

use super::engine::{MAX_SPARKS, Ring, SPARK_STRENGTH, Wake, smooth};

/// The least time between two rings of the pointer's while it moves, in seconds, and the least it must be from where the last one began, in points: a hand
/// that stays on the spot or only shakes sends none of its own.
pub const BIRTH_GAP: f32 = 0.55;
pub const BIRTH_MOVE: f32 = 14.0;

/// While the pointer rests over the pane a ring is sent this many seconds after the last, for this many seconds after its last move.
pub const PING_GAP: f32 = 1.3;
pub const PING_FOR: f32 = 6.0;

/// How long the pointer takes to hold the field (the calm rings step back) and to let it go, in seconds.
pub const ENGAGE_RISE: f32 = 0.5;
pub const ENGAGE_FALL: f32 = 1.5;

/// The speed (points a second) under which a ring is the weakest, and the one over which it is the strongest, and how long the speed is remembered, in
/// seconds: a pointer reports itself ninety times a second or so, and one report alone says nothing of how fast a hand goes.
const SLOW: f32 = 150.0;
const QUICK: f32 = 900.0;
const SPEED_MEMORY: f32 = 0.08;

/// The most that the hold on the field is moved in one look, in seconds: a frame that comes after a long quiet must not take the calm rings away in a jump.
const LOOK_AT_MOST: f32 = 0.25;

/// What the pointer has done over one pane, in points from its corner and seconds of the field's clock.
#[derive(Clone, Debug)]
pub struct Track {
    /// Where the pointer is while it is over the pane, and when it last moved there.
    over: Option<(f32, f32)>,
    moved_at: f32,
    /// How fast it goes, in points a second, over a short memory.
    speed: f32,
    /// When and where the last ring was sent: none before the first.
    sent: Option<(f32, f32, f32)>,
    /// The rings that have not ended, the oldest first.
    rings: [Ring; MAX_SPARKS],
    count: usize,
    /// How much of the field the pointer holds (0 to 1), and the time it was last worked out at.
    engaged: f32,
    looked_at: f32,
}

impl Default for Track {
    fn default() -> Self {
        Track { over: None, moved_at: 0.0, speed: 0.0, sent: None, rings: [Ring::spark(0.0, 0.0, 0.0, 0.0); MAX_SPARKS], count: 0, engaged: 0.0, looked_at: 0.0 }
    }
}

impl Track {
    /// The pointer is at `x`, `y` over the pane at `t`. A pointer that comes in sends a ring at once, and one that is there sends one when it is a few
    /// points from where the last began and the last was a half second ago.
    pub fn moved(&mut self, x: f32, y: f32, t: f32) {
        let came = self.over.is_none();
        match self.over {
            Some((was_x, was_y)) => {
                let step = ((x - was_x).powi(2) + (y - was_y).powi(2)).sqrt();
                let seconds = (t - self.moved_at).max(0.001);
                let keep = (-seconds / SPEED_MEMORY).exp();
                self.speed = self.speed * keep + step / seconds * (1.0 - keep);
            }
            None => self.speed = 0.0,
        }
        self.over = Some((x, y));
        self.moved_at = t;
        let gap_is_over = self.sent.is_none_or(|(at, ..)| t - at >= BIRTH_GAP);
        let far_enough = self.sent.is_none_or(|(_, from_x, from_y)| ((x - from_x).powi(2) + (y - from_y).powi(2)).sqrt() >= BIRTH_MOVE);
        if gap_is_over && (came || far_enough) {
            let share = smooth((self.speed - SLOW) / (QUICK - SLOW));
            self.send(Ring::spark(x, y, t, SPARK_STRENGTH.0 + (SPARK_STRENGTH.1 - SPARK_STRENGTH.0) * share), t);
        }
    }

    /// A press at `x`, `y` at `t`: one whole ring from the place of the press, as wide as the calm rings (`engine::Ring::press`), whatever came a moment
    /// before. The ring is the last that was sent, so that the pointer does not send one on top of it. A press is not a move: a pointer that was over the
    /// pane is now where the press was and is heard for as long as it was going to be, and one that was not (a touch, a script) is not put there, so
    /// that the ring is all that a press sends.
    pub fn pressed(&mut self, x: f32, y: f32, t: f32) {
        if self.over.is_some() {
            self.over = Some((x, y));
        }
        self.send(Ring::press(x, y, t), t);
    }

    /// The pointer is not over the pane (it went out of it or out of the window): no more rings, and the field is let go. The rings that are on their way
    /// go on to their end.
    pub fn left(&mut self) {
        self.over = None;
    }

    /// Whether the pointer is over the pane.
    #[cfg(test)]
    pub fn is_over(&self) -> bool {
        self.over.is_some()
    }

    /// Forgets everything: the field's clock begins again.
    pub fn reset(&mut self) {
        *self = Track::default();
    }

    fn send(&mut self, ring: Ring, t: f32) {
        if self.count == MAX_SPARKS {
            self.rings.copy_within(1.., 0);
            self.count -= 1;
        }
        self.rings[self.count] = ring;
        self.count += 1;
        self.sent = Some((t, ring.x, ring.y));
    }

    /// The wake at `t`, the time of a frame: the rings that have not ended, the ring that a pointer at rest over the pane is due to send, and how much of
    /// the field the pointer holds. Asked once for each frame that is drawn.
    pub fn wake(&mut self, t: f32) -> Wake {
        let mut kept = 0;
        for at in 0..self.count {
            let ring = self.rings[at];
            if t < ring.born + ring.life {
                self.rings[kept] = ring;
                kept += 1;
            }
        }
        self.count = kept;
        let active = self.over.filter(|_| t - self.moved_at < PING_FOR);
        if let Some((x, y)) = active.filter(|_| self.sent.is_none_or(|(at, ..)| t - at >= PING_GAP)) {
            self.send(Ring::spark(x, y, t, SPARK_STRENGTH.0), t);
        }
        let target = if active.is_some() { 1.0 } else { 0.0 };
        let seconds = (t - self.looked_at).clamp(0.0, LOOK_AT_MOST);
        let step = seconds / if target > self.engaged { ENGAGE_RISE } else { ENGAGE_FALL };
        self.engaged += (target - self.engaged).clamp(-step, step);
        self.looked_at = t;
        Wake::new(t, self.engaged, &self.rings[..self.count])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pointer goes from `from` to `to` over `seconds`, reporting itself every `report` seconds from `t0`, and a frame looks at the wake at each report:
    /// the track, and the times at which a ring began, in order.
    fn births(from: (f32, f32), to: (f32, f32), t0: f32, seconds: f32, report: f32) -> (Track, Vec<f32>) {
        let mut track = Track::default();
        let mut born: Vec<f32> = Vec::new();
        let steps = (seconds / report).round() as u32;
        for step in 0..=steps {
            let share = step as f32 / steps as f32;
            let t = t0 + step as f32 * report;
            track.moved(from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share, t);
            for ring in track.wake(t).rings() {
                if !born.contains(&ring.born) {
                    born.push(ring.born);
                }
            }
        }
        (track, born)
    }

    #[test]
    fn a_pointer_that_comes_in_sends_a_ring_at_once_and_it_begins_where_the_pointer_is() {
        let mut track = Track::default();
        track.moved(300.0, 250.0, 4.0);
        let wake = track.wake(4.0);
        assert_eq!(wake.rings().len(), 1);
        let ring = wake.rings()[0];
        assert_eq!((ring.x, ring.y, ring.born), (300.0, 250.0, 4.0));
        assert_eq!(ring.strength, SPARK_STRENGTH.0, "a pointer that has not yet gone anywhere sends the weakest ring");
    }

    #[test]
    fn a_pointer_that_moves_sends_a_ring_about_every_half_second_and_never_two_closer_than_that() {
        // 300 points a second across a pane for five seconds, reporting at ninety hertz.
        let (_, born) = births((100.0, 300.0), (1600.0, 300.0), 10.0, 5.0, 1.0 / 90.0);
        assert!((8..=10).contains(&born.len()), "{} rings in five seconds: {born:?}", born.len());
        for pair in born.windows(2) {
            assert!(pair[1] - pair[0] >= BIRTH_GAP - 1e-4, "two rings {} s apart", pair[1] - pair[0]);
        }
        assert_eq!(born[0], 10.0, "the first at once");
    }

    #[test]
    fn a_hand_that_only_shakes_sends_no_ring_of_its_own_and_a_ring_comes_when_it_is_a_few_points_away() {
        let mut track = Track::default();
        track.moved(300.0, 300.0, 0.0);
        let mut sent = 0;
        for step in 1..=60 {
            let t = step as f32 * 0.02;
            // A shake of two points each way, fifty times a second: it is never 14 points from where the ring began.
            track.moved(300.0 + if step % 2 == 0 { 2.0 } else { -2.0 }, 300.0, t);
            sent += track.wake(t).rings().iter().filter(|ring| ring.born == t).count();
        }
        assert_eq!(sent, 0, "a shake sends no ring in 1.2 s");
        // Then it goes on a few points, more than a half second after the last ring: one ring begins there.
        track.moved(330.0, 300.0, 1.25);
        assert!(track.wake(1.25).rings().iter().any(|ring| ring.born == 1.25 && ring.x == 330.0));
    }

    #[test]
    fn the_faster_the_pointer_goes_the_stronger_and_the_wider_the_ring() {
        let after = |speed: f32| {
            let mut track = Track::default();
            // The first ring is sent as the pointer comes in; look at the one that follows it.
            let mut sent = Vec::new();
            for step in 0..=120 {
                let t = step as f32 / 60.0;
                track.moved(100.0 + speed * t, 300.0, t);
                sent.extend(track.wake(t).rings().iter().copied().filter(|ring| ring.born > 0.5));
            }
            sent.first().copied().expect("a ring was sent")
        };
        let (slow, quick) = (after(120.0), after(1200.0));
        assert!(quick.strength > slow.strength + 0.2, "{} over {}", quick.strength, slow.strength);
        assert!(quick.half_width(quick.born + 0.25) > slow.half_width(slow.born + 0.25) * 1.1, "the faster ring is wider");
        assert!(slow.strength >= SPARK_STRENGTH.0 && quick.strength <= SPARK_STRENGTH.1);
    }

    #[test]
    fn a_pointer_that_rests_over_the_pane_is_heard_every_second_or_so_for_six_seconds_and_then_not() {
        let mut track = Track::default();
        track.moved(500.0, 400.0, 0.0);
        let mut born = vec![0.0f32];
        for step in 1..=1200 {
            let t = step as f32 * 0.01;
            for ring in track.wake(t).rings() {
                if !born.contains(&ring.born) {
                    born.push(ring.born);
                }
            }
        }
        assert_eq!(born.len(), 1 + (PING_FOR / PING_GAP).floor() as usize, "the ring of the arrival and one each `PING_GAP` until `PING_FOR`: {born:?}");
        assert!(born.iter().all(|&at| at < PING_FOR), "none after the six seconds: {born:?}");
        for pair in born.windows(2) {
            assert!((pair[1] - pair[0] - PING_GAP).abs() < 0.02, "a second and a third apart: {born:?}");
        }
        let calm = track.wake(12.0);
        assert!(calm.rings().is_empty() && calm.engaged() == 0.0, "twelve seconds on the pointer holds nothing and has no ring alive");
    }

    #[test]
    fn a_pointer_that_has_left_sends_nothing_and_lets_go_of_the_field_while_its_rings_end() {
        let mut track = Track::default();
        track.moved(500.0, 400.0, 0.0);
        let held = (1..=100).map(|step| track.wake(step as f32 * 0.01).engaged()).last().unwrap();
        assert!(held > 0.99, "after a second it holds the field: {held}");
        track.left();
        assert!(!track.is_over());
        let mut last = held;
        let mut born = 0;
        for step in 101..=400 {
            let t = step as f32 * 0.01;
            let wake = track.wake(t);
            born += wake.rings().iter().filter(|ring| ring.born > 0.0).count();
            assert!(wake.engaged() <= last + 1e-6, "it only lets go: {} after {last}", wake.engaged());
            last = wake.engaged();
        }
        assert_eq!(born, 0, "no ring is sent from a pointer that is not there");
        assert_eq!(last, 0.0, "and three seconds on the field is the calm rings' again");
        assert!(track.wake(4.0).rings().is_empty(), "the ring of the first second has ended");
        // The way it lets go is a straight line over `ENGAGE_FALL`, not a jump.
        let mut track = Track::default();
        track.moved(500.0, 400.0, 0.0);
        for step in 1..=100 {
            track.wake(step as f32 * 0.01);
        }
        track.left();
        let mid = (1..=75).map(|step| track.wake(1.0 + step as f32 * 0.01).engaged()).last().unwrap();
        assert!((mid - 0.5).abs() < 0.02, "half way down after half of `ENGAGE_FALL`: {mid}");
    }

    #[test]
    fn the_hold_comes_in_half_a_second_and_is_never_taken_in_a_jump_by_a_frame_after_a_long_quiet() {
        let mut track = Track::default();
        track.wake(0.0);
        // A pointer that comes in after forty quiet seconds: the first frame moves the hold by one look at most.
        track.moved(500.0, 400.0, 40.0);
        let first = track.wake(40.0);
        assert!(first.engaged() > 0.0 && first.engaged() <= LOOK_AT_MOST / ENGAGE_RISE + 1e-5, "{}", first.engaged());
        // Half a second of frames and it holds the field whole, in a straight line.
        let mut track = Track::default();
        track.moved(500.0, 400.0, 0.0);
        let held: Vec<f32> = (0..=60).map(|step| track.wake(step as f32 * 0.01).engaged()).collect();
        assert!(held.windows(2).all(|pair| pair[1] >= pair[0]), "it only comes in");
        assert!((held[25] - 0.5).abs() < 0.02 && held[60] > 0.99, "{held:?}");
    }

    #[test]
    fn a_press_sends_a_whole_ring_at_its_place_right_after_a_pointer_ring_and_the_pointer_sends_none_on_top_of_it() {
        let mut track = Track::default();
        track.moved(300.0, 300.0, 5.0);
        track.pressed(310.0, 305.0, 5.1);
        let wake = track.wake(5.1);
        let press: Vec<&Ring> = wake.rings().iter().filter(|ring| ring.life == super::super::engine::PRESS_LIFE).collect();
        assert_eq!(press.len(), 1, "one ring of the press, beside the one of the arrival: {:?}", wake.rings());
        assert_eq!((press[0].x, press[0].y, press[0].born, press[0].strength), (310.0, 305.0, 5.1, 1.0));
        // A move a few points on, right after, sends no ring of the pointer's: the press was the last ring.
        track.moved(340.0, 305.0, 5.2);
        assert_eq!(track.wake(5.2).rings().len(), 2);
        // A pointer that rests there is heard from where the press was, and from nowhere else: its next ring is a ping at the press's place.
        let mut rest = Track::default();
        rest.moved(300.0, 300.0, 5.0);
        rest.pressed(310.0, 305.0, 5.1);
        let ping = rest.wake(6.6);
        let sparks: Vec<&Ring> = ping.rings().iter().filter(|ring| ring.life == super::super::engine::SPARK_LIFE && ring.born == 6.6).collect();
        assert_eq!(sparks.len(), 1, "{:?}", ping.rings());
        assert_eq!((sparks[0].x, sparks[0].y), (310.0, 305.0));
        // A press with no pointer before it (a touch, a script) sends its ring and nothing else: the pointer is not put there, the field is not held, and
        // no ring of the pointer's follows the press's own.
        let mut touch = Track::default();
        touch.pressed(100.0, 200.0, 1.0);
        assert!(!touch.is_over());
        assert_eq!(touch.wake(1.0).rings().len(), 1);
        assert_eq!(touch.wake(1.5).engaged(), 0.0);
        assert_eq!(touch.wake(1.5).rings().len(), 1, "the one ring of the press, alive");
        assert!(touch.wake(1.0 + super::super::engine::PRESS_LIFE + 0.01).rings().is_empty(), "gone in a second and a fifth");
        assert!(touch.wake(9.0).rings().is_empty(), "and nothing came after it");
    }

    #[test]
    fn rings_end_and_there_are_never_more_than_the_room_has() {
        let mut track = Track::default();
        // A press of hands in one instant: far more rings than there is room for.
        for at in 0..20 {
            track.send(Ring::spark(at as f32, 0.0, 0.0 + at as f32 * 0.01, 1.0), 0.0);
        }
        let wake = track.wake(0.2);
        assert_eq!(wake.rings().len(), MAX_SPARKS);
        assert_eq!(wake.rings()[MAX_SPARKS - 1].x, 19.0, "the newest are kept");
        assert_eq!(wake.rings()[0].x, 12.0);
        assert!(track.wake(5.0).rings().is_empty(), "and they end");
        track.reset();
        assert!(!track.is_over() && track.wake(0.0).rings().is_empty());
    }
}
