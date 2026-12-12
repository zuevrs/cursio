//! What the Thread is told of the two calls that Hermes Agent makes for its own books: its search for tools, whose answer is the tools that match, written for its model, and the call that writes its list of tasks,
//! which the plan card draws. The frames are those of `hermes-1.0.0-plan` (T1 and its end, T3 and the plan that came with its end), with the answer of the search cut short where its lines go on the same way.

use super::*;
use crate::vendors::VendorId;

/// A transcript that reads what Hermes Agent says as its card says it.
fn hermes() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.quirks = Some(VendorId::Hermes.spec().acp_quirks);
    transcript
}

const ANSWER: &str = "tool_search result\n- **queries:** 1 item\n  1. todo list track tasks\n- **total_available:** 5\n- **results:** 1 item\n  1.\n    - **query:** todo list track tasks\n    - **matches:** 1 item\n      1. todo_list\n- **tools:**\n  - **todo_list:**\n    - **source:** plugin\n    - **source_name:** todo\n- **connectors:**\n  - **status:** not_set_up";

const LIST: &str = "todo_list result\n- **todos:** 2 items\n  1. Load and set up the to-do tool\n    - **id:** 1\n    - **status:** in_progress\n  2. Record a plan\n    - **id:** 2\n    - **status:** pending\n- **revision:** 1";

fn search_begins() -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "T1", "kind": "other", "locations": [],
        "title": "tool_search: Searching tools \u{b7} todo list track tasks", "rawInput": {"queries": ["todo list track tasks"]},
    })
}

fn list_begins(title: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "T3", "kind": "other", "locations": [], "title": title,
        "rawInput": {"merge": false, "todos": [{"id": "1", "content": "Load and set up the to-do tool", "status": "in_progress"}, {"id": "2", "content": "Record a plan", "status": "pending"}]},
    })
}

fn ends(id: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "kind": "other", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// The title that a call begins with, as the window is told it.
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

#[test]
fn the_call_that_writes_the_list_of_tasks_begins_as_an_update_of_todos_and_the_plan_is_still_drawn() {
    for title in ["todo_list: planning 2 task(s)", "todo_list: updating 2 task(s)"] {
        let mut transcript = hermes();
        let (said, kind) = began_as(&transcript.update(&list_begins(title)));
        assert!(crate::activity::is_todo_update(&said, &kind), "{title}: {said} {kind}");
        let draws = transcript.update(&ends("T3", LIST));
        assert!(draws.iter().any(|draw| matches!(draw, Draw::Ended { ok: true, .. })), "{draws:?}");
        // The plan of the agent comes as an update of its own and is not read from the title of the call.
        let plan = transcript.update(&json!({"sessionUpdate": "plan", "entries": [
            {"content": "Load and set up the to-do tool", "priority": "medium", "status": "in_progress"},
            {"content": "Record a plan", "priority": "medium", "status": "pending"},
        ]}));
        assert!(plan.iter().any(|draw| matches!(draw, Draw::Plan(steps) if steps.len() == 2)), "{plan:?}");
    }
}

#[test]
fn a_call_of_a_tool_with_the_name_of_the_list_and_other_words_stays_a_row() {
    for title in ["todo_list", "todo_list:", "todo_listing: planning 2 task(s)", "my_todo_list: planning 2 task(s)"] {
        let mut transcript = hermes();
        let (said, kind) = began_as(&transcript.update(&list_begins(title)));
        assert!(!crate::activity::is_todo_update(&said, &kind), "{title}: {said} {kind}");
    }
}
