//! What pi's own screen draws of a command that the person ran on it (`!line`, and `!!line` that pi keeps from the model): a session that is loaded again has it as the row of a command, with what it
//! printed and how it ended, in its place among the words around it. The shape of the message is the one that pi's pages give (`bashExecution`: the line, the output, the code, `cancelled`,
//! `excludeFromContext`).

use super::stand_in::*;
use super::*;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

/// The message that pi keeps of a command that was run on its screen.
fn ran(line: &str, output: &str, code: Option<i64>, cancelled: bool, hidden: bool) -> Value {
    let mut message = json!({
        "role": "bashExecution", "command": line, "output": output, "cancelled": cancelled, "truncated": false, "excludeFromContext": hidden, "timestamp": 1_733_234_401_000_u64,
    });
    if let Some(code) = code {
        message["exitCode"] = json!(code);
    }
    message
}

/// What a load of a session that holds `history` tells.
fn loaded(history: Vec<Value>) -> Vec<Value> {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = history;
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    updates(&wire.kept)
}

/// The rows' updates among the updates that were told.
fn rows_in(updates: &[Value]) -> Vec<Value> {
    updates.iter().filter(|update| matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update"))).cloned().collect()
}

#[test]
fn a_command_that_the_person_ran_on_pis_screen_is_the_row_of_a_command_in_its_place() {
    let told = loaded(vec![
        json!({"role": "user", "content": "hello"}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "Hi."}]}),
        ran("ls", "a.txt\nb.txt\n", Some(0), false, false),
        json!({"role": "user", "content": "thanks"}),
    ]);
    let order: Vec<&str> = told.iter().map(|update| update["sessionUpdate"].as_str().unwrap_or("?")).collect();
    assert_eq!(order[..5], ["user_message_chunk", "agent_message_chunk", "tool_call", "tool_call_update", "user_message_chunk"], "{told:?}");
    let rows = rows_in(&told);
    let (call, end) = (&rows[0], &rows[1]);
    assert_eq!((call["title"].as_str(), call["kind"].as_str(), call["rawInput"]["command"].as_str()), (Some("bash"), Some("execute"), Some("ls")), "{call}");
    assert_eq!((end["status"].as_str(), end["toolCallId"] == call["toolCallId"]), (Some("completed"), true), "{end}");
    let printed = end["content"].to_string();
    assert!(printed.contains("a.txt") && printed.contains("b.txt"), "what it printed is what the row shows: {printed}");
}

#[test]
fn one_that_ended_with_a_code_or_was_cancelled_has_failed_and_a_hidden_one_has_its_row_too() {
    let told = loaded(vec![
        ran("make", "boom\n", Some(2), false, false),
        ran("sleep 60", "", None, true, false),
        ran("true", "", Some(0), false, true),
    ]);
    let rows = rows_in(&told);
    assert_eq!(rows.len(), 6, "a call and its end for each of the three: {rows:?}");
    assert_eq!((rows[1]["status"].as_str(), rows[1]["rawOutput"]["exitCode"].as_i64()), (Some("failed"), Some(2)), "{}", rows[1]);
    assert!(rows[1]["content"].to_string().contains("boom"), "{}", rows[1]);
    assert_eq!(rows[3]["status"], "failed", "a command that was cancelled did not go well: {}", rows[3]);
    assert_eq!(rows[5]["status"], "completed", "{}", rows[5]);
    assert!(rows[5].get("content").is_none(), "a command that printed nothing has no words to show: {}", rows[5]);
}

#[test]
fn a_message_of_that_kind_that_names_no_line_has_no_row() {
    let told = loaded(vec![
        json!({"role": "bashExecution", "output": "x", "exitCode": 0}),
        json!({"role": "bashExecution", "command": "   ", "output": "x", "exitCode": 0}),
    ]);
    assert!(rows_in(&told).is_empty(), "{told:?}");
}
