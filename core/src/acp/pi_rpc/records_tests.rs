//! Every kind of record that pi writes, through the bridge, to what the engine hears.

use super::stand_in::*;
use super::*;
use crate::acp::Detail;
use crate::chat;

/// A bridge with a prompt on its way and pi's run begun: the state in which the records of a run come.
fn at_work() -> Wire {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire
}

#[test]
fn the_words_and_the_thoughts_of_a_run_reach_the_thread_as_they_come() {
    let mut wire = at_work();
    wire.play(&[text_delta("Hel"), text_delta("lo"), thinking_delta("hmm"), text_delta(""), thinking_delta("")]);
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["agent_message_chunk", "agent_message_chunk", "agent_thought_chunk"]);
    assert_eq!(updates[0]["content"], json!({"type": "text", "text": "Hel"}));
    assert_eq!(updates[1]["content"]["text"], "lo");
    assert_eq!(updates[2]["content"]["text"], "hmm");
}

#[test]
fn what_is_not_a_word_of_the_model_is_not_told() {
    let mut wire = at_work();
    // The parts of a message that pi streams, of which only the words and the thoughts are the Thread's: the arguments of a call that is being written are not shown as the model's words.
    for kind in ["start", "text_start", "text_end", "thinking_start", "thinking_end", "toolcall_start", "toolcall_delta", "toolcall_end", "done", "error", "something_new"] {
        wire.pi_says(json!({"type": "message_update", "assistantMessageEvent": {"type": kind, "contentIndex": 0, "delta": "{\"path\":"}}));
    }
    wire.pi_says(json!({"type": "message_update"}));
    wire.pi_says(json!({"type": "message_update", "assistantMessageEvent": "text_delta"}));
    wire.pi_says(json!({"type": "message_start", "message": {"role": "assistant"}}));
    wire.pi_says(json!({"type": "turn_end", "message": {"role": "assistant"}, "toolResults": []}));
    assert!(wire.updates().is_empty());
}

#[test]
fn a_record_that_the_bridge_does_not_know_is_taken_and_says_nothing() {
    let mut wire = at_work();
    for record in [json!({"type": "something_pi_adds_later", "data": {"a": 1}}), json!({"type": "extension_ui_request"}), json!({"type": "response"})] {
        assert!(wire.line(&record.to_string()), "a record that is not known is still a record: {record}");
    }
    assert!(wire.take().is_empty());
    assert!(wire.bridge.turn.is_some(), "the turn is still open");
}

#[test]
fn a_tool_is_a_row_from_its_start_to_its_end() {
    let mut wire = at_work();
    wire.pi_says(tool_start("t1", "read", json!({"path": "src/a.rs", "offset": 10})));
    wire.pi_says(json!({"type": "tool_execution_update", "toolCallId": "t1", "toolName": "read", "args": {}, "partialResult": {"content": [{"type": "text", "text": "line 1"}]}}));
    wire.pi_says(tool_end("t1", "read", "line 1\nline 2", false));
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["tool_call", "tool_call_update", "tool_call_update"]);
    let (begun, going, ended) = (&updates[0], &updates[1], &updates[2]);
    assert_eq!((begun["toolCallId"].as_str(), begun["title"].as_str(), begun["kind"].as_str(), begun["status"].as_str()), (Some("t1"), Some("read"), Some("read"), Some("in_progress")));
    assert_eq!(begun["rawInput"], json!({"path": "src/a.rs", "offset": 10}));
    assert_eq!(begun["locations"], json!([{"path": "src/a.rs", "line": 10}]));
    // The adapter names the tool in `_meta.pi.tool`, and the Thread reads it from there for both roads.
    assert_eq!(begun["_meta"]["pi"]["tool"], "read");
    assert_eq!((going["toolCallId"].as_str(), going["status"].as_str()), (Some("t1"), Some("in_progress")));
    assert_eq!(going["content"][0]["content"]["text"], "line 1");
    assert_eq!((ended["toolCallId"].as_str(), ended["status"].as_str()), (Some("t1"), Some("completed")));
    assert_eq!(ended["content"][0]["content"]["text"], "line 1\nline 2");
    assert_eq!(ended["rawOutput"]["content"][0]["text"], "line 1\nline 2");
    assert_eq!(ended["_meta"]["pi"]["tool"], "read");
}

