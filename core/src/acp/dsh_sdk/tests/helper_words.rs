//! One helper read in full (`Helpers::read_child`): what a helper's own session says and does (the words of its steps, its thoughts, each call it makes and what the call came to) is told as updates of THAT
//! session, which is how the engine puts a helper's words and calls into the helper's card. Nothing else that its session logs is the Thread's: its title, its task list, its mode, the end of its turn and
//! the rest of what the server writes for every session of the runtime stay out, and a session that is no known helper's has nothing read at all.

use super::*;

/// A Thread at work on a prompt (id 3) with one helper, `child-1`, that was named `scout`.
fn with_a_helper() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c1", "name": "subagent", "arguments": {"name": "scout", "task": "look at the loaders"}})));
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    rig.forget();
    (rig, session)
}

/// What the engine was told as updates, each with the session it is for.
fn told(rig: &Rig) -> Vec<(String, Value)> {
    rig.notices_of("session/update").into_iter().map(|params| (params["sessionId"].as_str().unwrap_or_default().to_string(), params["update"].clone())).collect()
}

/// The kinds of the updates that are for `session`, in order.
fn kinds_for(rig: &Rig, session: &str) -> Vec<String> {
    told(rig).into_iter().filter(|(who, _)| who == session).map(|(_, update)| update["sessionUpdate"].as_str().unwrap_or_default().to_string()).collect()
}

fn child_calls(rig: &mut Rig, call: &str, name: &str, arguments: Value) {
    rig.server_says(&event("child-1", "tool/call", json!({"callId": call, "name": name, "arguments": arguments})));
}

fn child_result(rig: &mut Rig, call: &str, words: &str, failed: bool) {
    rig.server_says(&event("child-1", "tool/result", json!({"message": {"toolCallId": call, "isError": failed, "content": [{"type": "text", "text": words}]}})));
}

#[test]
fn the_words_the_thoughts_and_the_calls_of_a_helper_are_told_as_updates_of_its_own_session() {
    let (mut rig, session) = with_a_helper();
    rig.server_says(&event("child-1", "assistant/message", json!({"message": {"id": "a1", "role": "assistant", "content": [{"type": "reasoning", "text": "the loaders first"}, {"type": "text", "text": "I will read the loaders."}]}})));
    child_calls(&mut rig, "cc1", "read", json!({"path": "/work/project/src/load.rs"}));
    child_result(&mut rig, "cc1", "fn load() {}", false);
    rig.server_says(&assistant_says("child-1", "a2", "There is one loader."));

    assert_eq!(kinds_for(&rig, "child-1"), ["agent_thought_chunk", "agent_message_chunk", "tool_call", "tool_call_update", "agent_message_chunk"], "{:?}", told(&rig));
    assert!(kinds_for(&rig, &session).is_empty(), "none of it is told as the Thread's own: {:?}", told(&rig));
    let updates: Vec<Value> = told(&rig).into_iter().map(|(_, update)| update).collect();
    assert_eq!(updates[0]["content"]["text"], json!("the loaders first"));
    assert_eq!(updates[1]["content"]["text"], json!("I will read the loaders."));
    assert_eq!(updates[1]["messageId"], json!("a1"), "the message keeps its id, so that two messages are two blocks");
    assert_eq!(updates[2]["toolCallId"], json!("cc1"));
    assert_eq!(updates[2]["kind"], json!("read"));
    assert_eq!(updates[3]["toolCallId"], json!("cc1"));
    assert_eq!(updates[3]["status"], json!("completed"));
    assert_eq!(updates[4]["content"]["text"], json!("There is one loader."));
}

#[test]
fn a_call_of_a_helper_that_failed_says_so_and_a_result_with_no_call_makes_its_row_first() {
    let (mut rig, _) = with_a_helper();
    child_calls(&mut rig, "cc1", "bash", json!({"command": "cargo test"}));
    child_result(&mut rig, "cc1", "error: could not compile", true);
    // The server was begun again over a session that was at work: a result comes for a call that was never told.
    child_result(&mut rig, "cc9", "late", false);
    let updates: Vec<Value> = told(&rig).into_iter().map(|(_, update)| update).collect();
    assert_eq!(updates[1]["status"], json!("failed"), "{updates:?}");
    assert_eq!(updates[2]["sessionUpdate"], json!("tool_call"), "the row that the result ends is made first: {updates:?}");
    assert_eq!(updates[2]["toolCallId"], json!("cc9"));
    assert_eq!(updates[3]["status"], json!("completed"));
}

#[test]
fn a_call_is_told_once_and_a_call_of_the_thread_with_the_same_id_is_a_call_of_the_thread() {
    let (mut rig, session) = with_a_helper();
    child_calls(&mut rig, "same", "read", json!({"path": "/work/project/a.rs"}));
    child_calls(&mut rig, "same", "read", json!({"path": "/work/project/a.rs"}));
    assert_eq!(kinds_for(&rig, "child-1"), ["tool_call"], "a call that the log says twice is one row");
    // Each helper reads its own events: an id that the Thread has used is not taken for the helper's, and the other way round.
    rig.server_says(&event(&session, "tool/call", json!({"callId": "same", "name": "bash", "arguments": {"command": "ls"}})));
    assert_eq!(kinds_for(&rig, &session), ["tool_call"], "the Thread's own call is told, whatever the helper did: {:?}", told(&rig));
}

