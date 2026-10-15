//! How the trays of the Board move, as plain functions with no window: a number on its way from one value to another (the
//! growth of a card under the pointer, the height of a tray, the flight of a card to another tray), and how cards are stacked
//! in a tray so that one that grows pushes the ones below it down. Where motion is not wanted every duration is nothing and
//! everything is where it ends up from the first frame.

use crate::widgets;
use std::time::{Duration, Instant};

/// How long a card takes to grow under the pointer, and to go back.
pub(super) const GROW: Duration = Duration::from_millis(160);
/// How long a card takes to fly to another tray, and a tray to take the height it comes to.
pub(super) const FLY: Duration = Duration::from_millis(220);

/// A number that goes from `from` to `to` in `over`, quick at first and settling, starting at `since`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tween {
    from: f32,
    to: f32,
    since: Instant,
    over: Duration,
}

impl Tween {
    /// A number that is at `value` and is not going anywhere.
    pub(super) fn at(value: f32, now: Instant) -> Tween {
        Tween { from: value, to: value, since: now, over: Duration::ZERO }
    }

    /// Where it is at `now`.
    pub(super) fn value(&self, now: Instant) -> f32 {
        if self.over.is_zero() {
            return self.to;
        }
        let done = now.saturating_duration_since(self.since).as_secs_f32() / self.over.as_secs_f32();
        if done >= 1.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * widgets::settle(done)
    }

    /// Where it ends up.
    #[cfg(test)]
    pub(super) fn end(&self) -> f32 {
        self.to
    }

    /// Whether it is still on its way at `now`.
    pub(super) fn moving(&self, now: Instant) -> bool {
        !self.over.is_zero() && now.saturating_duration_since(self.since) < self.over && self.from != self.to
    }

    /// Sets off for `to` from where it is at `now`, taking `over` (nothing, where motion is not wanted: it is there at once). It
    /// does nothing when it is on its way there already, so that a frame that asks again does not start it over.
    pub(super) fn go(&mut self, to: f32, over: Duration, now: Instant) {
        if self.to == to {
            return;
        }
        *self = Tween { from: self.value(now), to, since: now, over };
    }

    /// Puts it at `value` with nothing in between.
    #[cfg(test)]
    pub(super) fn jump(&mut self, value: f32, now: Instant) {
        *self = Tween::at(value, now);
    }
}

/// How long a motion of this length takes where motion is wanted (`on` is `widgets::moves()`), and nothing where it is not.
pub(super) fn takes(on: bool, time: Duration) -> Duration {
    if on { time } else { Duration::ZERO }
}

/// The cards of a tray from the top: where each begins and how high the stack is. A card is as high as it is (its rest and
/// as much of its growth as it has made), so that one that grows pushes the ones under it down and nothing overlaps: the trays
/// are flex columns that do this by themselves, and this is what a test says they must come to.
#[cfg(test)]
pub(super) fn stack(heights: &[f32], gap: f32) -> (Vec<f32>, f32) {
    let mut tops = Vec::with_capacity(heights.len());
    let mut at = 0.0;
    for (n, height) in heights.iter().enumerate() {
        if n > 0 {
            at += gap;
        }
        tops.push(at);
        at += height;
    }
    (tops, at)
}

/// How high a card is when `grown` of its growth is made: its rest, and the room for what the pointer brings.
pub(super) fn height_of(rest: f32, extra: f32, grown: f32) -> f32 {
    rest + extra * grown.clamp(0.0, 1.0)
}

/// Which card is grown: the one the pointer is on; and where the pointer is on none, the one the keys are on, once the keys have
/// moved it (an opening does not grow the card it finds the keys on); and a card whose answer is being typed stays grown
/// whatever else happens, since its field is in it.
pub(super) fn grown_card(answering: Option<u64>, pointed: Option<u64>, keyed: Option<u64>) -> Option<u64> {
    answering.or(pointed).or(keyed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_goes_where_it_is_sent_quick_at_first_and_whole_at_the_end() {
        let start = Instant::now();
        let mut tween = Tween::at(0.0, start);
        tween.go(1.0, GROW, start);
        assert_eq!(tween.value(start), 0.0);
        let half = tween.value(start + GROW / 2);
        assert!(half > 0.5 && half < 1.0, "ease-out: more than half done at half the time, was {half}");
        assert_eq!(tween.value(start + GROW), 1.0);
        assert_eq!(tween.value(start + GROW * 3), 1.0);
        assert!(tween.moving(start + GROW / 2));
        assert!(!tween.moving(start + GROW));
    }

    #[test]
    fn asking_again_for_where_it_is_going_does_not_start_it_over_and_turning_back_starts_from_where_it_is() {
        let start = Instant::now();
        let mut tween = Tween::at(0.0, start);
        tween.go(1.0, GROW, start);
        let later = start + GROW / 2;
        let here = tween.value(later);
        tween.go(1.0, GROW, later);
        assert_eq!(tween.value(later), here, "the same goal changes nothing");
        tween.go(0.0, GROW, later);
        assert_eq!(tween.value(later), here, "going back starts where it was");
        assert_eq!(tween.value(later + GROW), 0.0);
        assert_eq!(tween.end(), 0.0);
    }

    #[test]
    fn where_motion_is_not_wanted_it_is_there_at_once() {
        let start = Instant::now();
        let mut tween = Tween::at(0.0, start);
        tween.go(1.0, takes(false, GROW), start);
        assert_eq!(tween.value(start), 1.0);
        assert!(!tween.moving(start));
        assert_eq!(takes(true, FLY), FLY);
        let mut again = Tween::at(5.0, start);
        again.jump(2.0, start);
        assert_eq!(again.value(start), 2.0);
    }

    #[test]
    fn the_cards_of_a_tray_are_stacked_with_the_gap_between_them_and_none_after_the_last() {
        let (tops, whole) = stack(&[100.0, 40.0, 100.0], 8.0);
        assert_eq!(tops, [0.0, 108.0, 156.0]);
        assert_eq!(whole, 256.0);
        assert_eq!(stack(&[], 8.0), (Vec::new(), 0.0));
        assert_eq!(stack(&[30.0], 8.0), (vec![0.0], 30.0));
    }

    #[test]
    fn a_card_that_grows_pushes_the_ones_under_it_down_and_nothing_overlaps() {
        for grown in [0.0, 0.25, 0.5, 1.0] {
            let heights = [100.0, height_of(100.0, 150.0, grown), 100.0];
            let (tops, whole) = stack(&heights, 8.0);
            for pair in 0..2 {
                assert!(tops[pair] + heights[pair] + 8.0 <= tops[pair + 1] + 0.001, "a card begins where the one above ends");
            }
            assert_eq!(whole, tops[2] + 100.0);
        }
        assert_eq!(height_of(100.0, 150.0, 2.0), 250.0, "growth is not past the whole of it");
        assert_eq!(height_of(100.0, 150.0, -1.0), 100.0);
    }

    #[test]
    fn the_pointer_decides_which_card_is_grown_and_the_keys_only_where_the_pointer_is_on_none() {
        assert_eq!(grown_card(None, None, None), None);
        assert_eq!(grown_card(None, None, Some(3)), Some(3));
        assert_eq!(grown_card(None, Some(2), Some(3)), Some(2));
        assert_eq!(grown_card(Some(1), Some(2), Some(3)), Some(1), "a card that is being answered stays");
    }
}
