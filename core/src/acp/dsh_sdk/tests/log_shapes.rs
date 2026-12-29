//! A call's result as the server's own logs word it. The stream carries the events that the logs keep, and a log holds a result as a message whose `content` is a list of `tool-result` parts, one for each
//! call that it answers, each with its id, its failure and its words; the page of the server words it as the message of a single tool. The Thread shows what a call printed, and whether it failed, from either.

use super::*;

/// A rig with a turn that runs: the prompt of id 3 was sent.
fn running() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "do it"));
    rig.forget();
    (rig, session)
}

/// The data of a `tool/result` as a log keeps it: the id of the call on the message's source, and again on its one part, which holds the failure and the words.
fn logged(call: &str, failed: bool, words: &str) -> Value {
    json!({"turn": 1, "step": 1, "message": {"source": {"kind": "tool", "callId": call}, "content": [
        {"type": "tool-result", "toolCallId": call, "isError": failed, "content": [{"type": "text", "text": words}]}
    ]}})
}

/// How a call ended, as the Thread is told: the call, its status and the first words of its card.
fn ending(call: &str, status: &str, words: &str) -> (String, String, String) {
    (call.to_string(), status.to_string(), words.to_string())
}

/// Every ending that the rig has heard since it last forgot, in order.
fn endings(rig: &Rig) -> Vec<(String, String, String)> {
    let said = |value: &Value| value.as_str().unwrap_or_default().to_string();
    rig.updates_of("tool_call_update").iter().map(|update| (said(&update["toolCallId"]), said(&update["status"]), said(&update["content"][0]["content"]["text"]))).collect()
}

#[test]
fn a_result_worded_as_a_log_words_it_ends_the_call_with_what_it_printed() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/call", json!({"turn": 1, "step": 1, "callId": "call_1", "name": "bash", "arguments": "{\"command\":\"echo hi\"}"})));
    rig.server_says(&event(&session, "tool/result", logged("call_1", false, "hi\n")));
    assert_eq!(rig.updates_of("tool_call").len(), 1, "the call had its row when it began, and its end makes no second one: {:?}", rig.updates());
    assert_eq!(endings(&rig), [ending("call_1", "completed", "hi\n")], "{:?}", rig.updates());
}

#[test]
fn a_call_that_a_log_says_failed_is_failed_and_the_servers_own_reason_is_what_the_person_reads_when_it_gave_one() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/result", logged("call_2", true, "no such file")));
    assert_eq!(endings(&rig), [ending("call_2", "failed", "no such file")], "a failure that the part says is a failure, with the words the call was given");
    let mut data = logged("call_3", true, "retry with another path");
    data["error"] = json!({"reason": "the file does not exist"});
    rig.server_says(&event(&session, "tool/result", data));
    assert_eq!(endings(&rig).last(), Some(&ending("call_3", "failed", "the file does not exist")));
}

#[test]
fn a_message_that_answers_two_calls_ends_both_each_with_its_own_outcome_and_words() {
    let (mut rig, session) = running();
    let data = json!({"message": {"source": {"kind": "tool", "callId": "c1"}, "content": [
        {"type": "tool-result", "toolCallId": "c1", "isError": false, "content": [{"type": "text", "text": "first"}]},
        {"type": "tool-result", "toolCallId": "c2", "isError": true, "content": "second"},
    ]}});
    rig.server_says(&event(&session, "tool/result", data));
    assert_eq!(endings(&rig), [ending("c1", "completed", "first"), ending("c2", "failed", "second")], "{:?}", rig.updates());
    assert_eq!(rig.updates_of("tool_call").len(), 2, "each call that was never told has its row first");
}

#[test]
fn a_part_that_names_no_call_belongs_to_the_call_its_message_names() {
    let (mut rig, session) = running();
    let data = json!({"message": {"source": {"kind": "tool", "callId": "c7"}, "content": [{"type": "tool-result", "isError": false, "content": [{"type": "text", "text": "ok"}]}]}});
    rig.server_says(&event(&session, "tool/result", data));
    assert_eq!(endings(&rig), [ending("c7", "completed", "ok")], "{:?}", rig.updates());
}

#[test]
fn a_result_that_names_no_call_anywhere_says_nothing_and_what_is_no_result_is_passed_over() {
    let (mut rig, session) = running();
    rig.server_says(&event(&session, "tool/result", json!({"message": {"content": [{"type": "tool-result", "content": "lost"}, "stray", 7, null]}})));
    rig.server_says(&event(&session, "tool/result", json!({"message": {"content": []}})));
    rig.server_says(&event(&session, "tool/result", json!({})));
    assert!(rig.updates().is_empty(), "nothing can be told of a call that no one names: {:?}", rig.updates());
}
