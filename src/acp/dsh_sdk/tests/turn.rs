//! The six things that a Thread needs of a turn, told as the engine reads them: the words of the model, its thoughts, a call with its result and its kind, the plan of its own tasks, the use of the context
//! and what it cost, and the end of the turn with its reason. Then what a compaction and a retry say, and how the end of a turn is told where the stream says none.

use super::*;

/// A rig with a turn that runs: the prompt of id 3 was sent.
fn running() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "do it"));
    rig.forget();
    (rig, session)
}

#[test]
fn the_words_of_the_model_come_whole_with_the_id_of_the_message_and_its_thoughts_as_thoughts() {
    let (mut rig, session) = running();
    let message = json!({"message": {"id": "a9", "role": "assistant", "content": [{"type": "reasoning", "text": "I should look first"}, {"type": "text", "text": "Looking now"}]}});
    rig.server_says(&event(&session, "assistant/message", message));
    let thoughts = rig.updates_of("agent_thought_chunk");
    assert_eq!(thoughts.len(), 1);
    assert_eq!(thoughts[0]["content"]["text"], json!("I should look first"));
    let words = rig.updates_of("agent_message_chunk");
    assert_eq!(words.len(), 1);
    assert_eq!((words[0]["content"]["text"].as_str(), words[0]["messageId"].as_str()), (Some("Looking now"), Some("a9")));
}

#[test]
fn a_call_has_a_row_with_its_kind_and_arguments_and_its_result_ends_it() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c1", "name": "read", "arguments": {"path": "/work/project/src/lib.rs"}})));
    let rows = rig.updates_of("tool_call");
    assert_eq!(rows.len(), 1, "{:?}", rig.updates());
    assert_eq!((rows[0]["toolCallId"].as_str(), rows[0]["kind"].as_str(), rows[0]["status"].as_str()), (Some("c1"), Some("read"), Some("in_progress")));
    assert_eq!(rows[0]["rawInput"]["path"], json!("/work/project/src/lib.rs"));
    assert!(rows[0]["title"].as_str().is_some_and(|title| !title.is_empty()), "a row says what it was asked to do");
    rig.server_says(&event(&session, "tool/result", json!({"message": {"toolCallId": "c1", "content": [{"type": "text", "text": "fn main() {}"}], "isError": false}})));
    let ended = rig.updates_of("tool_call_update");
    assert_eq!(ended.len(), 1);
    assert_eq!((ended[0]["toolCallId"].as_str(), ended[0]["status"].as_str()), (Some("c1"), Some("completed")));
    assert_eq!(ended[0]["content"][0]["content"]["text"], json!("fn main() {}"));
}

#[test]
fn what_kind_of_work_a_call_is_comes_from_the_name_the_model_gave_it() {
    let kinds = [
        ("read", "read"),
        ("write", "edit"),
        ("edit", "edit"),
        ("apply_patch", "edit"),
        ("grep", "search"),
        ("glob", "search"),
        ("bash", "execute"),
        ("web_fetch", "fetch"),
        ("todo_write", "think"),
        ("subagent", "other"),
        ("something_new", "other"),
    ];
    for (name, kind) in kinds {
        assert_eq!(events::kind_of(name), kind, "{name}");
    }
    assert_eq!(events::kind_of("web_search"), crate::activity::WEB_SEARCH);
}

#[test]
fn a_failed_call_is_told_by_its_reason_and_not_by_the_words_the_model_was_given() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c2", "name": "bash", "arguments": "{\"command\":\"false\"}"})));
    assert_eq!(rig.updates_of("tool_call")[0]["rawInput"]["command"], json!("false"), "arguments that come as a string of JSON are read");
    let data = json!({"message": {"toolCallId": "c2", "content": "retry with another command", "isError": true}, "error": {"reason": "the command exited with 1"}});
    rig.server_says(&event(&session, "tool/result", data));
    let ended = rig.updates_of("tool_call_update");
    assert_eq!(ended[0]["status"], json!("failed"));
    assert_eq!(ended[0]["content"][0]["content"]["text"], json!("the command exited with 1"));
}

