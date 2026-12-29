//! The fact that Antigravity's card puts on the card of a helper that it started: the workspace the helper was given (`helper_frame`). A workspace that is too long for the line is cut where a
//! whole letter ends, never between the two halves of a flag, the letter and its accent, or the people of a family. Stand-in frames of the shape that 1.5.11 sent; no agent is run.

use super::reword::HelperFrame;
use super::VendorId;
use serde_json::{Value, json};

/// The most characters of a workspace that the fact keeps (`MOST_WORKSPACE`).
const MOST_WORKSPACE: usize = 40;

/// The call that starts a helper, as the agent words it: a prompt and a workspace in its input.
fn started(workspace: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_helper",
        "title": "Start a subagent",
        "kind": "other",
        "status": "in_progress",
        "rawInput": {"Prompt": "look at the tests", "Workspace": workspace},
    })
}

/// The fact that the card gives the helper's card for a call that names `workspace`, where it gives one.
fn fact_for(workspace: &str) -> Option<String> {
    match VendorId::Antigravity.spec().acp_quirks.helper_frame(&started(workspace), None) {
        Some(HelperFrame::Said { fact, .. }) => fact,
        other => panic!("a call that starts a helper is read as one: {other:?}"),
    }
}

#[test]
fn a_workspace_that_is_cut_for_the_fact_is_cut_between_whole_letters() {
    for tail in ["\u{1f1e9}\u{1f1ea}", "e\u{301}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"] {
        let place = format!("{}{tail}/tests", "a".repeat(MOST_WORKSPACE - 1));
        assert_eq!(fact_for(&place), Some(format!("workspace: {}", "a".repeat(MOST_WORKSPACE - 1))), "the letter {tail:?} does not fit and is left out whole, not torn");
    }
}

#[test]
fn a_workspace_with_no_such_letter_at_the_cut_keeps_what_it_always_kept() {
    assert_eq!(fact_for(&"a".repeat(MOST_WORKSPACE + 10)), Some(format!("workspace: {}", "a".repeat(MOST_WORKSPACE))));
    assert_eq!(fact_for("/work/project"), Some("workspace: /work/project".to_string()));
}