#[test]
fn nothing_else_that_the_session_of_a_helper_logs_is_the_threads() {
    let (mut rig, session) = with_a_helper();
    let others: [(&str, Value); 14] = [
        ("session/title", json!({"title": "the helper's own title"})),
        ("todo/write", json!({"todos": [{"content": "its own task", "status": "pending"}]})),
        ("plan/mode", json!({"mode": "plan"})),
        ("permission/preset", json!({"preset": "yolo"})),
        ("goal/change", json!({"goal": "its own goal", "status": "active"})),
        ("compaction/start", json!({})),
        ("compaction/summary", json!({"summary": "what it kept"})),
        ("compaction/end", json!({})),
        ("llm/retry", json!({"attempt": 2, "error": {"message": "overloaded"}})),
        ("request/context", json!({"contextWindow": 1000})),
        ("command/done", json!({"name": "compact"})),
        ("job/registered", json!({"jobId": "j1"})),
        ("job/settled", json!({"jobId": "j1"})),
        ("turn/end", json!({"reason": {"kind": "completed"}})),
    ];
    for (kind, data) in others {
        rig.server_says(&event("child-1", kind, data));
    }
    // A step of the helper's that the model's usage is told with: the words are the helper's, and the use of its context is not the Thread's.
    rig.server_says(&event("child-1", "assistant/message", json!({"message": {"id": "a1", "content": [{"type": "text", "text": "done"}]}, "usage": {"totalTokens": 900}})));
    assert!(told(&rig).iter().all(|(who, update)| who == "child-1" && update["sessionUpdate"] == json!("agent_message_chunk")), "only the helper's words are told, and for its session: {:?}", told(&rig));
    assert_eq!(told(&rig).len(), 1, "{:?}", told(&rig));
    assert!(kinds_for(&rig, &session).is_empty(), "{:?}", told(&rig));
    // Its end of turn is not the Thread's: the prompt still waits, and a person's message that entered ITS step moves no prompt of the Thread's.
    rig.server_says(&user_message("child-1", "u9", "what it was asked"));
    assert!(rig.bridge.prompts.front().is_some_and(|prompt| prompt.engine_id == json!(3) && !prompt.read), "the Thread's turn is its own: {:?}", rig.bridge.prompts.len());
    assert!(rig.responses().is_empty(), "no answer was given to the Thread's prompt for a helper's turn: {:?}", rig.responses());
    // The window of the Thread's own context is the Thread's: a helper that said a window of 1000 gave the Thread none.
    assert_eq!(rig.bridge.tracker.window, None);
}

#[test]
fn a_session_that_is_no_known_helpers_has_nothing_read() {
    let (mut rig, session) = with_a_helper();
    rig.server_says(&assistant_says("stranger", "a1", "words of nobody's"));
    rig.server_says(&event("stranger", "tool/call", json!({"callId": "x1", "name": "bash", "arguments": {"command": "ls"}})));
    rig.server_says(&event("stranger", "tool/result", json!({"message": {"toolCallId": "x1", "content": "out"}})));
    assert!(rig.told.is_empty(), "{:?}", told(&rig));
    // A helper that the Thread was never told of (its beginning was not seen) is no helper's either: the events of its session wait for nothing.
    rig.server_says(&assistant_says("child-2", "a1", "a helper that never began"));
    assert!(rig.told.is_empty(), "{:?}", told(&rig));
    // Once it is told of, what it says from then on is read.
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-2"})));
    rig.forget();
    rig.server_says(&assistant_says("child-2", "a2", "now it began"));
    assert_eq!(kinds_for(&rig, "child-2"), ["agent_message_chunk"]);
}

#[test]
fn a_helper_that_ended_is_read_to_the_end_of_its_log() {
    // The last of what a helper says may come after the notice of its end; it is the helper's, and it is told as the helper's.
    let (mut rig, session) = with_a_helper();
    rig.server_says(&server_notice("subagent.finished", json!({"parentSessionId": session, "childSessionId": "child-1", "status": "ok", "stopReason": "end_turn"})));
    rig.forget();
    rig.server_says(&assistant_says("child-1", "a9", "my last words"));
    assert_eq!(kinds_for(&rig, "child-1"), ["agent_message_chunk"], "{:?}", told(&rig));
}

#[test]
fn what_is_read_of_one_helper_has_a_bound() {
    let (mut rig, session) = with_a_helper();
    let bound = super::super::helpers::MOST_READ;
    let mut counted = 0;
    for at in 0..(bound + 500) {
        rig.server_says(&assistant_says("child-1", &format!("a{at}"), "words"));
        counted += kinds_for(&rig, "child-1").len();
        rig.forget();
    }
    assert_eq!(counted, bound, "a helper that never stops gives up what is past the bound");
    // Another helper has a bound of its own: the first one did not use it up.
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-2"})));
    rig.forget();
    rig.server_says(&assistant_says("child-2", "b1", "its own words"));
    assert_eq!(kinds_for(&rig, "child-2"), ["agent_message_chunk"]);
}
