//! What the clicks do to the field, as arithmetic of what was done and when (the owner's video: what answers a hand there is the click on the room, not the
//! pointer's going about).
//!
//! The law that the video fits, read frame by frame once more with his words in mind: the lit places are RINGS that begin at the place of a click and
//! travel out (`engine::Ring::click`), eight of them in sixteen frames half a second apart, one after another 0.4 to 1.5 seconds, each centred on the
//! place where the pointer had stopped a moment before, and the place of the click is dark once the ring has left it. A pointer that goes from one place to
//! another sends nothing, and one that rests sends nothing either. Clicks that come quicker than the rings go lie over each other; the fifth takes the
//! oldest away.
//!
//! This file keeps only the rings that the clicks have sent. It reads no clock and makes no frame; the pane's listeners tell it what they hear with the
//! field's own time, and the frame asks for the wake at its time and in the pane's size (a ring whose band has left the pane has nothing to light and is
//! let go, so that no frame is asked for it). The rings it gives are told to the engine (`Field::with_wake`), which lights the cells.

use super::engine::{CLICK_ROOM, MAX_CLICKS, Ring, Wake};

/// What the clicks have done over one pane, in points from its corner and seconds of the field's clock.
#[derive(Clone, Debug)]
pub struct Track {
    /// The rings that have not ended, the oldest first: at most `MAX_CLICKS` that are alive, and the one that a newer click is taking away.
    rings: [Ring; CLICK_ROOM],
    count: usize,
}

impl Default for Track {
    fn default() -> Self {
        Track { rings: [Ring::click(0.0, 0.0, 0.0); CLICK_ROOM], count: 0 }
    }
}

impl Track {
    /// A click at `x`, `y` at `t`: one whole ring from its place. Where `MAX_CLICKS` rings are alive the oldest begins to go (`engine::CULL_FADE`), and a ring
    /// that was already going is let go at once, so that there are never more than four alive and the room has one more for the one that goes.
    pub fn clicked(&mut self, x: f32, y: f32, t: f32) {
        self.drop_where(|ring| ring.gone(t, (0.0, 0.0)));
        let alive = self.rings[..self.count].iter().filter(|ring| ring.culled.is_infinite()).count();
        if alive >= MAX_CLICKS {
            self.drop_where(|ring| ring.culled.is_finite());
            if let Some(oldest) = self.rings[..self.count].first_mut() {
                oldest.culled = t;
            }
        }
        self.rings[self.count] = Ring::click(x, y, t);
        self.count += 1;
    }

    /// Forgets everything: the field's clock begins again.
    pub fn reset(&mut self) {
        *self = Track::default();
    }

    /// Lets go of the rings that `ended` says have ended, keeping the order of the rest.
    fn drop_where(&mut self, ended: impl Fn(&Ring) -> bool) {
        let mut kept = 0;
        for at in 0..self.count {
            let ring = self.rings[at];
            if !ended(&ring) {
                self.rings[kept] = ring;
                kept += 1;
            }
        }
        self.count = kept;
    }