#[test]
fn a_tool_that_failed_is_a_row_that_failed() {
    let mut wire = at_work();
    wire.pi_says(tool_start("t2", "bash", json!({"command": "false"})));
    wire.pi_says(tool_end("t2", "bash", "exit code 1", true));
    let updates = wire.updates();
    assert_eq!(updates[0]["kind"], "execute");
    assert_eq!(updates[1]["status"], "failed");
    assert_eq!(updates[1]["content"][0]["content"]["text"], "exit code 1");
}

#[test]
fn a_tool_with_no_id_or_nothing_to_show_is_no_row() {
    let mut wire = at_work();
    wire.pi_says(json!({"type": "tool_execution_start", "toolName": "read", "args": {}}));
    wire.pi_says(json!({"type": "tool_execution_update", "toolName": "read", "partialResult": {"content": [{"type": "text", "text": "x"}]}}));
    wire.pi_says(json!({"type": "tool_execution_end", "toolName": "read", "result": {}, "isError": false}));
    // An update that carries nothing the row could show leaves the row as it is.
    wire.pi_says(json!({"type": "tool_execution_update", "toolCallId": "t3", "toolName": "bash", "args": {}, "partialResult": {"content": []}}));
    assert!(wire.updates().is_empty());
    // A call whose result is empty ends all the same.
    wire.pi_says(json!({"type": "tool_execution_end", "toolCallId": "t3", "toolName": "write", "result": {}, "isError": false}));
    let updates = wire.updates();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0]["status"], "completed");
    assert!(updates[0].get("content").is_none());
}

#[test]
fn a_tool_is_a_kind_of_row_by_its_name() {
    for (name, kind) in [
        ("read", "read"),
        ("write", "edit"),
        ("edit", "edit"),
        ("bash", "execute"),
        ("grep", "search"),
        ("find", "search"),
        ("ls", "search"),
        ("deploy_to_staging", "other"),
        ("", "other"),
    ] {
        assert_eq!(tool_kind(name), kind, "{name}");
    }
}

#[test]
fn the_row_of_a_tool_is_made_of_what_the_adapters_row_is_made_of() {
    // The three tools of the recorded trace of the adapter (an edit with its diff, the todo list, the subagent roster) in the shapes that pi's own records give them, which carry the
    // same `details` of the result: what the Thread reads is found in the same place on both roads.
    let adapter = std::fs::read_to_string(crate::testkit::tree::root().join("core/src/vendors/traces/pi/pi_todo.jsonl")).expect("the trace is in the tree");
    let kept: Vec<Value> = adapter
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|line| line.pointer("/params/update").cloned())
        .filter(|update| update.pointer("/rawOutput/details").is_some())
        .collect();
    assert_eq!(kept.len(), 3, "an edit, a todo list and a roster");
    let mut wire = at_work();
    for adapters in &kept {
        let name = adapters["_meta"]["pi"]["tool"].as_str().expect("the adapter names the tool").to_string();
        let details = adapters["rawOutput"]["details"].clone();
        wire.pi_says(tool_start("x", &name, json!({"path": "src/catalogue.rs"})));
        wire.pi_says(json!({"type": "tool_execution_end", "toolCallId": "x", "toolName": name, "result": {"content": [{"type": "text", "text": "done"}], "details": details}, "isError": false}));
        let updates = wire.updates();
        let ours = updates.last().expect("the end of the row");
        assert_eq!(ours["_meta"], adapters["_meta"], "the tool is named in the same place: {name}");
        assert_eq!(ours["rawOutput"]["details"], adapters["rawOutput"]["details"], "the result is kept as it came: {name}");
    }
}

