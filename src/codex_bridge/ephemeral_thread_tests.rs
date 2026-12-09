//! The thread that the adapter makes beside a chat to write its title. The server calls it ephemeral, and one turn begins and ends in it while the chat's own turn goes on. The relay holds
//! the thread and the turn that a `turn/steer` is made for, so it must leave the ephemeral one alone: taken for the chat's, it put its thread and its turn in the place of the chat's, its end
//! cleared the turn, and the steer of the chat was refused ("no active turn to steer") for a thread that has none that runs.

use super::*;

/// The thread and the turn that a steer is made into when its Thread knows only the name it gave the session (`"s1"`) and the number of its prompt (`"3"`).
fn what_a_steer_names(active: &Mutex<ActiveTurn>) -> (Option<String>, Option<String>) {
    let line = json!({"jsonrpc": "2.0", "id": 7, "method": "turn/steer", "params": {"threadId": "s1", "expectedTurnId": "3", "input": [{"type": "text", "text": "and one more thing"}]}}).to_string();
    let sent: Value = serde_json::from_str(&note_client_line(active, &line, None)).unwrap();
    let text = |pointer: &str| sent.pointer(pointer).and_then(Value::as_str).map(str::to_string);
    (text("/params/threadId"), text("/params/expectedTurnId"))
}

fn the_chat(thread: &str, turn: &str) -> (Option<String>, Option<String>) {
    (Some(thread.to_string()), Some(turn.to_string()))
}

/// A line of the server, as the relay reads it. A line that is no answer to a steer gives nothing back.
fn hear(active: &Mutex<ActiveTurn>, frame: Value) {
    assert!(note_server_line(active, &frame.to_string()).is_none(), "{frame}");
}

/// A line of the adapter, as the relay reads it on its way to the server.
fn ask(active: &Mutex<ActiveTurn>, frame: Value) {
    note_client_line(active, &frame.to_string(), None);
}

fn thread_started(thread: &str, ephemeral: bool) -> Value {
    json!({"method": "thread/started", "params": {"thread": {"id": thread, "ephemeral": ephemeral}}})
}

/// The answer to a `thread/start`.
fn thread_answer(request: u64, thread: &str, ephemeral: bool) -> Value {
    json!({"id": request, "result": {"thread": {"id": thread, "ephemeral": ephemeral}}})
}

fn turn_started(thread: &str, turn: &str) -> Value {
    json!({"method": "turn/started", "params": {"threadId": thread, "turn": {"id": turn, "status": "inProgress"}}})
}

fn turn_completed(thread: &str, turn: &str) -> Value {
    json!({"method": "turn/completed", "params": {"threadId": thread, "turn": {"id": turn, "status": "completed"}}})
}

/// The answer to a `turn/start`, which names the turn that it made and no thread.
fn turn_answer(request: u64, turn: &str) -> Value {
    json!({"id": request, "result": {"turn": {"id": turn, "status": "inProgress"}}})
}

fn turn_request(request: u64, thread: &str) -> Value {
    json!({"id": request, "method": "turn/start", "params": {"threadId": thread, "input": [{"type": "text", "text": "hello"}]}})
}

