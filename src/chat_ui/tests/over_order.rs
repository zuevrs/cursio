//! What stands over the field in the flow is ONE thing at a time (`over_order.rs`, his A1146): the order of the kinds and the one rule that a place that is taken stays taken for the kinds
//! that come after. Pure: no window, the kinds are asked as the composer asks them.

use crate::chat_ui::over_order::{Held, Over};

/// Where a kind stands in the order, said by a match with no wildcard so that a kind added later has to be given its place here too.
fn rank(kind: Over) -> usize {
    match kind {
        Over::Leaving => 0,
        Over::Preview => 1,
        Over::Range => 2,
        Over::Delegate => 3,
        Over::PluginAct => 4,
        Over::Budget => 5,
        Over::Unsent => 6,
        Over::Continuing => 7,
        Over::Compact => 8,
        Over::Lost => 9,
        Over::Notice => 10,
        Over::Ahead => 11,
        Over::Later => 12,
    }
}

#[test]
fn the_order_names_every_kind_once_and_puts_what_stops_the_person_before_what_offers_and_what_tells() {
    let mut ranks: Vec<usize> = Over::ORDER.iter().map(|kind| rank(*kind)).collect();
    assert_eq!(ranks, (0..Over::ORDER.len()).collect::<Vec<_>>(), "each kind once, in the order that the match says");
    ranks.dedup();
    assert_eq!(ranks.len(), Over::ORDER.len());
    // A switch that waits and a budget that holds every send come before the offers; the offers before what only gives back or tells. MENDED to the new fact: the card of what another agent
    // would receive (a look that the person asked for) stands after the card that asks about the programs and before the rest, so that a card that was asked for is never covered by an offer.
    assert!(rank(Over::Leaving) < rank(Over::Preview) && rank(Over::Preview) < rank(Over::Budget));
    // MENDED to the new fact: the card of a run of messages that the person picked to copy is the second look that was asked for, and stands right after the first, before the budget and every offer.
    assert!(rank(Over::Preview) < rank(Over::Range) && rank(Over::Range) < rank(Over::Budget));
    // MENDED to the new fact: work that the assistant would hand to another agent asks for a yes, so it stands after the card that a person asked for and before every other offer.
    assert!(rank(Over::Range) < rank(Over::Delegate) && rank(Over::Delegate) < rank(Over::Budget));
    // MENDED to the new fact: what a plugin made of words that the person chose (a card that was asked for, as the one of the hand-off is) stands right after it, before the budget and every offer, so that a
    // card that was asked for is never covered by an offer.
    assert!(rank(Over::Preview) < rank(Over::PluginAct) && rank(Over::PluginAct) < rank(Over::Budget));
    assert!(rank(Over::Budget) < rank(Over::Continuing));
    // A switch that waits and a budget that holds every send come before the offers; the offers before what only gives back or tells.
    // (Mended to the new fact: the person's own message that the agent may not have stands after the budget and before every offer to go on, for a `Continue` would go on from a turn that
    // the agent never began.)
    assert!(rank(Over::Leaving) < rank(Over::Budget) && rank(Over::Budget) < rank(Over::Unsent) && rank(Over::Unsent) < rank(Over::Continuing));
    assert!(rank(Over::Continuing) < rank(Over::Compact) && rank(Over::Compact) < rank(Over::Lost));
    assert!(rank(Over::Lost) < rank(Over::Notice) && rank(Over::Notice) < rank(Over::Ahead));
}

/// The composer's loop, as a test makes it: each kind in the order says whether it has something to draw, and the first that has takes the place.
fn stands(wants: impl Fn(Over) -> bool, asking: bool) -> Vec<Over> {
    let mut held = Held::begin(asking);
    Over::ORDER.iter().filter_map(|kind| held.take(wants(*kind).then_some(*kind))).collect()
}

#[test]
fn of_every_set_of_kinds_that_want_to_stand_the_first_of_the_order_does_and_no_other() {
    for set in 0u32..(1 << Over::ORDER.len()) {
        let wants = |kind: Over| set & (1 << rank(kind)) != 0;
        let drawn = stands(wants, false);
        let first = Over::ORDER.iter().copied().find(|kind| wants(*kind));
        assert_eq!(drawn.first().copied(), first, "set {set:08b}: the first that wants stands");
        assert!(drawn.len() <= 1, "set {set:08b}: never two at once: {drawn:?}");
    }
}

#[test]
fn a_question_of_the_thread_takes_the_place_before_any_kind_is_asked_and_a_kind_that_draws_nothing_leaves_it_free() {
    for set in 0u32..(1 << Over::ORDER.len()) {
        assert!(stands(|kind| set & (1 << rank(kind)) != 0, true).is_empty(), "set {set:08b}: nothing stands over the question's card");
    }
    let mut held = Held::begin(false);
    assert_eq!(held.take(None::<u8>), None);
    assert!(!held.is_taken(), "a kind that has nothing to draw does not take the place");
    assert_eq!(held.take(Some(1u8)), Some(1));
    assert!(held.is_taken());
    assert_eq!(held.take(Some(2u8)), None, "what comes after is not kept");
    assert!(held.is_taken(), "and the place stays taken");
}
