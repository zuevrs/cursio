//! What dsh's card says of its two calls about helpers, `wait_agent` and `list_agents` (`reword_call`), and of what the wait gave back (`result_without_marks`). The calls and the results are the real
//! frames of `traces/dsh/dsh_first.jsonl` (33 to 40): `wait_agent` with `{"timeout_ms": 120000}` that came back `{"timedOut":false}`, and `list_agents` with `{}`. The rest are the shapes that only look like
//! them, which must be left as they came.

use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

fn said(title: &str, kind: &str) -> Option<Reworded> {
    VendorId::Dsh.spec().acp_quirks.reword_call(&CallWords { title, kind, meta: None, input: None, places: None })
}

/// The update that completes a call with the one text given, as dsh's frame 35 does.
fn result_of(words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": "call_00_ET_4N4y2yuW5DQO0DoLSJj82877", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// The words that the card gives the update, where it gives any.
fn sentence(update: &Value) -> Option<String> {
    let made = VendorId::Dsh.spec().acp_quirks.result_without_marks(update)?;
    made.pointer("/content/0/content/text").or_else(|| made.pointer("/content/0/text"))?.as_str().map(str::to_string)
}

#[test]
fn the_two_calls_about_helpers_are_said_in_the_words_that_the_thread_has_for_them() {
    assert_eq!(said("wait_agent", "other"), Some(Reworded::titled("Waiting on subagents")));
    assert_eq!(said("list_agents", "other"), Some(Reworded::titled("Listing agents")));
    // The title as the engine keeps it may have spaces round it.
    assert_eq!(said("  wait_agent \n", "other"), Some(Reworded::titled("Waiting on subagents")));
}

#[test]
fn another_name_or_another_kind_is_left_as_it_came() {
    for title in ["wait_agents", "Wait_agent", "wait_agent: x", "wait agent", "waitagent", "wait", "list_agent", "list_agents x", "subagent", "job_output", "bash", ""] {
        assert_eq!(said(title, "other"), None, "{title:?}");
    }
    // A command, a read or a search that happens to have the name is none of the two calls.
    for kind in ["execute", "read", "search", "edit", "subagent", ""] {
        assert_eq!(said("wait_agent", kind), None, "{kind:?}");
        assert_eq!(said("list_agents", kind), None, "{kind:?}");
    }
}

#[test]
fn a_wait_that_ended_is_a_helper_that_finished_and_one_that_ran_out_is_a_helper_still_at_work() {
    assert_eq!(sentence(&result_of("{\"timedOut\":false}")).as_deref(), Some("A subagent finished"));
    assert_eq!(sentence(&result_of("{\"timedOut\":true}")).as_deref(), Some("Timed out, a subagent is still at work"));
    // The spaces and the break that a writer of JSON may put round it or in it.
    assert_eq!(sentence(&result_of(" { \"timedOut\" : false }\n")).as_deref(), Some("A subagent finished"));
}

#[test]
fn only_the_text_of_the_one_block_is_changed() {
    let update = result_of("{\"timedOut\":false}");
    let made = VendorId::Dsh.spec().acp_quirks.result_without_marks(&update).expect("the real result");
    let mut want = update.clone();
    want["content"][0]["content"]["text"] = json!("A subagent finished");
    assert_eq!(made, want);
    // A block that holds its text itself, with nothing nested, is changed at its own place.
    let plain = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed", "content": [{"type": "text", "text": "{\"timedOut\":true}"}]});
    let made = VendorId::Dsh.spec().acp_quirks.result_without_marks(&plain).expect("the same words in the other shape");
    assert_eq!(made["content"][0]["text"], "Timed out, a subagent is still at work");
    assert_eq!(made["content"][0]["type"], "text");
}

#[test]
fn a_text_that_is_not_exactly_that_object_is_left_as_it_came() {
    for words in [
        "{\"timedOut\":\"false\"}",
        "{\"timedOut\":null}",
        "{\"timedOut\":0}",
        "{\"timedOut\":1}",
        "{}",
        "{\"timedout\":false}",
        "{\"timedOut\":false,\"agent\":\"starter\"}",
        "{\"agent\":\"starter\",\"timedOut\":true}",
        "[{\"timedOut\":false}]",
        "[]",
        "false",
        "\"timedOut\"",
        "timedOut false",
        "timedOut: false",
        "{\"timedOut\":false} and more",
        "not json {\"timedOut\":false}",
        "{\"timedOut\":false",
        "",
        "   ",
        "lead [running] \u{2014} root agent\nhi-helper [inactive] \u{2014} Say hi only\nstarter [inactive] \u{2014} Start hi-sayer helper",
    ] {
        assert_eq!(sentence(&result_of(words)), None, "{words:?}");
    }
}

#[test]
fn an_update_that_is_not_the_end_of_a_call_with_one_block_of_text_is_left_as_it_came() {
    let words = json!({"type": "content", "content": {"type": "text", "text": "{\"timedOut\":false}"}});
    // Two blocks, no block, no content, and content that is not a list.
    for content in [json!([words, words]), json!([]), json!(null), json!("{\"timedOut\":false}"), json!({"text": "{\"timedOut\":false}"})] {
        let update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed", "content": content});
        assert_eq!(sentence(&update), None, "{update}");
    }
    let mut update = result_of("{\"timedOut\":false}");
    update.as_object_mut().unwrap().remove("content");
    assert_eq!(sentence(&update), None);
    // The first frame of a call and a message of the agent say no result, whatever words they hold.
    for kind in ["tool_call", "agent_message_chunk", "agent_thought_chunk", "plan", ""] {
        let mut update = result_of("{\"timedOut\":false}");
        update["sessionUpdate"] = json!(kind);
        assert_eq!(sentence(&update), None, "{kind:?}");
    }
    // A block of an image or a diff has no text to read.
    let diff = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "content": [{"type": "diff", "path": "a", "oldText": "", "newText": "b"}]});
    assert_eq!(sentence(&diff), None);
}
