//! How an agent words the result of one of its tools is what its program says over the wire, and a program of another maker, a newer version or a plugin
//! says it in shapes that the dialects here did not meet: a `content` that is not a list, a `rawOutput` that is a number, a status of a letter of three bytes,
//! a URI with nothing after its scheme. Each reader of a tool update is given what a stranger might send (`mutate::run`) and says what it can, and never panics.

use super::dialect::{canonical_tool_name, echoed_command_input_in_content, is_aborted_text, is_never_ran_text, omp_device_call_title, omp_device_intent_of, omp_uri_in_args, omp_uri_parts, omp_uri_read_title, shown_of, tool_name_of, whole};
use crate::testkit::mutate::{self, INPUTS};
use serde_json::Value;

const UPDATES: &[&str] = &[
    r#"{"sessionUpdate":"tool_call_update","toolCallId":"1","status":"completed","title":"Run ls","kind":"execute","content":[{"type":"content","content":{"type":"text","text":"a\nb\n"}}],"rawInput":{"command":"ls","i":"list"},"rawOutput":{"output":"a\nb\n","exit_code":0}}"#,
    r#"{"sessionUpdate":"tool_call","toolCallId":"2","status":"in_progress","kind":"read","rawInput":{"path":"xd://agent_start","intent":"look"},"content":[]}"#,
    r#"{"toolCallId":"3","status":"failed","content":[{"type":"diff","path":"/x/я","oldText":"a","newText":"б"}],"rawOutput":"Tool was not executed because the run was aborted"}"#,
    r#"{"content":"not a list","rawOutput":12,"rawInput":[1,2],"status":"日本"}"#,
    r#"{"content":[null,1,"x",[],{},{"type":"content"},{"content":{"text":null}}],"rawOutput":{"stdout":["a"],"stderr":5,"exitCode":"0"},"rawInput":{"file_path":"proc://","command":["ls"]}}"#,
    r#"{"toolName":"Bash","name":"bash","tool":{"name":"Read"},"title":"","_meta":{"claudeCode":{"toolName":"Edit"}}}"#,
];

const WORDS: &[&str] = &["xd://agent_start", "proc://job1/kill", "skill://foo", "help://bash/usage", "XD://", "://", "xd://\n", "  proc://я/日  ", "read", "Bash", "multi_tool_use.parallel", "mcp__x__y", "Aborted: Cancelled", "Tool was not executed because the run was aborted"];

#[test]
fn an_update_of_a_tool_that_a_stranger_sent_is_shown_as_far_as_it_can_be_and_never_panics() {
    let given = mutate::run("tool update", &UPDATES.iter().map(|update| update.as_bytes().to_vec()).collect::<Vec<_>>(), INPUTS, 0xd1a1, |input| {
        let Ok(update) = serde_json::from_slice::<Value>(input) else { return };
        let content: Vec<Value> = update.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
        for status in ["completed", "failed", "in_progress", "pending", "", "日本"] {
            let _ = shown_of(&content, update.get("rawOutput"), update.get("rawInput"), status);
        }
        let _ = shown_of(&[], None, None, "completed");
        let _ = echoed_command_input_in_content(&content, update.get("rawInput"));
        let _ = tool_name_of(&update);
        let _ = whole(&update);
        let _ = omp_uri_in_args(&update);
        if let Some(input) = update.get("rawInput") {
            let _ = omp_uri_in_args(input);
            let _ = omp_device_intent_of(Some("write"), Some(input));
            let _ = omp_device_intent_of(Some("read"), Some(input));
            let _ = omp_device_intent_of(None, Some(input));
        }
    });
    assert!(given >= INPUTS);
}

#[test]
fn the_words_of_a_tool_and_of_an_internal_address_are_read_or_refused_and_never_panic() {
    let given = mutate::run("tool words", &WORDS.iter().map(|word| word.as_bytes().to_vec()).collect::<Vec<_>>(), INPUTS, 0xd1a2, |input| {
        let text = String::from_utf8_lossy(input);
        let _ = canonical_tool_name(&text);
        let _ = is_never_ran_text(&text);
        let _ = is_aborted_text(&text);
        if let Some((scheme, rest)) = omp_uri_parts(&text) {
            let _ = omp_device_call_title(scheme, rest);
            let _ = omp_uri_read_title(scheme, rest);
        }
        let _ = omp_device_call_title(&text, &text);
        let _ = omp_uri_read_title(&text, &text);
    });
    assert!(given >= INPUTS);
}
