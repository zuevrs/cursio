//! The line that says how a tab stands, cut into the reason and what is said after it for the well of the tab's card (`reason_and_message`). Logic only: where the line is cut, never what the
//! well looks like.

use super::*;

#[test]
fn a_line_is_cut_at_the_first_colon_into_the_reason_and_what_follows_it() {
    assert_eq!(reason_and_message("Needs you: Drop the legacy table?"), ("Needs you", Some("Drop the legacy table?")));
    assert_eq!(reason_and_message("Needs approval: run git push"), ("Needs approval", Some("run git push")));
    assert_eq!(reason_and_message("Failed: cargo test: 2 failed"), ("Failed", Some("cargo test: 2 failed")), "only the first colon cuts: what failed may have its own");
}

#[test]
fn a_line_with_nothing_after_the_reason_is_the_reason_alone() {
    assert_eq!(reason_and_message("Needs you"), ("Needs you", None));
    assert_eq!(reason_and_message("Failed"), ("Failed", None));
    assert_eq!(reason_and_message("Needs you: "), ("Needs you: ", None), "a colon with no words after it says nothing more");
    assert_eq!(reason_and_message(""), ("", None));
}

#[test]
fn a_colon_that_is_no_cut_is_left_in_the_words() {
    assert_eq!(reason_and_message("Needs you:an answer"), ("Needs you:an answer", None), "a colon with no space after it is part of a word");
    assert_eq!(reason_and_message(": a question"), (": a question", None), "no reason before it is no cut");
}

#[test]
fn what_a_calm_tab_says_is_a_line_with_its_age_and_the_well_is_for_what_is_loud() {
    // The age of a waiting tab goes after what it asks, as the line is made (`state_line`), and the cut keeps it with the words.
    let waiting = state_line(Some(AgentState::Waiting), "Needs you: Which branch?", None, Some(300)).expect("a waiting tab says a line");
    assert_eq!(waiting.1, Tone::Waiting);
    let (reason, message) = reason_and_message(&waiting.0);
    assert_eq!(reason, "Needs you");
    assert!(message.is_some_and(|message| message.starts_with("Which branch?")), "{waiting:?}");
    let working = state_line(Some(AgentState::Working), "Editing lib.rs", None, None).expect("a tab at work says a line");
    assert_eq!(working.1, Tone::Calm, "a tab at work is no well");
}