/// The chat is at work: its thread is `t-1` and its turn is `turn-a`.
fn the_chat_at_work() -> Mutex<ActiveTurn> {
    let active = Mutex::new(ActiveTurn::default());
    hear(&active, thread_started("t-1", false));
    ask(&active, turn_request(2, "t-1"));
    hear(&active, turn_started("t-1", "turn-a"));
    hear(&active, turn_answer(2, "turn-a"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "the chat as it was before the title");
    active
}

#[test]
fn a_thread_that_the_answer_and_the_notice_call_ephemeral_is_left_alone_from_its_start_to_its_end() {
    let active = the_chat_at_work();
    hear(&active, thread_answer(3, "e-1", true));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "its answer to thread/start");
    hear(&active, thread_started("e-1", true));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "its notice");
    ask(&active, turn_request(4, "e-1"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "the turn that is asked of it");
    hear(&active, turn_started("e-1", "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "its turn begins");
    hear(&active, turn_answer(4, "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "the answer that names its turn");
    hear(&active, turn_completed("e-1", "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "its turn ends");
}

#[test]
fn a_thread_that_only_the_notice_calls_ephemeral_is_left_alone_too() {
    let active = the_chat_at_work();
    hear(&active, thread_started("e-1", true));
    ask(&active, turn_request(4, "e-1"));
    hear(&active, turn_started("e-1", "turn-title"));
    hear(&active, turn_answer(4, "turn-title"));
    hear(&active, turn_completed("e-1", "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"));
}

#[test]
fn a_thread_that_only_the_answer_calls_ephemeral_is_left_alone_too() {
    let active = the_chat_at_work();
    hear(&active, thread_answer(3, "e-1", true));
    ask(&active, turn_request(4, "e-1"));
    hear(&active, turn_started("e-1", "turn-title"));
    hear(&active, turn_answer(4, "turn-title"));
    hear(&active, turn_completed("e-1", "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"));
}

#[test]
fn the_end_of_the_chats_own_turn_still_clears_it_after_a_title_came_and_went() {
    let active = the_chat_at_work();
    hear(&active, thread_started("e-1", true));
    hear(&active, turn_started("e-1", "turn-title"));
    hear(&active, turn_completed("e-1", "turn-title"));
    hear(&active, turn_completed("t-1", "turn-a"));
    // Nothing runs: no turn is put into the steer, and the thread is still the chat's.
    assert_eq!(what_a_steer_names(&active), (Some("t-1".to_string()), Some("3".to_string())));
    hear(&active, turn_started("t-1", "turn-b"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-b"));
}

#[test]
fn a_thread_that_is_not_called_ephemeral_is_followed_as_it_was() {
    let active = Mutex::new(ActiveTurn::default());
    hear(&active, thread_started("t-1", false));
    hear(&active, turn_started("t-1", "turn-a"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"));
    // One that does not say, as a server from before the word did not.
    hear(&active, json!({"method": "thread/started", "params": {"thread": {"id": "t-2"}}}));
    hear(&active, turn_started("t-2", "turn-c"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-2", "turn-c"));
    // And the answer to a `thread/resume`, which says the thread it joined.
    hear(&active, thread_answer(5, "t-3", false));
    assert_eq!(what_a_steer_names(&active), the_chat("t-3", "turn-c"));
}

#[test]
fn the_answer_to_a_turn_start_of_an_ephemeral_thread_is_known_once_and_by_its_number() {
    let active = the_chat_at_work();
    hear(&active, thread_started("e-1", true));
    ask(&active, turn_request(4, "e-1"));
    hear(&active, turn_answer(4, "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"), "the title's turn is not the one that runs");
    // The number was used: an answer of the same number that comes later is no answer of the title's.
    hear(&active, turn_answer(4, "turn-b"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-b"));
    // A `turn/start` of the chat that is asked after the title's turn was asked is held as it was, whichever answer comes first.
    ask(&active, turn_request(6, "e-1"));
    ask(&active, turn_request(7, "t-1"));
    hear(&active, turn_answer(7, "turn-c"));
    hear(&active, turn_answer(6, "turn-title-2"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-c"));
}

#[test]
fn an_ephemeral_thread_that_is_refused_a_turn_leaves_nothing_waiting_for_the_answer() {
    let active = the_chat_at_work();
    hear(&active, thread_started("e-1", true));
    ask(&active, turn_request(4, "e-1"));
    hear(&active, json!({"id": 4, "error": {"code": -32600, "message": "no"}}));
    // Its number is free again: an answer that is given it later is the chat's.
    hear(&active, turn_answer(4, "turn-b"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-b"));
}

#[test]
fn the_relay_keeps_in_mind_only_the_newest_ephemeral_threads() {
    let active = the_chat_at_work();
    for n in 0..MOST_REMEMBERED + 10 {
        hear(&active, thread_started(&format!("e-{n}"), true));
    }
    assert_eq!(active.lock().unwrap().ephemeral.len(), MOST_REMEMBERED);
    // The newest is still left alone.
    let newest = format!("e-{}", MOST_REMEMBERED + 9);
    hear(&active, turn_started(&newest, "turn-title"));
    assert_eq!(what_a_steer_names(&active), the_chat("t-1", "turn-a"));
}
