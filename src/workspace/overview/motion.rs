//! What moves in the Board and the Grid, as plain functions with no window: one thing, and it says something true. A card that comes to a
//! lane it was not in, or a tab that was not there a frame ago, comes in with ONE fade where it stands (`ARRIVE`); the first frame of an
//! overview draws every card whole, since the cards were there before the person looked; and nothing flies, grows, bounces or stacks.
//! Where motion is not wanted (`on` is false, which `widgets::moves()` says) nothing fades at all and every card is whole from its first
//! frame.

use crate::widgets;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a card that came in takes to be whole: the table's `ARRIVE`, 150 ms.
pub(super) const ARRIVE: Duration = widgets::Tempo::ARRIVE.time;

/// Which card is open: the one the pointer is on; and where the pointer is on none, the one the keys are on, once the keys have
/// moved it (an opening does not open the card it finds the keys on); and a card whose answer is being typed stays open
/// whatever else happens, since its field is in it.
pub(super) fn grown_card(answering: Option<u64>, pointed: Option<u64>, keyed: Option<u64>) -> Option<u64> {
    answering.or(pointed).or(keyed)
}

/// Where each card stood in the last frame and which have come in since, so that a frame can say how whole each card is. A card is known by
/// its tab's number and its place is its lane (the Grid has one place for every tab). It is told every card there is, built or not.
#[derive(Default)]
pub(super) struct Arrivals {
    /// The lane of each card in the last frame; empty before the first frame, which is how the first frame is told from the others.
    placed: HashMap<u64, usize>,
    /// When each card that is coming in began.
    since: HashMap<u64, Instant>,
}

impl Arrivals {
    /// Takes the cards of this frame, each with its lane. A card that is in a lane it was not in, or that was not there in the last frame,
    /// begins to come in at `now`, unless this is the first frame or motion is not wanted. What is gone is forgotten.
    pub(super) fn settle(&mut self, cards: &[(u64, usize)], on: bool, now: Instant) {
        let first = self.placed.is_empty();
        for &(id, lane) in cards {
            let came = match self.placed.insert(id, lane) {
                Some(was) => was != lane,
                None => !first,
            };
            if came && on {
                self.since.insert(id, now);
            }
        }
        self.placed.retain(|id, _| cards.iter().any(|card| card.0 == *id));
        self.since.retain(|id, since| self.placed.contains_key(id) && now.saturating_duration_since(*since) < ARRIVE);
    }

    /// How whole the card of tab `id` is at `now`: 0 as it begins to come in, 1 when it is whole, which every card is that is not coming in.
    pub(super) fn way(&self, id: u64, now: Instant) -> f32 {
        match self.since.get(&id) {
            Some(since) => widgets::Tempo::ARRIVE.curve.at((now.saturating_duration_since(*since).as_secs_f32() / ARRIVE.as_secs_f32()).min(1.0)),
            None => 1.0,
        }
    }

    /// Whether a card is still coming in at `now`, and so wants another frame: nothing else in the overview asks for one.
    pub(super) fn moving(&self, now: Instant) -> bool {
        self.since.values().any(|since| now.saturating_duration_since(*since) < ARRIVE)
    }

