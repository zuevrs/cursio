//! A helper that a helper starts, told in the older form of the helper frames (`subagent_spawned`): the adapter announces it on the session of its parent and names no call, so
//! the only thing that says whose it is, is the session the frame came on. Its card nests in the card of that session, as the helper of the standard form does, where it was drawn
//! at the top of the Thread beside the helper that started it.

use super::*;

/// A `subagent_spawned` of the older form for the child session `child`, said on the session `on`.
fn spawned(on: &str, child: &str, name: &str, task: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {"sessionId": on, "update": {"sessionUpdate": "subagent_spawned", "subagentSessionId": child, "name": name, "task": task}}
    })
}

/// A Thread with its turn begun, ready for helpers.
fn thread_at_work() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "codex-acp"}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "look into it".into(), files: vec![] });
    let _ = talk.heard();
    talk
}

#[test]
fn a_helper_that_a_helper_starts_is_nested_under_it_where_the_frame_names_no_call() {
    let mut talk = thread_at_work();
    // The first helper is announced on the Thread's own session, the second on the session of the first.
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentSessionId": "s1:subagent:a", "name": "Explore", "task": "Search the handlers"}));
    talk.hears(spawned("s1:subagent:a", "s1:subagent:a:subagent:b", "Worker", "Read one handler"));
    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, parent: None, .. } if id == "s1:subagent:a")),
        "a helper that the Thread's own session announces stands at the top: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, parent: Some(parent), .. } if id == "s1:subagent:a:subagent:b" && parent == "s1:subagent:a")),
        "the helper of a helper sits under its parent's card: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::Subagents { items } if items.iter().any(|item| item.id == "s1:subagent:a:subagent:b" && item.parent_call.as_deref() == Some("s1:subagent:a")))),
        "the roster says whose it is as well: {events:?}"
    );
}

#[test]
fn a_call_that_the_frame_names_is_still_the_parent_over_the_session_it_came_on() {
    let mut talk = thread_at_work();
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentSessionId": "s1:subagent:a", "name": "Explore", "task": "Search the handlers"}));
    let mut frame = spawned("s1:subagent:a", "s1:subagent:a:subagent:b", "Worker", "Read one handler");
    frame["params"]["update"]["parentToolCallId"] = json!("call-7");
    talk.hears(frame);
    let events = talk.heard();
    assert!(
        events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, parent: Some(parent), .. } if id == "s1:subagent:a:subagent:b" && parent == "call-7")),
        "a parent that the frame names wins: {events:?}"
    );
}
