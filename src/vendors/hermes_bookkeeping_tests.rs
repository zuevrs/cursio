//! What Hermes Agent's card makes of the two calls that it makes for its own books: the search for tools (`tool_search`), whose answer is the tools that match, written for its model, and the call that writes its list of
//! tasks (`todo_list`), which the plan card draws. The frames are the real ones of Hermes Agent 1.0.0 (`captures/hermes-1.0.0-plan.jsonl`: frames 14 and 15 for the search, 20 for the list), the answer cut short where
//! its lines go on the same way. The rest are the titles and the texts that only look like those, which must be left as they came.

use super::{CallWords, Reworded, VendorId};
use crate::activity;
use serde_json::{Value, json};

fn block(words: &str) -> Value {
    json!({"content": {"text": words, "type": "text"}, "type": "content"})
}

/// An update of a completed call whose content is the blocks given.
fn update_of(blocks: Vec<Value>) -> Value {
    json!({"content": blocks, "kind": "other", "status": "completed", "toolCallId": "T1", "sessionUpdate": "tool_call_update"})
}

fn said_by(words: &str) -> Option<Value> {
    VendorId::Hermes.spec().acp_quirks.result_without_marks(&update_of(vec![block(words)]))
}

fn titled(card: VendorId, title: &str, kind: &str) -> Option<Reworded> {
    card.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places: None })
}

/// The answer of the real search (frame 15), cut where the description of the tool went on.
const FOUND: &str = "tool_search result\n- **queries:** 1 item\n  1. todo list track tasks\n- **total_available:** 5\n- **results:** 1 item\n  1.\n    - **query:** todo list track tasks\n    - **matches:** 1 item\n      1. todo_list\n- **tools:**\n  - **todo_list:**\n    - **source:** plugin\n    - **source_name:** todo\n- **connectors:**\n  - **status:** not_set_up\n  - **hint:** Hosted connectors are not set up for this user yet.";

#[test]
fn the_answer_of_the_search_for_tools_is_the_models_and_the_row_says_none_of_it() {
    let said = said_by(FOUND).expect("the real answer");
    assert_eq!(said["content"], json!([]), "the block that said nothing is no block");
    // The rest of the frame is as it came: its status and its call.
    assert_eq!(said["status"], json!("completed"));
    assert_eq!(said["toolCallId"], json!("T1"));
}

#[test]
fn only_the_block_that_is_the_answer_of_the_search_is_cut_and_the_others_stay_where_they_are() {
    let update = update_of(vec![block("a note first"), block(FOUND), block("a note last")]);
    let said = VendorId::Hermes.spec().acp_quirks.result_without_marks(&update).expect("one block is the adapter's");
    assert_eq!(said["content"], json!([block("a note first"), block("a note last")]));
}

#[test]
fn a_text_that_only_looks_like_the_answer_of_the_search_is_left_as_it_came() {
    for words in [
        // The first line without its second, or with another in its place.
        "tool_search result\n",
        "tool_search result",
        "tool_search result\n- **error:** no tool matches",
        "tool_search result\n  - **queries:** 1 item",
        "tool_search result\n\n- **queries:** 1 item",
        "tool_search result\n* **queries:** 1 item",
        "tool_search result\n- **query:** todo",
        // A first line that is not the adapter's.
        "tool_search results\n- **queries:** 1 item",
        "tool_searches result\n- **queries:** 1 item",
        "tool_search  result\n- **queries:** 1 item",
        "Tool_search result\n- **queries:** 1 item",
        "my tool_search result\n- **queries:** 1 item",
        "tool_search result: - **queries:** 1 item",
        // The second line without a first.
        "- **queries:** 1 item",
        "",
    ] {
        assert_eq!(said_by(words), None, "{words:?}");
    }
}

#[test]
fn a_search_that_answers_in_the_shape_of_any_other_result_is_read_as_one() {
    let said = said_by("tool_search result\n- **result:** []").expect("the mark and its words");
    assert_eq!(said["content"], json!([block("[]")]));
}

#[test]
fn the_call_that_writes_the_list_of_tasks_is_said_as_an_update_of_todos_which_has_no_row() {
    // Frame 20 of the real wire and its second telling, and the words round them.
    for title in ["todo_list: planning 3 task(s)", "todo_list: updating 3 task(s)", "todo_list: updating 1 task(s)", "  todo_list:   updating 3 task(s) \n"] {
        assert_eq!(titled(VendorId::Hermes, title, "other"), Some(Reworded::titled(activity::TODO_UPDATE)), "{title:?}");
    }
    // What it is said as is what the Thread leaves out of its rows.
    assert!(activity::is_todo_update(activity::TODO_UPDATE, "other"));
}

#[test]
fn a_title_that_only_looks_like_the_call_of_the_list_is_left_as_it_came() {
    for title in [
        "todo_list",
        "todo_list:",
        "todo_list: ",
        "todo_list:   \t",
        "Todo_list: planning 3 task(s)",
        "todo_listing: planning 3 task(s)",
        "my_todo_list: planning 3 task(s)",
        " x todo_list: planning 3 task(s)",
        "todo list: planning 3 task(s)",
        "todo_list : planning 3 task(s)",
        "todo_list - planning 3 task(s)",
        "",
    ] {
        assert_eq!(titled(VendorId::Hermes, title, "other"), None, "{title:?}");
    }
}

#[test]
fn a_call_of_another_kind_with_the_words_of_the_list_is_left_as_it_came() {
    for kind in ["execute", "read", "edit", "search", "fetch", "think", "delete", "move", ""] {
        assert_eq!(titled(VendorId::Hermes, "todo_list: planning 3 task(s)", kind), None, "{kind:?}");
    }
}

#[test]
fn no_other_card_says_the_two_calls_as_hermes_does() {
    let found = update_of(vec![block(FOUND)]);
    for id in VendorId::ALL {
        let is_hermes = id == VendorId::Hermes;
        assert_eq!(id.spec().acp_quirks.result_without_marks(&found).is_some(), is_hermes, "{}", id.spec().key);
        assert_eq!(titled(id, "todo_list: planning 3 task(s)", "other").is_some(), is_hermes, "{}", id.spec().key);
    }
}
