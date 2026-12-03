//! The head of the card of the agents says of the first helper at work what it is and what it does, and never the id that its agent gave it (b4859).

use super::*;
use crate::acp::plan::Subagent;

fn helper(agent: &str, id: &str, description: &str) -> Subagent {
    Subagent { agent: agent.into(), id: id.into(), description: description.into(), ..Subagent::default() }
}

#[test]
fn the_head_names_the_helper_and_what_it_does_and_never_the_id_that_its_agent_gave_it() {
    assert_eq!(subagent_summary(&helper("explore", "child-1", "Scout the build")), "\u{b7} explore: Scout the build");
    let call_id = "7f3c0c3e-52d1-4a8e-9a55-0d2f6f1f3b11";
    let head = subagent_summary(&helper("task", call_id, "Fix the login form"));
    assert_eq!(head, "\u{b7} task: Fix the login form");
    assert!(!head.contains(call_id) && !head.contains('#'), "no machine id in the line: {head}");
}

#[test]
fn a_helper_that_was_asked_nothing_that_can_be_said_is_named_by_its_kind_alone_and_not_by_its_handle() {
    assert_eq!(subagent_summary(&helper("explore", "call_9Zx", "")), "\u{b7} explore", "its handle is its kind and its id: the id is not said");
    assert_eq!(subagent_summary(&helper("explore", "c1", "  ")), "\u{b7} explore", "a line of spaces is nothing");
    // What it was told stands in the place of the line that says what it is for, as it does for its row.
    let named = Subagent { task: "the build".into(), ..helper("explore", "c1", "") };
    assert_eq!(subagent_summary(&named), "\u{b7} explore: the build");
    let told = Subagent { assignment: "read the logs".into(), ..helper("explore", "c1", "") };
    assert_eq!(subagent_summary(&told), "\u{b7} explore: read the logs");
}

#[test]
fn a_name_that_is_the_line_is_said_once_and_a_helper_with_no_kind_is_its_line() {
    assert_eq!(subagent_summary(&helper("explore", "c1", "explore")), "\u{b7} explore");
    assert_eq!(subagent_summary(&helper("", "c1", "Scout the build")), "\u{b7} Scout the build");
}