#[test]
fn a_result_for_a_call_that_was_never_told_makes_its_row_first_and_a_call_told_twice_is_one_row() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/result", json!({"message": {"toolCallId": "old", "content": "done", "isError": false}})));
    assert_eq!(rig.updates_of("tool_call").len(), 1, "the row that the result is the end of");
    assert_eq!(rig.updates_of("tool_call_update").len(), 1);
    let call = event(&session, "tool/call", json!({"callId": "c5", "name": "grep", "arguments": {"pattern": "x"}}));
    rig.server_says(&call);
    rig.server_says(&call);
    assert_eq!(rig.updates_of("tool_call").len(), 2, "the second `tool/call` of the same id adds none");
}

#[test]
fn the_tasks_the_model_wrote_for_itself_are_the_plan_and_a_cleared_list_is_an_empty_plan() {
    let (mut rig, session) = running();
    let todos = json!({"todos": [{"content": "read the code", "status": "completed"}, {"content": "write the fix", "status": "in_progress"}, {"content": "  ", "status": "pending"}, {"content": "run the tests"}]});
    rig.server_says(&event(&session, "todo/write", todos));
    let plan = rig.updates_of("plan");
    assert_eq!(plan.len(), 1);
    let entries: Vec<(&str, &str)> = plan[0]["entries"].as_array().unwrap().iter().map(|entry| (entry["content"].as_str().unwrap(), entry["status"].as_str().unwrap())).collect();
    assert_eq!(entries, [("read the code", "completed"), ("write the fix", "in_progress"), ("run the tests", "pending")], "an empty line is no task and a task with no status has not begun");
    rig.server_says(&event(&session, "todo/write", json!({"todos": []})));
    assert_eq!(rig.updates_of("plan").last().unwrap()["entries"], json!([]));
}

#[test]
fn the_use_of_the_context_is_told_once_the_size_of_the_window_is_known_and_says_no_cost() {
    let (mut rig, session) = running();
    let step = json!({"message": {"id": "a1", "content": "one"}, "usage": {"inputTokens": 1000, "outputTokens": 50}});
    rig.server_says(&event(&session, "assistant/message", step));
    assert!(rig.updates_of("usage_update").is_empty(), "the size of the window is not known yet: no use is told out of nothing");
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    let first = rig.updates_of("usage_update");
    assert_eq!(first.len(), 1, "the window that came after is what completes the last use");
    assert_eq!((first[0]["used"].as_u64(), first[0]["size"].as_u64()), (Some(1050), Some(128000)));
    assert!(first[0].get("cost").is_none(), "the wire says no cost, and none is made up: {}", first[0]);
    rig.server_says(&event(&session, "assistant/message", json!({"message": {"id": "a2", "content": "two"}, "usage": {"totalTokens": 2000}})));
    let second = rig.updates_of("usage_update");
    assert_eq!(second.last().unwrap()["used"], json!(2000), "a total that the adapter gives is the use");
    rig.server_says(&event(&session, "request/context", json!({"contextWindow": 128000})));
    assert_eq!(rig.updates_of("usage_update").len(), second.len(), "a window that did not change says nothing");
}

#[test]
fn the_end_of_a_turn_has_the_reason_the_server_gave_for_it() {
    let table: [(Value, Result<&str, &str>); 9] = [
        (json!({"kind": "completed"}), Ok("end_turn")),
        (json!({"kind": "forked"}), Ok("end_turn")),
        (json!({"kind": "aborted"}), Ok("cancelled")),
        (json!({"kind": "interrupted"}), Ok("cancelled")),
        (json!({"kind": "blocked"}), Ok("refusal")),
        (json!({"kind": "max-tokens"}), Ok("max_tokens")),
        (json!({"kind": "error", "error": {"message": "the model said no", "code": "E42"}}), Err("the model said no")),
        (json!({"kind": "a-kind-from-a-newer-program"}), Ok("end_turn")),
        (json!({}), Ok("end_turn")),
    ];
    for (reason, expected) in table {
        let (mut rig, session) = running();
        rig.server_says(&event(&session, "turn/end", json!({"reason": reason.clone()})));
        match (rig.response_to(3), expected) {
            (Some(Ok(result)), Ok(stop)) => assert_eq!(result["stopReason"], json!(stop), "{reason}"),
            (Some(Err(message)), Err(words)) => assert_eq!(message, words, "{reason}"),
            (other, expected) => panic!("{reason}: the engine was told {other:?}, and {expected:?} was meant"),
        }
        assert_eq!(rig.responses().len(), 1, "the prompt is answered once: {reason}");
    }
}

