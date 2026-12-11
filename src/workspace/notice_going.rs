//! The cards of the column that are not the window's own line, going: the note of a pane, a message of a plugin and the note of a tab that a program opened.
//!
//! The line at the foot (`notice`) keeps what it took away for the moment of its going (`Going`), because it knows when it takes one. These three are taken away from many
//! places (a click, a timer, a new note in the place of the old one, a pane that closed), and each of them left the frame it was in with nothing in its place. What is kept here is not
//! what they were taken away by but what the column drew: each frame is told the cards that stand in it, and one that stood in the frame before and does not stand in this one is
//! drawn going, from how it stood (`notice_card::look_at`), where it stood, for `notice_card::GO`, as the line at the foot is. Nothing here knows a window or reads a clock: it is told the time.

use super::notice::{MOST_GOING, SEEN};
use super::notice_card::{GO, look_at};
use std::time::{Duration, Instant};

/// One card as the last frame drew it.
#[derive(Clone, Debug)]
struct Stood<T> {
    id: u64,
    /// Where it stood among the cards of its kind, nearest the edge first.
    at: usize,
    what: T,
    /// The frame that first drew it: how far into its time it is when it goes.
    first: Instant,
    /// How long it stays when nobody answers it, and none for a card that stays until it is put away or has no time of its own.
    lasts: Option<Duration>,
    /// The pointer is on it, or its message is open: it is whole, whatever its time says.
    held: bool,
}

/// A card that stood in the frame before and does not stand now: it is drawn going, as a picture that takes no press.
#[derive(Clone, Debug)]
pub(super) struct Gone<T> {
    pub what: T,
    pub at: usize,
    /// How clear and how big it was when it went (`look_at`).
    pub from: (f32, f32),
    pub since: Instant,
}

/// What the column remembers of one kind of card.
#[derive(Debug)]
pub(super) struct Standing<T> {
    stood: Vec<Stood<T>>,
    going: Vec<Gone<T>>,
}

impl<T> Default for Standing<T> {
    fn default() -> Self {
        Standing { stood: Vec::new(), going: Vec::new() }
    }
}

impl<T: Clone> Standing<T> {
    /// A frame begins at `now` with these cards in the column, nearest the edge first: each is its number, what it is drawn from, how long it stays and whether it is held. A card of the frame before that is not
    /// among them went, where motion is wanted (`moves`) and it could still be seen; a card that had faded out by its own time has nothing left to show, and where motion is not wanted (a scripted
    /// run, Reduce motion) a card is gone in the frame that took it away, as it always was. A frame is told only for the cards that it draws, so a window that draws none at all forgets what stood.
    pub fn frame(&mut self, now: Instant, live: Vec<(u64, T, Option<Duration>, bool)>, moves: bool) {
        self.going.retain(|gone| now.saturating_duration_since(gone.since) < GO);
        let stood = std::mem::take(&mut self.stood);
        for (at, (id, what, lasts, held)) in live.into_iter().enumerate() {
            let first = stood.iter().find(|card| card.id == id).map_or(now, |card| card.first);
            self.stood.push(Stood { id, at, what, first, lasts, held });
        }
        if !moves {
            return;
        }
        for card in stood {
            if self.stood.iter().any(|now_there| now_there.id == card.id) {
                continue;
            }
            let from = if card.held { (1.0, 1.0) } else { look_at(now.saturating_duration_since(card.first), card.lasts) };
            if from.0 < SEEN {
                continue;
            }
            if self.going.len() >= MOST_GOING {
                self.going.remove(0);
            }
            self.going.push(Gone { what: card.what, at: card.at, from, since: now });
        }
    }

    /// The cards that are still going at `now`, oldest first.
    pub fn going(&self, now: Instant) -> impl Iterator<Item = &Gone<T>> {
        self.going.iter().filter(move |gone| now.saturating_duration_since(gone.since) < GO)
    }
}

/// What the column remembers of each kind of card that is not the window's own line.
#[derive(Default)]
pub(super) struct Goings {
    pub notes: Standing<super::PaneNote>,
    pub toasts: Standing<super::plugins::Toast>,
    pub tabs: Standing<super::pill::Pill>,
}

