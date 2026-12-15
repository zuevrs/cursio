//! A tool that an extension of pi asks leave for: its row is not begun while the question is open, and is at work once the question is answered.

use super::stand_in::*;
use super::*;

/// A run at work, as the records of a run come.
fn at_work() -> Wire {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire
}

/// The question of an extension that asks the person to choose or to confirm.
fn asks(id: &str, method: &str) -> Value {
    json!({"type": "extension_ui_request", "id": id, "method": method, "title": "Run it?", "message": "rm -rf build", "options": ["Allow", "Deny"]})
}

/// The id that the bridge gave the question it put to the engine (the `nth` of them).
fn question_id(said: &[Message], nth: usize) -> Value {
    said.iter()
        .filter_map(|message| match message {
            Message::Request { id, method, .. } if method == "elicitation/create" => Some(id.clone()),
            _ => None,
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("question {nth} was put to the engine: {said:?}"))
}

/// The answer of the person that picks `value`.
fn accepted(id: &Value, value: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": {"action": "accept", "content": {"value": value}}}).to_string()
}

/// What the call `id` was told to be, in the order it was told: the status of each update of it that says one.
fn statuses(updates: &[Value], id: &str) -> Vec<String> {
    updates.iter().filter(|update| update["toolCallId"] == id).filter_map(|update| update["status"].as_str().map(str::to_string)).collect()
}

/// The print of a command that is at work.
fn prints(id: &str, text: &str) -> Value {
    json!({"type": "tool_execution_update", "toolCallId": id, "toolName": "bash", "partialResult": {"content": [{"type": "text", "text": text}]}})
}

#[test]
fn a_tool_that_waits_for_leave_is_not_begun_until_the_question_is_answered() {
    for (method, answer) in [("select", json!("Allow")), ("confirm", json!(true))] {
        let mut wire = at_work();
        wire.pi_says(tool_start("t1", "bash", json!({"command": "rm -rf build"})));
        wire.pi_says(asks("u1", method));
        let said = wire.take();
        let id = question_id(&said, 0);
        wire.engine_line(&accepted(&id, answer));
        wire.pi_says(prints("t1", "removed"));
        wire.pi_says(tool_end("t1", "bash", "removed", false));
        let mut told = updates(&said);
        told.extend(wire.updates());
        assert_eq!(statuses(&told, "t1"), ["in_progress", "pending", "in_progress", "in_progress", "completed"], "{method}");
        // The row is told as not begun before the question is shown, so that the question never stands over a row that says it is at work.
        let order: Vec<&str> = said.iter().map(|message| if matches!(message, Message::Request { .. }) { "question" } else { "update" }).collect();
        assert_eq!(order, ["update", "update", "question"], "{method}");
    }
}

#[test]
fn a_question_that_asks_no_leave_or_a_tool_that_has_spoken_holds_nothing() {
    // A text that is asked for is no leave.
    for method in ["input", "editor"] {
        let mut wire = at_work();
        wire.pi_says(tool_start("t1", "bash", json!({"command": "ls"})));
        wire.pi_says(asks("u1", method));
        assert_eq!(statuses(&wire.updates(), "t1"), ["in_progress"], "{method}");
    }
    // A tool that printed has run, and one that ended is over, whatever is asked after.
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", "bash", json!({"command": "make"})));
    wire.pi_says(prints("t1", "cc a.c"));
    wire.pi_says(tool_start("t2", "bash", json!({"command": "true"})));
    wire.pi_says(tool_end("t2", "bash", "", false));
    wire.pi_says(asks("u1", "select"));
    let told = wire.updates();
    assert_eq!(statuses(&told, "t1"), ["in_progress", "in_progress"]);
    assert_eq!(statuses(&told, "t2"), ["in_progress", "completed"]);
    // And the answer that comes later tells nothing of them.
    let id = question_id(&wire.kept, 0);
    wire.engine_line(&accepted(&id, json!("Allow")));
    assert!(updates(&wire.take()).is_empty());
}

#[test]
fn a_call_begun_under_an_open_question_is_born_not_begun_and_all_that_wait_go_to_work_with_the_last_answer() {
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", "bash", json!({"command": "one"})));
    wire.pi_says(asks("u1", "select"));
    wire.pi_says(tool_start("t2", "bash", json!({"command": "two"})));
    wire.pi_says(asks("u2", "confirm"));
    let said = wire.take();
    let (first, second) = (question_id(&said, 0), question_id(&said, 1));
    let mut told = updates(&said);
    // The first answer leaves a question open: nobody is at work yet.
    wire.engine_line(&accepted(&first, json!("Allow")));
    assert!(updates(&wire.take()).is_empty());
    // A person who closes the second question without choosing lets them go on as well: pi is told that it was given up, and says what became of the calls.
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": second, "result": {"action": "decline"}}).to_string());
    told.extend(wire.updates());
    assert_eq!(statuses(&told, "t1"), ["in_progress", "pending", "in_progress"]);
    assert_eq!(statuses(&told, "t2"), ["pending", "in_progress"]);
    assert_eq!(wire.commands_of("extension_ui_response").len(), 2);
}

#[test]
fn what_waited_for_a_question_that_the_run_took_back_is_not_told_again_in_the_next_run() {
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", "bash", json!({"command": "rm -rf build"})));
    wire.pi_says(asks("u1", "select"));
    wire.pi_says(agent_end("stop", None));
    wire.pi_says(agent_settled());
    wire.take();
    // The question was taken back with the run. What comes in the next run is its own.
    wire.prompts(4, "again");
    wire.pi_says(agent_start());
    wire.pi_says(tool_start("t9", "bash", json!({"command": "ls"})));
    wire.pi_says(tool_end("t9", "bash", "", false));
    assert_eq!(statuses(&wire.updates(), "t9"), ["in_progress", "completed"]);
}
