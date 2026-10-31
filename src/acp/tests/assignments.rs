//! What a call that starts a child agent was sent to do reaches the window whole (`t2` of `build97_p3_threads_browser_computers`): the card that rests on the child's row reads it.
//! `child::about_of` keeps the first line of the words for the row; these tests read the rest, in the way that each agent says it.

use super::*;

/// A conversation of a Thread, begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// What the window was told of what children were sent to do, as `(call, words)`.
fn assigned(told: &[chat::Event]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Assigned { id, text } => Some((id.clone(), text.clone())),
            _ => None,
        })
        .collect()
}

/// A call of Claude Code's `Task` tool, with its input.
fn task(id: &str, status: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "Task", "kind": "other", "status": status, "rawInput": input})
}

const BRIEF: &str = "Read src/chat.rs and src/chat_ui.rs.\n\nSay which module owns the rows of a Thread,\nand list the types each one holds.";

#[test]
fn a_task_that_says_its_prompt_tells_the_window_the_whole_prompt_after_the_call() {
    let mut talk = thread();
    talk.update(task("t1", "in_progress", json!({"description": "Map the Thread", "prompt": BRIEF, "subagent_type": "Explore"})));
    let told = talk.heard();
    let began = told.iter().position(|event| matches!(event, chat::Event::ToolBegan { id, .. } if id == "t1")).expect("the call began");
    let words = told.iter().position(|event| matches!(event, chat::Event::Assigned { id, .. } if id == "t1")).expect("and what it was sent to do came");
    assert!(began < words, "the words come after the call that began the child: {told:?}");
    assert_eq!(assigned(&told), [("t1".to_string(), BRIEF.to_string())], "the whole prompt, in the agent's own lines, and not its first line");
}

#[test]
fn the_input_that_comes_a_little_after_the_call_is_told_when_it_comes_and_the_same_words_are_not_told_again() {
    let mut talk = thread();
    talk.update(call("t2", "Task", "other", "pending"));
    assert!(assigned(&talk.heard()).is_empty(), "no input yet, nothing to tell");
    let said = |status: &str| json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": status, "rawInput": {"description": "Check", "prompt": "Do the check."}});
    talk.update(said("in_progress"));
    assert_eq!(assigned(&talk.heard()), [("t2".to_string(), "Do the check.".to_string())]);
    talk.update(said("in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "in_progress"}));
    assert!(assigned(&talk.heard()).is_empty(), "the same words, said again, and an update that says no input, tell nothing");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "in_progress", "rawInput": {"description": "Check", "prompt": "Do the check, twice."}}));
    assert_eq!(assigned(&talk.heard()), [("t2".to_string(), "Do the check, twice.".to_string())], "words that changed are told again");
}

#[test]
fn omps_batch_is_told_task_by_task_and_the_assignment_of_a_single_task_is_its_words() {
    let mut talk = thread();
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "o1", "title": "Task (explore)", "kind": "other", "status": "in_progress",
        "rawInput": {"agent": "explore", "tasks": [
            {"id": "Rows", "description": "Find the rows", "assignment": "Look for the module that builds the rows."},
            {"id": "Cards", "description": "Find the cards", "assignment": "Look for the module that builds the cards."},
        ]},
    }));
    let told = assigned(&talk.heard());
    assert_eq!(told.len(), 1, "one call, one assignment: {told:?}");
    let (_, words) = &told[0];
    assert!(words.contains("**Find the rows**\n\nLook for the module that builds the rows."), "{words}");
    assert!(words.contains("**Find the cards**\n\nLook for the module that builds the cards."), "{words}");
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "o2", "title": "Task (explore)", "kind": "other", "status": "in_progress",
        "rawInput": {"agent": "explore", "assignment": "Count the tests.", "context": "Background."},
    }));
    assert_eq!(assigned(&talk.heard()), [("o2".to_string(), "Count the tests.".to_string())]);
}

#[test]
fn a_call_that_was_sent_no_words_and_a_call_that_starts_no_child_tell_nothing() {
    let mut talk = thread();
    talk.update(task("e1", "in_progress", json!({"description": "Nothing to say", "subagent_type": "Explore"})));
    talk.update(task("e2", "in_progress", json!({"description": "Blanks", "prompt": "  \n\t ", "subagent_type": "Explore"})));
    talk.update(call("r1", "Read a.rs", "read", "pending"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "r1", "status": "completed", "rawInput": {"prompt": "not a child's"}}));
    assert!(assigned(&talk.heard()).is_empty());
}

#[test]
fn a_very_long_brief_is_cut_with_an_ellipsis_so_that_one_call_is_never_a_report_the_wire_drops() {
    let mut talk = thread();
    let long = "word ".repeat(40_000);
    talk.update(task("l1", "in_progress", json!({"description": "Big", "prompt": long, "subagent_type": "Explore"})));
    let told = assigned(&talk.heard());
    assert_eq!(told.len(), 1);
    let (_, words) = &told[0];
    assert!(words.chars().count() <= 8_000, "{} characters", words.chars().count());
    assert!(words.ends_with('\u{2026}'), "a cut brief says that it was cut");
    let json_size = serde_json::to_string(&chat::Event::Assigned { id: "l1".into(), text: words.clone() }).unwrap().len();
    assert!(json_size < crate::osc::REPORT_LIMIT * 3 / 4, "{json_size} bytes of JSON for one event");
}

#[test]
fn a_window_that_comes_late_is_told_what_the_children_were_sent_to_do() {
    let mut talk = thread();
    talk.update(task("t1", "in_progress", json!({"description": "Map the Thread", "prompt": BRIEF, "subagent_type": "Explore"})));
    talk.heard();
    // Another window, or the same one after a hang-up of its connection, asks for all of it again.
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    assert_eq!(assigned(&told), [("t1".to_string(), BRIEF.to_string())], "a pane that is shown again has the card as well: {told:?}");
}