#[test]
fn the_rows_that_pi_gives_are_read_by_the_thread() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    let diff = "--- a/src/catalogue.rs\n+++ b/src/catalogue.rs\n@@ -40,2 +40,3 @@\n let a = 1;\n-let b = 2;\n+let b = 3;\n+let c = 4;";
    rig.play(&[
        agent_start(),
        tool_start("e1", "edit", json!({"path": "src/catalogue.rs"})),
        json!({"type": "tool_execution_end", "toolCallId": "e1", "toolName": "edit", "result": {"content": [{"type": "text", "text": "Successfully replaced text."}], "details": {"diff": diff}}, "isError": false}),
        tool_start("t1", "todo", json!({})),
        json!({"type": "tool_execution_end", "toolCallId": "t1", "toolName": "todo", "result": {"content": [], "details": {"todos": [
            {"id": "1", "content": "Inspect Pi session store", "status": "completed"},
            {"id": "2", "content": "Replay Pi ACP trace", "status": "in_progress"},
        ]}}, "isError": false}),
        tool_start("b1", "bash", json!({"command": "cargo check"})),
        tool_end("b1", "bash", "Finished", false),
    ]);
    let told = rig.talk.heard();
    let began: Vec<(String, String)> = told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, kind, .. } = event { Some((id.clone(), kind.clone())) } else { None }).collect();
    assert_eq!(began, [("e1".to_string(), "edit".to_string()), ("t1".to_string(), "other".to_string()), ("b1".to_string(), "execute".to_string())]);
    let edit_details = told.iter().find_map(|event| if let chat::Event::ToolEnded { id, details, ok: true, .. } = event { (id == "e1").then(|| details.clone()) } else { None }).expect("the edit ended well");
    assert!(edit_details.contains(&Detail::Removed("let b = 2;".into())), "{edit_details:?}");
    assert!(edit_details.contains(&Detail::Added("let b = 3;".into())), "{edit_details:?}");
    assert!(edit_details.contains(&Detail::Added("let c = 4;".into())), "{edit_details:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Todos { phases } if format!("{phases:?}").contains("Replay Pi ACP trace"))), "the todo list is the Thread's: {told:?}");
}

#[test]
fn what_pi_holds_in_its_queue_is_read_and_a_stop_empties_it() {
    let mut wire = at_work();
    wire.pi_says(queue_update(&["look at the other file too"], &[]));
    // The Thread's queue is the engine's: a list that names none of the lines that wait there would take them for lines that pi had begun, so it is not told.
    assert!(wire.updates().is_empty());
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    assert_eq!((wire.commands_of("abort").len(), wire.commands_of("clear_queue").len()), (1, 1));
    let kinds = wire.kinds();
    let at = |kind: &str| kinds.iter().position(|found| found == kind).expect(kind);
    assert!(at("clear_queue") < at("abort"), "the queue is emptied first: a message that waits there would begin the next run the moment this one ends: {kinds:?}");

    let mut empty = at_work();
    empty.pi_says(queue_update(&[], &[]));
    empty.pi_says(queue_update(&["x"], &["y"]));
    empty.pi_says(queue_update(&[], &[]));
    empty.asks(4, "session/cancel", json!({"sessionId": "s"}));
    assert_eq!((empty.commands_of("abort").len(), empty.commands_of("clear_queue").len()), (1, 0), "nothing is held, nothing is emptied");
}

#[test]
fn a_compaction_of_pi_is_a_compaction_of_the_thread() {
    for (start, end) in [("compaction_start", "compaction_end"), ("auto_compaction_start", "auto_compaction_end")] {
        let mut wire = at_work();
        wire.pi_says(json!({"type": start, "reason": "threshold"}));
        wire.pi_says(json!({"type": end, "reason": "threshold", "result": {"summary": "Earlier work, in short.", "tokensBefore": 90000}, "aborted": false, "willRetry": false}));
        let updates = wire.updates();
        assert_eq!(kinds_of(&updates), ["compaction_update", "compaction_update"], "{start}");
        assert_eq!((updates[0]["status"].as_str(), updates[0]["reason"].as_str()), (Some("in_progress"), Some("threshold")));
        assert_eq!(updates[1]["status"], "completed");
        assert_eq!(updates[1]["tokensBefore"], 90000);
        assert_eq!(updates[1]["summary"], "Earlier work, in short.");
    }
}

