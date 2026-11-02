//! The words of a failure that says a session cannot be opened in this Thread and that a new tab opens it (`fix172` t2b), and how the window knows them: the two
//! refusals of omp's bridge that a new tab mends have them, and no other failure is taken for them.

use super::*;
use crate::acp::omp_rpc::{SESSION_BY_ITS_ID, SESSION_OF_ANOTHER_FOLDER};

/// The note that the engine makes of an answer of the agent to a session that was asked for in a Thread that is up (`engine/swap.rs`).
fn note(why: &str) -> String {
    format!("Could not open that session: {why}")
}

#[test]
fn both_refusals_of_the_bridge_that_a_new_tab_mends_are_known() {
    assert!(is_new_tab_note(&note(SESSION_OF_ANOTHER_FOLDER)));
    assert!(is_new_tab_note(&note(SESSION_BY_ITS_ID)));
}

#[test]
fn a_failure_that_names_no_way_is_not_taken_for_them() {
    for why in ["omp cancelled the switch to that session", "omp could not switch to that session", "Session not found", ""] {
        assert!(!is_new_tab_note(&note(why)), "{why:?}");
    }
    // The words of a refusal on their own, or after another beginning, are no note of that kind.
    assert!(!is_new_tab_note(SESSION_OF_ANOTHER_FOLDER));
    assert!(!is_new_tab_note("no session: omp does not have the session 019a"));
    assert!(!is_new_tab_note(&instruction_note(&["AGENTS.md".to_string()], 0)));
}
