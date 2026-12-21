//! Which ask for the card of what another agent would receive an answer belongs to. The window makes the payload away from the keys, so two asks (a look at one agent and then at another, a pin pressed on the card
//! that stands) can be on their way together, and their answers come back in either order. Each ask is numbered where the window begins to make what it asks for, and the answer comes back with the number:
//! the card takes only the answer of the newest ask that was not put away. An older answer that comes back last is for something the person is no longer asking for, and it shows nothing, so the card, the words
//! on it, what was left out of this switch and the rules that must be kept are those of the agent that was asked for last, and the press that follows is held against exactly them.
//!
//! Nothing here asks a window, a disk or a clock.

use std::sync::atomic::{AtomicU64, Ordering};

/// One ask, by a number that no other ask has had, in this Thread or in any other: a stale answer that was made for one Thread is never taken for the answer of another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request(u64);

impl Request {
    /// The number of an ask that the window is about to begin to answer.
    pub fn next() -> Request {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Request(LAST.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// The newest ask whose answer is still wanted, where there is one.
#[derive(Default)]
pub(super) struct Requests {
    newest: Option<Request>,
}

impl Requests {
    /// `request` is the newest ask from now on: whatever was on its way before it is not wanted any more.
    pub fn begin(&mut self, request: Request) {
        self.newest = Some(request);
    }

    /// Whether the answer to `request` is wanted, and the answer is taken once: it is wanted where it is the newest ask and nothing has put the asks away since.
    pub fn take(&mut self, request: Request) -> bool {
        let wanted = self.newest == Some(request);
        if wanted {
            self.newest = None;
        }
        wanted
    }

    /// The card was put away, or `Switch to ...` was pressed on it: the answers that are on their way are for something that is gone.
    pub fn put_away(&mut self) {
        self.newest = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_an_older_ask_that_comes_back_last_is_not_wanted() {
        let mut asks = Requests::default();
        let (older, newer) = (Request::next(), Request::next());
        asks.begin(older);
        asks.begin(newer);
        assert!(asks.take(newer), "the answer of the newest ask is the card's");
        assert!(!asks.take(older), "the older one came back last, and it is for what was asked before");
    }

    #[test]
    fn the_answer_of_an_older_ask_that_comes_back_first_is_not_wanted_and_leaves_the_newer_wanted() {
        let mut asks = Requests::default();
        let (older, newer) = (Request::next(), Request::next());
        asks.begin(older);
        asks.begin(newer);
        assert!(!asks.take(older), "the older answer is for what was asked before");
        assert!(asks.take(newer), "and it did not use up the answer that is wanted");
    }

    #[test]
    fn an_answer_is_taken_once() {
        let mut asks = Requests::default();
        let ask = Request::next();
        asks.begin(ask);
        assert!(asks.take(ask));
        assert!(!asks.take(ask), "the same answer twice is not a second card");
    }

    #[test]
    fn asks_that_were_put_away_are_not_answered_and_the_next_ask_is() {
        let mut asks = Requests::default();
        let (gone, next) = (Request::next(), Request::next());
        asks.begin(gone);
        asks.put_away();
        assert!(!asks.take(gone), "the card was put away or switched by, so what was on its way is for nothing");
        asks.begin(next);
        assert!(asks.take(next), "a later ask is answered as it always was");
    }

    #[test]
    fn nothing_that_was_not_asked_for_is_wanted_and_no_two_asks_have_one_number() {
        let mut asks = Requests::default();
        let (one, two) = (Request::next(), Request::next());
        assert_ne!(one, two);
        assert!(!asks.take(one), "no ask was begun in this Thread");
        asks.begin(one);
        assert!(!asks.take(two), "an answer of another number is not this ask's");
        assert!(asks.take(one));
    }
}