    /// Forgets every card: the next frame is a first one, which draws all of them whole. The overview does this when it is laid out another
    /// way, since a card that is in another place in another form has not come anywhere.
    pub(super) fn forget(&mut self) {
        self.placed.clear();
        self.since.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn the_first_frame_has_every_card_whole_and_asks_for_nothing() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 0), (2, 1), (3, 2)], true, start);
        assert!((1..=3).all(|id| arrivals.way(id, start) == 1.0), "the cards were there before the person looked");
        assert!(!arrivals.moving(start), "and no frame is asked for them");
        arrivals.settle(&[(1, 0), (2, 1), (3, 2)], true, at(start, 16));
        assert!(!arrivals.moving(at(start, 16)), "a second frame of the same cards is the same");
    }

    #[test]
    fn a_card_that_changes_its_lane_fades_in_where_it_goes_over_one_time_and_the_ones_that_stay_do_not_move() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 0), (2, 1), (3, 2)], true, start);
        // The first card goes to the last lane: it is clear as it begins and whole after `ARRIVE`; the others are untouched.
        arrivals.settle(&[(1, 2), (2, 1), (3, 2)], true, at(start, 1000));
        assert_eq!(arrivals.way(1, at(start, 1000)), 0.0);
        assert_eq!((arrivals.way(2, at(start, 1000)), arrivals.way(3, at(start, 1000))), (1.0, 1.0));
        let half = arrivals.way(1, at(start, 1000) + ARRIVE / 2);
        assert!(half > 0.5 && half < 1.0, "it settles: more than half done at half the time, was {half}");
        assert!(arrivals.moving(at(start, 1000) + ARRIVE / 2));
        // The one time that it takes is the only time that anything asks for a frame.
        assert_eq!(arrivals.way(1, at(start, 1000) + ARRIVE), 1.0);
        assert!(!arrivals.moving(at(start, 1000) + ARRIVE));
        arrivals.settle(&[(1, 2), (2, 1), (3, 2)], true, at(start, 2000));
        assert!(!arrivals.moving(at(start, 2000)), "a card that stays in its lane has nothing more to do");
    }

    #[test]
    fn a_card_that_stays_in_its_lane_is_not_moved_by_the_cards_that_come_and_go_round_it() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 1), (2, 1)], true, start);
        // A card joins the lane above it and another leaves: the places of the others change, their lanes do not.
        arrivals.settle(&[(3, 1), (1, 1), (2, 1)], true, at(start, 500));
        assert_eq!((arrivals.way(1, at(start, 500)), arrivals.way(2, at(start, 500))), (1.0, 1.0));
        arrivals.settle(&[(3, 1), (2, 1)], true, at(start, 1000));
        assert_eq!((arrivals.way(2, at(start, 1000)), arrivals.way(3, at(start, 1000) + ARRIVE)), (1.0, 1.0));
    }

    #[test]
    fn a_tab_that_was_not_there_a_frame_ago_comes_in_with_the_same_fade_and_a_gone_one_is_forgotten() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 0)], true, start);
        arrivals.settle(&[(1, 0), (2, 0)], true, at(start, 100));
        assert_eq!(arrivals.way(2, at(start, 100)), 0.0, "the new one comes in");
        assert_eq!(arrivals.way(1, at(start, 100)), 1.0, "the one that was there does not");
        assert!(arrivals.moving(at(start, 100)));
        arrivals.settle(&[(1, 0)], true, at(start, 120));
        assert!(!arrivals.moving(at(start, 120)), "a card that is gone is not waited for");
    }

    #[test]
    fn where_motion_is_not_wanted_every_card_is_whole_from_its_first_frame() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 0), (2, 1)], false, start);
        arrivals.settle(&[(1, 1), (2, 1), (3, 1)], false, at(start, 10));
        assert!((1..=3).all(|id| arrivals.way(id, at(start, 10)) == 1.0));
        assert!(!arrivals.moving(at(start, 10)));
        // The same cards with motion wanted do fade: the lanes are what differs, not the cards.
        let mut moving = Arrivals::default();
        moving.settle(&[(1, 0), (2, 1)], true, start);
        moving.settle(&[(1, 1), (2, 1), (3, 1)], true, at(start, 10));
        assert!(moving.moving(at(start, 10)));
    }

    #[test]
    fn laying_the_overview_out_another_way_is_a_first_frame_and_nothing_comes_in() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.settle(&[(1, 0), (2, 1)], true, start);
        arrivals.forget();
        // The Grid has one place for every tab: in it the cards of the lanes are where they were all along.
        arrivals.settle(&[(1, 0), (2, 0)], true, at(start, 10));
        assert!(!arrivals.moving(at(start, 10)));
        assert_eq!((arrivals.way(1, at(start, 10)), arrivals.way(2, at(start, 10))), (1.0, 1.0));
    }

    #[test]
    fn the_pointer_decides_which_card_is_open_and_the_keys_only_where_the_pointer_is_on_none() {
        assert_eq!(grown_card(None, None, None), None);
        assert_eq!(grown_card(None, None, Some(3)), Some(3));
        assert_eq!(grown_card(None, Some(2), Some(3)), Some(2));
        assert_eq!(grown_card(Some(1), Some(2), Some(3)), Some(1), "a card that is being answered stays");
    }
}
