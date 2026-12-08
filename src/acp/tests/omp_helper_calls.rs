//! The calls that the file of a helper holds are rows of its card, and a helper that made a thousand of them is not a thousand rows (b2831): the rows are cut at `MOST_CALLS`, and one
//! line says that more are left out, as it does for the words of a helper. The file is the lines that omp writes of a session; no real omp is run.

use super::*;
use crate::acp::omp_helper::{MOST_CALLS, Words};

/// What the file of a helper holds when it made `count` calls of a tool: the message that makes each and the result that ends it.
fn file_of_calls(count: usize) -> Vec<Value> {
    (0..count)
        .flat_map(|n| {
            let id = format!("call-{n}");
            [
                json!({"type": "message", "message": {"role": "assistant", "content": [{"type": "toolCall", "id": id, "name": "read", "arguments": {"path": format!("file-{n}.txt")}}]}}),
                json!({"type": "message", "message": {"role": "toolResult", "toolCallId": id, "content": [{"type": "text", "text": "done"}]}}),
            ]
        })
        .collect()
}

fn kind_of(update: &Value) -> &str {
    update["sessionUpdate"].as_str().unwrap_or_default()
}

#[test]
fn the_calls_that_the_file_of_a_helper_holds_are_cut_at_the_bound_and_one_line_says_so() {
    let mut words = Words::default();
    let (reading, _) = words.reading("helper-1", "card-1");
    let told = words.read(&reading, &file_of_calls(MOST_CALLS + 100));

    let made = |update: &&Value| kind_of(update) == "tool_call" && update["toolCallId"].as_str().is_some_and(|id| id.starts_with("helper-1:"));
    assert!(told.iter().filter(made).count() <= MOST_CALLS, "{} rows of calls were made, and the bound is {MOST_CALLS}", told.iter().filter(made).count());
    let ended = told.iter().filter(|update| kind_of(update) == "tool_call_update" && update["toolCallId"].as_str().is_some_and(|id| id.starts_with("helper-1:"))).count();
    assert_eq!(ended, told.iter().filter(made).count(), "each call that has a row has its end, and no call that has none has one");

    // One line says that more are left out: a row of the card that is a note, with these words.
    let left: Vec<&Value> = told.iter().filter(|update| update["toolCallId"] == "card-1:calls-left" && kind_of(update) == "tool_call_update").collect();
    assert_eq!(left.len(), 1, "one line, and not one for each call that is left out");
    assert_eq!(left[0]["content"][0]["content"]["text"], "More calls of this subagent are left out.");

    // The file is read again, as a chip that is pressed twice reads it: the line is not said again.
    let (again, _) = words.reading("helper-1", "card-1");
    let told = words.read(&again, &file_of_calls(MOST_CALLS + 100));
    assert!(told.iter().all(|update| update["toolCallId"] != "card-1:calls-left"), "said once for the helper: {told:?}");

    // A helper that made no more calls than the bound has all of them and no line.
    let mut words = Words::default();
    let (reading, _) = words.reading("helper-2", "card-2");
    let told = words.read(&reading, &file_of_calls(MOST_CALLS));
    assert_eq!(told.iter().filter(|update| kind_of(update) == "tool_call" && update["toolCallId"].as_str().is_some_and(|id| id.starts_with("helper-2:"))).count(), MOST_CALLS);
    assert!(told.iter().all(|update| update["toolCallId"] != "card-2:calls-left"));
}