#[test]
fn a_turn_that_failed_says_its_code_and_a_failure_with_no_words_still_says_that_it_failed() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "turn/end", json!({"reason": {"kind": "error", "error": {"code": "rate_limit"}}})));
    let Some(Err(message)) = rig.response_to(3) else { panic!("{:?}", rig.told) };
    assert!(!message.is_empty());
    let failure = rig.told.iter().find_map(|told| match told {
        Message::Response { result: Err(failure), .. } => Some(failure.clone()),
        _ => None,
    });
    assert_eq!(failure.and_then(|failure| failure.data).map(|data| data["code"].clone()), Some(json!("rate_limit")));
}

#[test]
fn a_session_that_goes_quiet_after_a_message_was_read_ends_the_turn_though_no_end_came() {
    let (mut rig, session) = running();
    rig.server_says(&server_notice("session.status", json!({"sessionId": session, "status": "running"})));
    rig.server_says(&server_notice("session.status", json!({"sessionId": session, "status": "idle"})));
    assert!(rig.response_to(3).is_none(), "a message that no step has read is not answered by a quiet session: the turn may not have begun");
    rig.server_says(&user_message(&session, "m1", "do it"));
    rig.server_says(&server_notice("session.status", json!({"sessionId": session, "status": "idle"})));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn"}))));
}

#[test]
fn a_title_the_agent_made_is_the_title_of_the_thread() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "session/title", json!({"title": "Fix the parser"})));
    assert_eq!(rig.updates_of("session_info_update")[0]["title"], json!("Fix the parser"));
    rig.server_says(&event(&session, "session/title", json!({"title": ""})));
    assert_eq!(rig.updates_of("session_info_update").len(), 1, "an empty title says nothing");
}

#[test]
fn a_compaction_is_told_from_its_beginning_to_its_end_and_an_end_that_has_no_beginning_gets_one() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "compaction/start", json!({"reason": "the context is nearly full"})));
    rig.server_says(&event(&session, "compaction/summary", json!({"summary": "We looked at the parser."})));
    rig.server_says(&event(&session, "compaction/end", json!({"tokensBefore": 90000, "tokensAfter": 12000})));
    let steps: Vec<(String, String)> = rig.updates_of("compaction_update").iter().map(|update| (update["compactionId"].as_str().unwrap().to_string(), update["status"].as_str().unwrap().to_string())).collect();
    assert_eq!(steps, [("c1".to_string(), "in_progress".to_string()), ("c1".to_string(), "completed".to_string())]);
    assert_eq!(rig.updates_of("compaction_summary_chunk")[0]["content"]["text"], json!("We looked at the parser."));
    assert_eq!(rig.updates_of("compaction_update")[1]["tokensAfter"], json!(12000));
    rig.forget();
    rig.server_says(&event(&session, "compaction/end", json!({"error": "the model refused to summarize"})));
    let told = rig.updates_of("compaction_update");
    assert_eq!(told.iter().map(|update| update["status"].as_str().unwrap()).collect::<Vec<_>>(), ["in_progress", "failed"], "never an end that has no beginning");
    let notices = rig.updates_of("notice");
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0]["level"], json!("error"));
    assert!(notices[0]["message"].as_str().unwrap().contains("the model refused to summarize"));
}

#[test]
fn a_retry_is_a_quiet_note_with_the_attempt_and_the_reason_where_the_event_gives_them() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "llm/retry", json!({"attempt": 2, "error": {"message": "rate limited"}})));
    rig.server_says(&event(&session, "llm/retry", json!({})));
    let notes = rig.updates_of("notice");
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["level"], json!("warning"));
    let first = notes[0]["message"].as_str().unwrap();
    assert!(first.contains("attempt 2") && first.contains("rate limited"), "{first}");
    assert!(!notes[1]["message"].as_str().unwrap().is_empty(), "an event with nothing in it is still a retry");
}
