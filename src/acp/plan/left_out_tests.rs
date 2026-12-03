//! The roster of helpers keeps the newest `MOST_AGENTS` and used to let the oldest go without a word (b2673). It counts what it let go of now, and says the count when it first passes one, ten, a
//! hundred and so on, so that a Thread that ran for a long time can tell a person that its list is not the whole of what ran.

use super::*;

fn started(id: &str) -> Value {
    json!({"type": "subagent_lifecycle", "payload": {"id": id, "agent": "explore", "status": "started", "index": 0}})
}

#[test]
fn a_roster_that_is_not_over_its_bound_has_left_nothing_out_and_says_nothing() {
    let mut roster = Roster::default();
    for at in 0..MOST_AGENTS {
        roster.frame(&started(&format!("id-{at}")));
        assert_eq!(roster.left_out_news(), None);
    }
    assert_eq!((roster.agents().len(), roster.left_out()), (MOST_AGENTS, 0));
}

#[test]
fn a_roster_counts_the_helpers_it_let_go_of_and_says_it_at_one_ten_and_a_hundred() {
    let mut roster = Roster::default();
    let mut said = Vec::new();
    for at in 0..MOST_AGENTS + 120 {
        roster.frame(&started(&format!("id-{at}")));
        said.extend(roster.left_out_news());
    }
    assert_eq!(roster.agents().len(), MOST_AGENTS, "the list is still bounded");
    assert_eq!(roster.left_out(), 120);
    assert_eq!(said, [1, 10, 100], "the count is said where it first passes a power of ten, once each");
    assert_eq!(roster.left_out_news(), None, "and nothing is said again for the same count");
}

#[test]
fn a_helper_that_is_told_again_is_no_new_one_and_leaves_nothing_out() {
    let mut roster = Roster::default();
    for at in 0..MOST_AGENTS {
        roster.frame(&started(&format!("id-{at}")));
    }
    // An id that the roster has is changed in its place: nobody has to go for it.
    let mut again = started("id-5");
    again["payload"]["description"] = json!("Find the loader");
    assert!(roster.frame(&again));
    assert_eq!(roster.left_out(), 0);
}