#[test]
fn a_compaction_that_was_stopped_or_failed_says_so() {
    let mut wire = at_work();
    wire.pi_says(json!({"type": "compaction_start", "reason": "manual"}));
    wire.pi_says(json!({"type": "compaction_end", "reason": "manual", "result": null, "aborted": true, "willRetry": false}));
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "notice", "compaction_update"]);
    assert_eq!(updates[2]["status"], "cancelled");

    wire.pi_says(json!({"type": "compaction_start", "reason": "overflow"}));
    wire.pi_says(json!({"type": "compaction_end", "reason": "overflow", "aborted": false, "willRetry": false, "errorMessage": "the summary was too long"}));
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["compaction_update", "notice", "compaction_update"]);
    assert_eq!(updates[1]["level"], "error");
    assert_eq!(updates[1]["message"], format!("{}: the summary was too long", omp_rpc::COMPACTION_FAILED));
    assert_eq!(updates[2]["status"], "failed");
}

#[test]
fn a_try_again_is_said_in_the_words_of_the_adapter() {
    let mut wire = at_work();
    wire.pi_says(json!({"type": "auto_retry_start", "attempt": 1, "maxAttempts": 3, "delayMs": 2000, "errorMessage": "overloaded"}));
    wire.pi_says(json!({"type": "auto_retry_start", "attempt": 2}));
    wire.pi_says(json!({"type": "auto_retry_end", "success": true, "attempt": 2}));
    let updates = wire.updates();
    let words: Vec<&str> = updates.iter().map(|update| update["message"].as_str().unwrap_or_default()).collect();
    assert_eq!(words, ["Retrying (attempt 1/3, waiting 2s)...", "Retrying...", "Retry finished, resuming."]);
    assert!(updates.iter().all(|update| update["sessionUpdate"] == "notice" && update["level"] == "info"));
    // They are the lines that the card knows for the adapter's retries, so a Thread tells them as it does there.
    for line in &words {
        assert!(crate::vendors::pi::SPEC.acp_quirks.adapter_line(line).is_some(), "{line}");
    }
}

#[test]
fn an_extension_that_fails_is_a_red_note_with_its_own_name() {
    let mut wire = at_work();
    wire.pi_says(json!({"type": "extension_error", "extensionPath": "/home/me/.pi/agent/extensions/guard.ts", "event": "tool_call", "error": "boom"}));
    wire.pi_says(json!({"type": "extension_error"}));
    let updates = wire.updates();
    assert_eq!(updates[0]["level"], "error");
    assert_eq!(updates[0]["message"], "guard.ts failed: boom");
    assert_eq!(updates[1]["message"], "an extension failed: it failed");
}

#[test]
fn the_words_that_pi_writes_are_made_inert_as_those_of_any_agent_are() {
    let mut wire = at_work();
    wire.pi_says(text_delta("a \u{1b}[31mred\u{1b}[0m word\u{7} and \u{1b}]52;c;c2VjcmV0\u{7}no clipboard"));
    wire.pi_says(tool_start("t1", "bash", json!({"command": "echo \u{1b}[2J"})));
    wire.pi_says(tool_end("t1", "bash", "done\u{1b}[31m!", false));
    let updates = wire.updates();
    assert_eq!(updates[0]["content"]["text"], "a red word and no clipboard", "an escape that a model wrote is not carried to the screen");
    assert!(!updates[1]["rawInput"]["command"].as_str().unwrap_or_default().contains('\u{1b}'), "{:?}", updates[1]);
    assert!(!updates[2]["content"][0]["content"]["text"].as_str().unwrap_or_default().contains('\u{1b}'), "{:?}", updates[2]);
}
