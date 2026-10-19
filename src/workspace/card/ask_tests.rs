//! The words of the line of an agent that is asked when it is clicked (a row of Sessions under the earlier sessions): what its quiet word
//! on the right says that the click does.

use super::*;

#[test]
fn a_row_that_starts_an_agent_says_load_and_not_show() {
    // Not asked yet, nothing kept, nothing failed: the click starts the agent for a moment to list its sessions.
    assert_eq!(ask_offer(false, false, false), Some("Load"));
}

#[test]
fn what_a_row_offers_follows_where_it_stands() {
    let table = [
        // (asking, failed, kept) -> what the row offers
        ((true, false, false), None),
        ((true, true, true), None),
        ((false, true, false), Some("Retry")),
        ((false, true, true), Some("Retry")),
        ((false, false, true), Some("Refresh")),
        ((false, false, false), Some("Load")),
    ];
    for ((asking, failed, kept), offer) in table {
        assert_eq!(ask_offer(asking, failed, kept), offer, "asking {asking}, failed {failed}, kept {kept}");
    }
    // No word that a person reads as opening a list that is already there.
    for state in [(false, false, false), (false, true, false), (false, false, true)] {
        assert_ne!(ask_offer(state.0, state.1, state.2), Some("Show"));
    }
}
