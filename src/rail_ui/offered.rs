//! The reply that a card hands over with its `Open in Thread` (`rail::hand_over::transfer` holds the rule of it; `replies` the store of the words). The card makes ONE offer of what its field
//! holds, the shell takes it once the pane is in front and brings it to the Thread, and the Thread says it is in, or that it is not: the words are let go of in the store only then.
//! Nothing here sends: a reply that arrives is a draft of the Thread.

use super::replies;
use crate::rail::draft::{Reply, Target};
use crate::rail::hand_over::transfer::{Choice, Confirmed, Handoff, Handoffs, Landing, Refused};
use crate::rail::{Agent, Key};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// How long an offer is good for. The press that makes it brings the pane in front in the same breath; one that is older was never carried (the pane could not be shown), and is let go
/// of rather than put into a Thread at some later press of the tile. The reply is in the card as it was.
const FRESH: Duration = Duration::from_secs(5);

/// A reply that a card offered and that no Thread has taken yet.
struct Offered {
    key: Key,
    handoff: Handoff,
    reply: Reply,
    at: Instant,
}

#[derive(Default)]
struct Hands {
    handoffs: Handoffs,
    offered: Vec<Offered>,
}

thread_local! {
    static HANDS: RefCell<Hands> = RefCell::new(Hands::default());
}

/// The card of `agent` offers what its field holds (`reply`). A card has one offer at a time: a second press makes the first void, so that a click that is made twice is one handoff. False
/// where there is nothing to offer: no words, or a card that has no reply to write (an own answer, an outside agent).
pub(crate) fn offer(agent: &Agent, reply: Reply) -> bool {
    let Some(target) = replies::target_of(agent) else {
        return false;
    };
    let handoff = replies::with(|drafts| HANDS.with(|hands| hands.borrow_mut().handoffs.offer(drafts, &target, reply.clone())));
    let Some(handoff) = handoff else {
        return false;
    };
    HANDS.with(|hands| {
        let mut hands = hands.borrow_mut();
        hands.offered.retain(|offered| offered.key != agent.key);
        hands.offered.push(Offered { key: agent.key.clone(), handoff, reply, at: Instant::now() });
    });
    true
}

/// What the card of `key` offered, once, as the pane is brought in front. None where nothing was offered, or the offer is stale (it is let go of, and the reply is in the card).
pub(crate) fn take_offer(key: &Key) -> Option<(Handoff, Reply)> {
    let offered = HANDS.with(|hands| {
        let mut hands = hands.borrow_mut();
        let ix = hands.offered.iter().position(|offered| &offered.key == key)?;
        Some(hands.offered.remove(ix))
    })?;
    if offered.at.elapsed() > FRESH {
        fail(&offered.handoff);
        return None;
    }
    Some((offered.handoff, offered.reply))
}

/// The Thread at `at`, whose field holds `field`, is ready for the words of `handoff` (`Handoffs::claim`).
pub(crate) fn claim(handoff: &Handoff, at: &Target, field: &str, choice: Option<Choice>) -> Result<Landing, Refused> {
    replies::with(|drafts| HANDS.with(|hands| hands.borrow_mut().handoffs.claim(drafts, handoff, at, field, choice)))
}

/// The Thread says the words are in its field: the reply is let go of in the store (unless the person wrote on in the card since).
pub(crate) fn confirm(handoff: &Handoff) -> Confirmed {
    replies::with(|drafts| HANDS.with(|hands| hands.borrow_mut().handoffs.confirm(drafts, handoff)))
}

/// The words did not get there: the reply is where it was, and nothing is tried again.
pub(crate) fn fail(handoff: &Handoff) {
    replies::with(|drafts| HANDS.with(|hands| hands.borrow_mut().handoffs.fail(drafts, handoff)));
}

/// Forgets every offer, for a test that goes on to another window over the same thread.
#[cfg(test)]
pub(crate) fn forget_all() {
    HANDS.with(|hands| *hands.borrow_mut() = Hands::default());
}
