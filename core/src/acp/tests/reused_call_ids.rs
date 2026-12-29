//! Two calls that an agent gave the same id (`build227`, L4, C26: a call that was restarted, a counter that began again). The Thread had one row for them, the title
//! of the second over the first, and the first call was lost: its row said what the second said, and a call that had ended could not end again (what is over stays
//! over, so the end of the second was never told). Now each call is a call of its own with a row of its own, whatever the agent that numbers them alike calls its tool and
//! however it words the command; what the agent says of "the call" after that, its end and the question about it, is said of the last one; and the call that is told
//! again with more in it (a title that was a bare word, an input that comes in pieces, the same words twice) is still the one call that it was.

use super::*;

/// The call of a command in the words of each agent that is read by this crate: how it names its tool and what its input looks like.
type Way = (&'static str, fn(&str, &str, &str) -> Value);

const WAYS: [Way; 5] = [
    ("claude", |id, command, status| {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": command, "kind": "execute", "status": status,
               "rawInput": {"command": command, "description": "A command"}, "_meta": {"claudeCode": {"toolName": "Bash"}}})
    }),
    ("codex", |id, command, status| {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": format!("Run {command}"), "kind": "execute", "status": status,
               "rawInput": {"command": ["bash", "-lc", command], "cwd": "/work"}, "_meta": {"codex": {"toolName": "exec_command"}}})
    }),
    ("omp", |id, command, status| {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": format!("bash: {command}"), "kind": "execute", "status": status,
               "rawInput": {"command": command}, "name": "bash"})
    }),
    ("opencode", |id, command, status| {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "bash", "kind": "execute", "status": status,
               "rawInput": {"command": command, "description": "A command"}, "_meta": {"opencode": {"toolName": "bash"}}})
    }),
    ("cursor", |id, command, status| {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": format!("`{command}`"), "kind": "execute", "status": status,
               "rawInput": {"command": command, "working_directory": "/work"}, "_meta": {"cursor": {"toolName": "shell"}}})
    }),
];

/// The end of the call `id` that says `printed`.
fn over(id: &str, printed: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed",
           "content": [{"type": "content", "content": {"type": "text", "text": printed}}]})
}

/// The ids of the calls that began in `draws`, in order.
fn began(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Began { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

/// The ids of the calls that ended in `draws`, in order.
fn ended(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Ended { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

#[test]
fn a_call_that_begins_again_with_another_command_is_a_call_of_its_own() {
    for (agent, call) in WAYS {
        let mut transcript = Transcript::default();
        let first = transcript.update(&call("d1", "echo one", "in_progress"));
        assert_eq!(began(&first), ["d1"], "{agent}");
        let second = transcript.update(&call("d1", "echo two", "in_progress"));
        assert_eq!(began(&second), ["d1#2"], "{agent}: the second call has a row of its own: {second:?}");
        assert!(ended(&second).is_empty(), "{agent}: nothing ended");
        // What the agent says of the call after that is said of the one that is at work now, and the first is left as it was.
        let done = transcript.update(&over("d1", "two"));
        assert_eq!(ended(&done), ["d1#2"], "{agent}: {done:?}");
    }
}

#[test]
fn a_call_that_ended_and_begins_again_is_ended_again() {
    for (agent, call) in WAYS {
        let mut transcript = Transcript::default();
        transcript.update(&call("d1", "echo one", "in_progress"));
        let first = transcript.update(&over("d1", "one"));
        assert_eq!(ended(&first), ["d1"], "{agent}");
        let second = transcript.update(&call("d1", "echo two", "in_progress"));
        assert_eq!(began(&second), ["d1#2"], "{agent}: {second:?}");
        // The end of the second was never told while a call that was over could not end again.
        let done = transcript.update(&over("d1", "two"));
        assert_eq!(ended(&done), ["d1#2"], "{agent}: {done:?}");
        let Some(Draw::Ended { details, ok, .. }) = done.iter().find(|draw| matches!(draw, Draw::Ended { .. })) else { unreachable!() };
        assert!(*ok && details.iter().any(|detail| matches!(detail, Detail::Output(line) if line.contains("two"))), "{agent}: {details:?}");
    }
}

#[test]
fn a_third_call_with_the_same_id_is_the_third() {
    let mut transcript = Transcript::default();
    let call = WAYS[0].1;
    for (words, id) in [("echo one", "d1"), ("echo two", "d1#2"), ("echo three", "d1#3")] {
        let told = transcript.update(&call("d1", words, "in_progress"));
        assert_eq!(began(&told), [id]);
    }
    assert_eq!(ended(&transcript.update(&over("d1", "three"))), ["d1#3"]);
}

#[test]
fn a_call_that_is_told_again_with_more_in_it_is_still_one_call() {
    for (agent, call) in WAYS {
        // A bare placeholder first, the input after it.
        let mut transcript = Transcript::default();
        let bare = json!({"sessionUpdate": "tool_call", "toolCallId": "d1", "title": "Terminal", "kind": "execute", "status": "pending", "rawInput": {}});
        assert_eq!(began(&transcript.update(&bare)), ["d1"], "{agent}");
        assert!(began(&transcript.update(&call("d1", "echo one", "in_progress"))).is_empty(), "{agent}: the input came after the title");
        // The same words twice, and the same call at its end told as a call.
        assert!(began(&transcript.update(&call("d1", "echo one", "in_progress"))).is_empty(), "{agent}: the same words twice");
        transcript.update(&over("d1", "one"));
        assert!(began(&transcript.update(&call("d1", "echo one", "completed"))).is_empty(), "{agent}: the end told again as a call");
    }
    // An input that comes in pieces: each piece is the start of what the next one says.
    let mut transcript = Transcript::default();
    let call = WAYS[0].1;
    assert_eq!(began(&transcript.update(&call("d1", "ec", "pending"))), ["d1"]);
    assert!(began(&transcript.update(&call("d1", "echo on", "pending"))).is_empty());
    assert!(began(&transcript.update(&call("d1", "echo one", "in_progress"))).is_empty());
}

#[test]
fn what_asks_about_a_reused_id_is_asked_of_the_call_at_work() {
    let mut transcript = Transcript::default();
    let call = WAYS[1].1;
    transcript.update(&call("d1", "echo one", "in_progress"));
    assert_eq!(transcript.live_id("d1"), "d1");
    transcript.update(&call("d1", "echo two", "in_progress"));
    assert_eq!(transcript.live_id("d1"), "d1#2");
    assert_eq!(transcript.live_id("elsewhere"), "elsewhere");
}