    /// The wake at `t`, the time of a frame, in a pane of `size` points (design points: a pane that is not known is `(0.0, 0.0)`): the rings that have not
    /// ended and have not left the pane. Asked once for each frame that is drawn.
    pub fn wake(&mut self, t: f32, size: (f32, f32)) -> Wake {
        self.drop_where(|ring| ring.gone(t, size));
        Wake::new(t, &self.rings[..self.count])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::engine::{CLICK_LIFE, CLICK_STRENGTH, CULL_FADE};

    const SIZE: (f32, f32) = (1024.0, 700.0);

    #[test]
    fn a_click_sends_one_whole_ring_from_its_place_and_it_ends() {
        let mut track = Track::default();
        track.clicked(300.0, 250.0, 4.0);
        let wake = track.wake(4.0, SIZE);
        assert_eq!(wake.rings().len(), 1);
        let ring = wake.rings()[0];
        assert_eq!((ring.x, ring.y, ring.born, ring.strength), (300.0, 250.0, 4.0, CLICK_STRENGTH));
        assert_eq!(track.wake(5.0, SIZE).rings().len(), 1, "alive a second on");
        assert!(track.wake(4.0 + CLICK_LIFE + 0.01, SIZE).rings().is_empty(), "gone when its life is over");
        assert!(track.wake(30.0, SIZE).rings().is_empty(), "and nothing came after it");
    }

    #[test]
    fn a_track_that_was_not_clicked_has_no_ring_whatever_the_time() {
        let mut track = Track::default();
        for step in 0..=300 {
            assert!(track.wake(step as f32 * 0.1, SIZE).rings().is_empty());
        }
    }

    #[test]
    fn a_ring_that_has_left_the_pane_is_let_go_and_a_pane_that_is_not_known_does_not_say() {
        let mut track = Track::default();
        track.clicked(512.0, 350.0, 5.0);
        // (MENDED to the new fact, design37: the tail is 80 points and 42 more for each hundred that the ring has travelled, so it passes the farthest corner,
        // 620 points away, at about 2.42 seconds and not at 1.69.)
        assert_eq!(track.wake(7.3, SIZE).rings().len(), 1, "its band is still crossing the pane at 2.3 s");
        assert!(track.wake(7.5, SIZE).rings().is_empty(), "and at 2.5 s the tail has passed the farthest corner");
        let mut unknown = Track::default();
        unknown.clicked(512.0, 350.0, 5.0);
        assert_eq!(unknown.wake(7.5, (0.0, 0.0)).rings().len(), 1, "with no size the ring lives its life");
        assert!(unknown.wake(5.0 + CLICK_LIFE + 0.01, (0.0, 0.0)).rings().is_empty());
    }

    #[test]
    fn the_fifth_click_takes_the_oldest_away_in_a_fade_and_never_more_than_four_are_alive() {
        let mut track = Track::default();
        for (n, at) in [1.0f32, 1.1, 1.2, 1.3].into_iter().enumerate() {
            track.clicked(100.0 * (n + 1) as f32, 300.0, at);
        }
        let four = track.wake(1.3, SIZE);
        assert_eq!(four.rings().len(), 4);
        assert!(four.rings().iter().all(|ring| ring.culled.is_infinite()), "none is going yet");
        track.clicked(500.0, 300.0, 1.4);
        let five = track.wake(1.4, SIZE);
        assert_eq!(five.rings().len(), 5, "the one that goes and the four that are alive");
        assert_eq!(five.rings()[0].culled, 1.4, "the oldest is the one that goes");
        assert!(five.rings()[1..].iter().all(|ring| ring.culled.is_infinite()));
        assert_eq!(five.rings()[4].x, 500.0, "the newest is last");
        // It is gone after the fade, and the four that are alive are the newest.
        let after = track.wake(1.4 + CULL_FADE + 0.01, SIZE);
        assert_eq!(after.rings().iter().map(|ring| ring.x).collect::<Vec<_>>(), [200.0, 300.0, 400.0, 500.0]);
        // A sixth click before the fade is over lets the one that was going go at once and takes the next oldest.
        let mut quick = Track::default();
        for (n, at) in [1.0f32, 1.1, 1.2, 1.3, 1.4, 1.5].into_iter().enumerate() {
            quick.clicked(100.0 * (n + 1) as f32, 300.0, at);
        }
        let wake = quick.wake(1.5, SIZE);
        assert_eq!(wake.rings().iter().map(|ring| ring.x).collect::<Vec<_>>(), [2.0, 3.0, 4.0, 5.0, 6.0].map(|n| n * 100.0));
        assert_eq!(wake.rings()[0].culled, 1.5);
        assert_eq!(wake.rings().iter().filter(|ring| ring.culled.is_infinite()).count(), 4);
    }

    #[test]
    fn a_hundred_clicks_in_an_instant_leave_four_alive_and_one_going_and_never_more() {
        let mut track = Track::default();
        for n in 0..100 {
            track.clicked(n as f32, 0.0, 2.0 + n as f32 * 0.001);
            let wake = track.wake(2.0 + n as f32 * 0.001, SIZE);
            assert!(wake.rings().len() <= CLICK_ROOM);
            assert!(wake.rings().iter().filter(|ring| ring.culled.is_infinite()).count() <= MAX_CLICKS);
        }
        assert_eq!(track.wake(2.1, SIZE).rings().len(), 5, "the four that are alive and the one that the last of them took away");
        let wake = track.wake(2.1 + CULL_FADE + 0.01, SIZE);
        assert_eq!(wake.rings().iter().map(|ring| ring.x).collect::<Vec<_>>(), [96.0, 97.0, 98.0, 99.0], "the newest four are what is left of them");
        track.reset();
        assert!(track.wake(0.0, SIZE).rings().is_empty());
    }

    #[test]
    fn rings_that_ended_do_not_count_against_the_four() {
        let mut track = Track::default();
        for at in [1.0f32, 1.1, 1.2, 1.3] {
            track.clicked(100.0, 100.0, at);
        }
        // Long after, with no frame in between to let them go: the next click finds the four ended and begins to take none away.
        track.clicked(700.0, 300.0, 30.0);
        let wake = track.wake(30.0, SIZE);
        assert_eq!(wake.rings().len(), 1);
        assert!(wake.rings()[0].culled.is_infinite());
    }
}
