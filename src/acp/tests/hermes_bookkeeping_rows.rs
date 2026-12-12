//! What the Thread is told of the search for tools that Hermes Agent makes for its own books: its answer is the tools that match, written for its model, and the row has the words of the search and none of the answer. The
//! frames are those of `hermes-1.0.0-plan` (T1 and its end), with the answer cut short where its lines go on the same way.

use super::*;
use crate::vendors::VendorId;

/// A transcript that reads what Hermes Agent says as its card says it.
fn hermes() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Hermes.spec().acp_quirks);
    transcript
}

const ANSWER: &str = "tool_search result\n- **queries:** 1 item\n  1. todo list track tasks\n- **total_available:** 5\n- **results:** 1 item\n  1.\n    - **query:** todo list track tasks\n    - **matches:** 1 item\n      1. todo_list\n- **tools:**\n  - **todo_list:**\n    - **source:** plugin\n    - **source_name:** todo\n- **connectors:**\n  - **status:** not_set_up";

fn search_begins() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "T1", "kind": "other", "locations": [],
        "title": "tool_search: Searching tools \u{b7} todo list track tasks", "rawInput": {"queries": ["todo list track tasks"]},
    })
}

fn ends(id: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "kind": "other", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// The title and the kind that a call begins with, as the window is told them.
fn began_as(draws: &[Draw]) -> (String, String) {
    let began: Vec<_> = draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Began { title, kind, .. } => Some((title.clone(), kind.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(began.len(), 1, "one beginning: {draws:?}");
    began[0].clone()
}

#[test]
fn the_search_for_tools_has_its_words_for_a_row_and_none_of_the_answer_that_is_the_models() {
    let mut transcript = hermes();
    let (title, kind) = began_as(&transcript.update(&search_begins()));
    assert_eq!((title.as_str(), kind.as_str()), ("Search tools: todo list track tasks", "other"));
    let draws = transcript.update(&ends("T1", ANSWER));
    let ended: Vec<_> = draws.iter().filter_map(|draw| if let Draw::Ended { title, ok, details, .. } = draw { Some((title.as_str(), *ok, details.len())) } else { None }).collect();
    assert_eq!(ended, [("Search tools: todo list track tasks", true, 0)], "{draws:?}");
    assert!(!draws.iter().any(|draw| matches!(draw, Draw::Output { .. })), "nothing of the answer is kept to be shown whole: {draws:?}");
}
