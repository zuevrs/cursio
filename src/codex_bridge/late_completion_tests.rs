//! The turn that the relay holds for a `turn/steer`, when the app-server says that a turn is completed. A thread's turn can be replaced by another that begins before the completion of the first
//! comes (a person sends again at once, or the app-server tells the end of a turn late): that completion is no news of the turn that runs. The relay put the turn it held into a steer, and a
//! steer that named no turn, or one that ended, is refused by the server for a turn that is not the active one.

use super::*;

/// One line of the server, as the relay reads it. A line that is no answer to a steer gives nothing back.
fn say(active: &Mutex<ActiveTurn>, frame: Value) {
    assert!(note_server_line(active, &frame.to_string()).is_none(), "{frame}");
}

fn began(turn: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "turn/started", "params": {"threadId": "thread-1", "turn": {"id": turn, "status": "inProgress"}}})
}

/// The answer to a `turn/start`, which says the turn it made.
fn answer_with(turn: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": 4, "result": {"turn": {"id": turn, "status": "inProgress"}}})
}

fn completed(turn: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "turn/completed", "params": {"threadId": "thread-1", "turn": {"id": turn, "status": "completed"}}})
}

/// A completion that does not say which turn it is of.
fn completed_without_a_turn() -> Value {
    json!({"jsonrpc": "2.0", "method": "turn/completed", "params": {"threadId": "thread-1"}})
}

/// The `expectedTurnId` that the app-server is given for a steer of a Thread that knows only the number of its prompt (`"3"`), which the relay replaces by the turn it holds.
fn turn_a_steer_names(active: &Mutex<ActiveTurn>) -> Option<String> {
    let line = json!({"jsonrpc": "2.0", "id": 7, "method": "turn/steer", "params": {"expectedTurnId": "3", "input": [{"type": "text", "text": "and one more thing"}]}}).to_string();
    let sent: Value = serde_json::from_str(&note_client_line(active, &line, None)).unwrap();
    sent.pointer("/params/expectedTurnId").and_then(Value::as_str).map(str::to_string)
}

#[test]
fn the_late_completion_of_a_turn_that_was_replaced_leaves_the_turn_that_runs_for_a_steer_to_name() {
    let active = Mutex::new(ActiveTurn::default());
    say(&active, began("turn-a"));
    say(&active, began("turn-b"));
    say(&active, completed("turn-a"));
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("turn-b"), "the steer names the turn that runs, and not the number of the prompt that the server would refuse");
}

#[test]
fn turns_that_the_answers_to_turn_start_name_are_held_and_left_the_same_way() {
    let active = Mutex::new(ActiveTurn::default());
    say(&active, answer_with("turn-a"));
    say(&active, answer_with("turn-b"));
    say(&active, completed("turn-a"));
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("turn-b"));
}

#[test]
fn the_completion_of_a_turn_that_was_never_held_leaves_the_one_that_is() {
    let active = Mutex::new(ActiveTurn::default());
    say(&active, began("turn-b"));
    say(&active, completed("turn-from-another-thread"));
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("turn-b"));
}

#[test]
fn the_completion_of_the_turn_that_is_held_clears_it_and_the_turn_after_it_is_held() {
    let active = Mutex::new(ActiveTurn::default());
    say(&active, began("turn-a"));
    say(&active, completed("turn-a"));
    // Nothing runs: no turn is put into the steer, and what the caller said stays as it was said.
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("3"));
    say(&active, began("turn-b"));
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("turn-b"));
}

#[test]
fn a_completion_that_names_no_turn_clears_the_turn_that_is_held_as_it_did() {
    let active = Mutex::new(ActiveTurn::default());
    say(&active, began("turn-a"));
    say(&active, completed_without_a_turn());
    assert_eq!(turn_a_steer_names(&active).as_deref(), Some("3"));
}
