//! The title that the card of a Hermes Agent `delegate_task` call is given from its first goal (`first_goal`, read in `helper_frame`): a goal that is too long for it is cut where a whole
//! letter ends, never between the two halves of a flag, the letter and its accent, or the people of a family. Stand-in frames of the shape that 0.23.6 sent; no agent is run.

use super::reword::HelperFrame;
use super::VendorId;
use serde_json::{Value, json};

/// The most characters that a title keeps of a goal, as the card says it (`MOST_GOAL`).
const MOST_GOAL: usize = 120;

/// The call as Hermes Agent sends it for one goal: its own title (it cuts that at forty characters itself) and a content of `Delegating 1 tasks`, a blank line, and the goal with its number.
fn delegation(goal: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "call_goal",
        "title": "delegate_task: 1 tasks: Read the file README.md in the fold...",
        "kind": "execute",
        "status": "pending",
        "content": [{"type": "content", "content": {"type": "text", "text": format!("Delegating 1 tasks\n\n1. {goal}")}}],
    })
}

/// The title of the card that the Thread draws for a call whose first goal is `goal`.
fn title_for(goal: &str) -> String {
    match VendorId::Hermes.spec().acp_quirks.helper_frame(&delegation(goal), None) {
        Some(HelperFrame::Said { update, .. }) => update["title"].as_str().expect("the card gives the call a title").to_string(),
        other => panic!("a delegation is read as the call of a helper: {other:?}"),
    }
}

#[test]
fn a_goal_that_is_cut_for_the_title_is_cut_between_whole_letters() {
    // A flag, a letter with its accent and a family each are one letter of two to five characters, and the cut falls in the middle of them.
    for tail in ["\u{1f1e9}\u{1f1ea}", "e\u{301}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"] {
        let goal = format!("{}{tail} and the rest of the goal", "x".repeat(MOST_GOAL - 2));
        let title = title_for(&goal);
        assert_eq!(title, format!("{}\u{2026}", "x".repeat(MOST_GOAL - 2)), "the letter {tail:?} does not fit and is left out whole, not torn");
    }
}

#[test]
fn a_goal_with_no_such_letter_at_the_cut_keeps_what_it_always_kept() {
    // Plain text: the title is the goal cut at `MOST_GOAL` characters, the last of them the three dots' one.
    let title = title_for(&"x".repeat(MOST_GOAL + 30));
    assert_eq!(title, format!("{}\u{2026}", "x".repeat(MOST_GOAL - 1)));
    // A goal that fits is not cut, whatever it ends with.
    let fits = format!("{}\u{1f1e9}\u{1f1ea}", "x".repeat(MOST_GOAL - 2));
    assert_eq!(title_for(&fits), fits);
}
