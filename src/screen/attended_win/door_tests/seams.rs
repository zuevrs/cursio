//! The instants at which a person's hand can land in the work of the door, for the tests that put one there.
//!
//! Every request that crosses the relay (from the host to the door) or the adapter's boundary (from the door to the adapter) is an instant before it and an instant after it. A test says at which of
//! them, once, a hand lands (`cut`), and what the hand does is its own closure: it runs on the same thread, in the middle of whatever was under way, so the order of events is the one that the test
//! asks for, every time, with no clock and no second thread. The requests that a hand makes itself are no instants of the walk: they are what the hand does (`busy`).
//!
//! A hand must not assert: the controller takes what an adapter's call does as the adapter's, and a failed assertion in it would be taken for a refusal. It writes down what it saw and the test reads it.

use crate::unpoisoned::Locked as _;
use std::sync::Mutex;

/// What a hand does when it lands.
pub(super) type Deed = Box<dyn FnOnce() + Send>;

/// An instant that was passed: its place, what the adapter answered (at the instants after a request of the adapter's), and, at the answers to a show or an act, whether the host held the lease
/// back or had none when the answer came.
#[derive(Clone, Debug)]
pub(super) struct Pass {
    pub(super) place: String,
    pub(super) ok: Option<bool>,
    pub(super) blocked: bool,
}

impl Pass {
    /// The pass as a line of a failure: the place, and `=ok` or `=no` where the adapter answered, and `!` where the host held the lease back at that answer.
    pub(super) fn said(&self) -> String {
        let answer = match self.ok {
            Some(true) => "=ok",
            Some(false) => "=no",
            None => "",
        };
        format!("{}{answer}{}", self.place, if self.blocked { "!" } else { "" })
    }
}

/// Where a hand lands.
pub(super) enum Cut {
    /// At the instant with this number, counted from `begin`, from 0.
    At(usize),
    /// At the `nth` time (from 0) that this place is passed.
    Place(&'static str, usize),
}

#[derive(Default)]
struct Inside {
    counting: bool,
    busy: bool,
    count: usize,
    cut: Option<(Cut, Deed)>,
    late: Vec<(&'static str, Deed)>,
    trace: Vec<Pass>,
}

/// The instants of one test.
#[derive(Default)]
pub(super) struct Seams {
    inside: Mutex<Inside>,
    sees: Mutex<Option<Box<dyn Fn() -> bool + Send + Sync>>>,
}

impl Seams {
    /// Starts the count at 0 with nothing passed: what is passed before is nobody's instant.
    pub(super) fn begin(&self) {
        let mut inside = self.inside.locked();
        inside.counting = true;
        inside.count = 0;
        inside.trace.clear();
    }

    /// Stops the count: what is passed after is nobody's instant.
    pub(super) fn end(&self) {
        self.inside.locked().counting = false;
    }

    /// The hand that lands at `cut`, once.
    pub(super) fn cut(&self, cut: Cut, hand: Deed) {
        self.inside.locked().cut = Some((cut, hand));
    }

    /// A hand that lands when a hand's own work reaches `place`: the first hand is then half done. It lands once.
    pub(super) fn late(&self, place: &'static str, hand: Deed) {
        self.inside.locked().late.push((place, hand));
    }

    /// Runs what a hand does from the test itself, as the first hand of a walk: its requests are its own, and a late hand lands in them.
    pub(super) fn as_a_hand(&self, work: impl FnOnce()) {
        self.inside.locked().busy = true;
        work();
        self.inside.locked().busy = false;
    }

    /// How the host stands, for the answers that are put in the trace: whether it holds the lease back or has none.
    pub(super) fn sees(&self, blocked: impl Fn() -> bool + Send + Sync + 'static) {
        *self.sees.locked() = Some(Box::new(blocked));
    }

    pub(super) fn trace(&self) -> Vec<Pass> {
        self.inside.locked().trace.clone()
    }

    /// An instant: `place`, with whether the adapter said yes where the instant follows a request of the adapter's.
    pub(super) fn pass(&self, place: &str, ok: Option<bool>) {
        let busy = {
            let inside = self.inside.locked();
            if !inside.counting {
                return;
            }
            inside.busy
        };
        if busy {
            let late = {
                let mut inside = self.inside.locked();
                let found = inside.late.iter().position(|(at, _)| *at == place);
                found.map(|n| inside.late.remove(n).1)
            };
            if let Some(hand) = late {
                hand();
            }
            return;
        }
        let blocked = matches!(place, "gate:show:after" | "gate:act:after") && self.sees.locked().as_ref().is_some_and(|sees| sees());
        let hand = {
            let mut inside = self.inside.locked();
            let at = inside.count;
            inside.count += 1;
            let earlier = inside.trace.iter().filter(|pass| pass.place == place).count();
            inside.trace.push(Pass { place: place.to_string(), ok, blocked });
            let lands = match &inside.cut {
                Some((Cut::At(wanted), _)) => *wanted == at,
                Some((Cut::Place(wanted, nth), _)) => *wanted == place && *nth == earlier,
                None => false,
            };
            if lands {
                inside.busy = true;
                inside.trace.push(Pass { place: "hand".to_string(), ok: None, blocked: false });
                inside.cut.take().map(|(_, hand)| hand)
            } else {
                None
            }
        };
        if let Some(hand) = hand {
            hand();
            self.inside.locked().busy = false;
        }
    }
}