/// The cards of a kind as they are laid in the column: the ones that stand, in their order, and the ones that went each in the place it stood in (or the last place, where fewer stand now), so that the
/// cards after a card that went do not move before it is gone. `going` are the pictures of the cards that went, each with the place it stood in.
pub(super) fn laid<E>(mut standing: Vec<E>, mut going: Vec<(usize, E)>) -> Vec<E> {
    going.sort_by_key(|(at, _)| *at);
    for (placed, (at, card)) in going.into_iter().enumerate() {
        let at = (at + placed).min(standing.len());
        standing.insert(at, card);
    }
    standing
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Duration = Duration::from_secs(10);

    fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    /// A card as a frame is told of it: no time of its own, not held.
    fn card(id: u64) -> (u64, &'static str, Option<Duration>, bool) {
        (id, "words", None, false)
    }

    #[test]
    fn a_card_that_stood_and_stands_no_more_goes_for_the_time_of_its_going_and_then_is_forgotten() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        column.frame(t0, vec![card(1)], true);
        column.frame(t0 + ms(600), vec![card(1)], true);
        assert_eq!(column.going(t0 + ms(600)).count(), 0, "a card that stands does not go");
        column.frame(t0 + ms(700), Vec::new(), true);
        let gone: Vec<_> = column.going(t0 + ms(700)).collect();
        assert_eq!(gone.len(), 1, "it went in the frame that drew none");
        assert!((gone[0].from.0 - 1.0).abs() < 1e-4 && (gone[0].from.1 - 1.0).abs() < 1e-4, "from whole: it had settled: {:?}", gone[0].from);
        assert_eq!(column.going(t0 + ms(700) + GO - ms(1)).count(), 1, "it is going until its going is over");
        assert_eq!(column.going(t0 + ms(700) + GO).count(), 0, "and is not drawn after it");
        column.frame(t0 + ms(700) + GO + ms(16), Vec::new(), true);
        assert!(column.going.is_empty(), "and the next frame lets it go");
    }

    #[test]
    fn where_motion_is_not_wanted_a_card_is_gone_in_the_frame_that_took_it_away() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        column.frame(t0, vec![card(1)], false);
        column.frame(t0 + START, Vec::new(), false);
        assert_eq!(column.going(t0 + START).count(), 0);
    }

    #[test]
    fn a_card_that_had_faded_out_by_its_own_time_is_not_brought_back_to_be_put_away() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        let lasts = Some(Duration::from_secs(4));
        column.frame(t0, vec![(7, "words", lasts, false)], true);
        // Taken away when its own going is over: clear already.
        column.frame(t0 + Duration::from_secs(4), Vec::new(), true);
        assert_eq!(column.going(t0 + Duration::from_secs(4)).count(), 0, "nothing of it is left to show");
        // Taken away in the middle of its time: whole, so it goes.
        column.frame(t0 + Duration::from_secs(5), vec![(8, "words", lasts, false)], true);
        column.frame(t0 + Duration::from_secs(7), Vec::new(), true);
        assert_eq!(column.going(t0 + Duration::from_secs(7)).count(), 1);
    }

    #[test]
    fn a_card_that_is_held_goes_from_whole_and_one_that_was_not_yet_clear_goes_from_how_clear_it_was() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        let lasts = Some(Duration::from_secs(4));
        // Held, and at the very end of its time: the pointer was on it, so it was whole.
        column.frame(t0, vec![(1, "held", lasts, true)], true);
        column.frame(t0 + Duration::from_millis(3_990), Vec::new(), true);
        assert_eq!(column.going(t0 + Duration::from_millis(3_990)).next().map(|gone| gone.from), Some((1.0, 1.0)));
        // Taken away the moment it came: clear in, not clear out.
        let mut column = Standing::<&str>::default();
        column.frame(t0, vec![card(2)], true);
        column.frame(t0 + ms(100), Vec::new(), true);
        let from = column.going(t0 + ms(100)).next().map(|gone| gone.from).expect("it was clear enough to go");
        assert!(from.0 > SEEN && from.0 < 1.0, "it goes from as clear as it had come: {from:?}");
    }

    #[test]
    fn a_card_that_was_replaced_by_another_goes_where_it_stood_and_the_other_stands_in_its_own_place() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        column.frame(t0, vec![card(1), card(2)], true);
        column.frame(t0 + ms(500), vec![card(3), card(2)], true);
        let gone: Vec<_> = column.going(t0 + ms(500)).collect();
        assert_eq!((gone.len(), gone[0].at), (1, 0), "the first went, and stood nearest the edge");
        let laid = laid(vec!["three", "two"], vec![(gone[0].at, "one going")]);
        assert_eq!(laid, ["one going", "three", "two"], "it lies where it stood, and the cards after it are as they are");
    }

    #[test]
    fn a_burst_of_cards_that_went_together_keeps_the_few_that_can_be_seen_and_a_card_that_stays_is_never_taken() {
        let (mut column, t0) = (Standing::<&str>::default(), Instant::now());
        let many: Vec<_> = (0..MOST_GOING as u64 + 3).map(card).collect();
        column.frame(t0, many, true);
        column.frame(t0 + ms(500), vec![card(0)], true);
        let ids: Vec<usize> = column.going(t0 + ms(500)).map(|gone| gone.at).collect();
        assert_eq!(ids.len(), MOST_GOING, "no more than the few");
        assert_eq!(ids.last().copied(), Some(MOST_GOING + 2), "the newest are the ones that stay");
        assert!(!column.stood.is_empty() && column.stood.iter().all(|card| card.id == 0));
    }

    #[test]
    fn the_cards_that_went_are_laid_in_the_places_they_stood_in_whatever_the_order_they_are_told_in() {
        assert_eq!(laid(vec!["a", "b"], vec![(1, "x"), (0, "w")]), ["w", "a", "x", "b"]);
        assert_eq!(laid(vec!["a"], vec![(5, "x")]), ["a", "x"], "a place that is past the last is the last");
        assert_eq!(laid(Vec::<&str>::new(), vec![(0, "x")]), ["x"]);
        assert_eq!(laid(vec!["a", "b"], Vec::new()), ["a", "b"]);
    }
}
