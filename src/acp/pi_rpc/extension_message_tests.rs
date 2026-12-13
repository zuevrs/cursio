//! What pi's own screen draws of a message that an extension shows (`role` `custom`, `display` true): the Thread has it as a row that the extension names, in a turn that is open and in
//! a session that is loaded again, and has nothing of a message that pi keeps for the model alone.

use super::stand_in::*;
use super::*;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

/// The message of an extension, as pi keeps it and says it.
fn message(kind: &str, content: Value, display: bool) -> Value {
    json!({"role": "custom", "customType": kind, "content": content, "display": display, "timestamp": 1_733_234_401_000_u64})
}

/// What pi writes when a message has been made.
fn made(message: &Value) -> Value {
    json!({"type": "message_end", "message": message})
}

/// The rows' updates among the updates that were told.
fn rows_in(updates: &[Value]) -> Vec<Value> {
    updates.iter().filter(|update| matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update"))).cloned().collect()
}

/// A prompt that an extension's command handles and that pi answers after the command has shown what it shows, as pi does it: `told` holds what the Thread was told of the turn.
fn a_command_that_shows(shown: &[Value]) -> (Wire, Vec<Value>) {
    let mut wire = Wire::open();
    wire.pi.ignores.insert("prompt".to_string());
    wire.prompts(3, "/stats");
    for record in shown {
        wire.pi_says(record.clone());
    }
    wire.pi.ignores.clear();
    wire.pi.disposition = Some("handled");
    wire.answer_late("prompt");
    let told = wire.updates();
    (wire, told)
}

#[test]
fn a_message_that_an_extension_shows_in_a_turn_is_a_row_that_the_extension_names() {
    let shown = message("stats", json!("Sessions: 3\nCost: $1.20"), true);
    let kept = message("context", json!("only for the model"), false);
    let (wire, told) = a_command_that_shows(&[made(&shown), made(&kept)]);
    assert!(wire.answer(3).is_some_and(|answer| answer.is_ok()), "the turn is answered: {:?}", wire.kept);
    let rows = rows_in(&told);
    assert_eq!(rows.len(), 2, "the call and its end, and none for what pi does not show: {rows:?}");
    let (call, end) = (&rows[0], &rows[1]);
    assert_eq!((call["title"].as_str(), call["kind"].as_str(), call["toolCallId"] == end["toolCallId"]), (Some("stats"), Some("other"), true), "{call}");
    assert_eq!(end["status"], "completed");
    assert!(end["content"].to_string().contains("Sessions: 3") && end["content"].to_string().contains("Cost: $1.20"), "its words are what the row printed: {end}");
    // Nothing of it is told as the model's words: no paragraph is added to the answer.
    assert!(told.iter().all(|update| update["sessionUpdate"] != "agent_message_chunk"), "{told:?}");
}

#[test]
fn a_message_of_blocks_keeps_its_words_and_its_picture_and_one_with_nothing_to_show_has_no_row() {
    let blocks = json!([{"type": "text", "text": "Chart of the week"}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}]);
    let (_, told) = a_command_that_shows(&[made(&message("chart", blocks, true)), made(&message("quiet", json!("   "), true)), made(&message("empty", json!([]), true))]);
    let rows = rows_in(&told);
    assert_eq!(rows.len(), 2, "a message with only blank words and one with no blocks have no row: {rows:?}");
    let shown = rows[1]["content"].to_string();
    assert!(shown.contains("Chart of the week") && shown.contains("image/png"), "{shown}");
}

#[test]
fn a_message_that_comes_when_no_prompt_is_open_is_not_told() {
    let (mut wire, _) = a_command_that_shows(&[]);
    assert!(wire.bridge.turn.is_none());
    wire.pi_says(made(&message("stats", json!("late"), true)));
    assert!(rows_in(&wire.updates()).is_empty(), "a Thread that has nothing at work has no turn for it to be in");
}

#[test]
fn a_session_that_is_loaded_again_has_the_row_that_the_turn_had_and_in_its_place() {
    let shown = message("stats", json!("Sessions: 3\nCost: $1.20"), true);
    let (_, told) = a_command_that_shows(&[made(&shown)]);
    let live = rows_in(&told);
    assert_eq!(live.len(), 2, "{live:?}");

    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "user", "content": "hello"}),
        json!({"role": "assistant", "content": [{"type": "text", "text": "Hi."}]}),
        shown.clone(),
        message("context", json!("only for the model"), false),
        json!({"role": "user", "content": "thanks"}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let loaded = updates(&wire.kept);
    let order: Vec<&str> = loaded.iter().map(|update| update["sessionUpdate"].as_str().unwrap_or("?")).collect();
    assert_eq!(order[..5], ["user_message_chunk", "agent_message_chunk", "tool_call", "tool_call_update", "user_message_chunk"], "what was shown stands between the words around it: {loaded:?}");
    assert_eq!(rows_in(&loaded), live, "the same row, with the same id, as the turn that showed it");
}
