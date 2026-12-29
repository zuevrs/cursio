//! Every kind of event that the server's session knows, through the bridge, to what the Thread comes to: the list (`events::KINDS`) says what each becomes, and these tests read the list against what
//! the bridge does, so that a kind cannot be added to one and not the other.

use super::*;
use events::{KINDS, Mark, Way, way_of};

/// What an event of a kind that is told or that moves the bridge has in it, as little as the bridge needs to act on it.
fn sample(kind: &str) -> Value {
    match kind {
        "assistant/message" => json!({"message": {"id": "a1", "content": "words"}}),
        "tool/call" => json!({"callId": "c1", "name": "read", "arguments": {"path": "x"}}),
        "tool/result" => json!({"message": {"toolCallId": "c1", "content": "out"}}),
        "todo/write" => json!({"todos": [{"content": "one task"}]}),
        "session/title" => json!({"title": "A title"}),
        "compaction/start" | "compaction/end" | "llm/retry" => json!({}),
        "compaction/summary" => json!({"summary": "what was said"}),
        "request/context" => json!({"contextWindow": 64000}),
        "job/registered" | "job/settled" => json!({"jobId": "j1"}),
        "turn/end" => json!({"reason": {"kind": "completed"}}),
        "user/message" => json!({"id": "m1", "message": {"content": "hello"}}),
        // The events of the commands are read by the likely names of their fields (`commands.rs`): each of these is a payload that says something, which is what a told kind needs.
        "plan/mode" => json!({"mode": "plan"}),
        "permission/preset" => json!({"preset": "strict"}),
        "goal/change" => json!({"goal": {"id": "g1", "objective": "ship it", "status": "active"}}),
        _ => json!({"some": "payload", "of": ["a", 1, null]}),
    }
}

#[test]
fn the_list_has_every_kind_that_the_package_generates_once_and_says_why_each_that_is_left_out_is() {
    assert_eq!(KINDS.len(), 65, "the 65 kinds of 0.2.3-alpha.4");
    let mut names: Vec<&str> = KINDS.iter().map(|(kind, _)| *kind).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), KINDS.len(), "a kind is on the list once");
    for (kind, way) in KINDS {
        if let Way::Left(why) = way {
            assert!(why.len() > 10, "{kind} is left out and does not say why");
        }
        assert!(!kind.starts_with("plugin:"), "{kind}: a record of a plugin is no kind of the list: it is read as a kind that is not known");
    }
}

#[test]
fn each_kind_comes_to_what_the_list_says_it_does() {
    for (kind, way) in KINDS {
        let mut tracker = events::Tracker::default();
        let heard = tracker.hear(&json!({"type": kind, "data": sample(kind)}));
        match way {
            Way::Told => assert!(!heard.updates.is_empty() && heard.marks.is_empty(), "{kind} is told and says nothing: {heard:?}"),
            Way::Marks => assert!(heard.updates.is_empty() && !heard.marks.is_empty(), "{kind} moves the bridge and says nothing of its own: {heard:?}"),
            Way::Kept => {
                assert!(heard.updates.is_empty() && heard.marks.is_empty(), "{kind} is kept for what comes after: {heard:?}");
                assert_eq!(tracker.window, Some(64000), "{kind} keeps the size of the window");
            }
            Way::Left(_) => assert_eq!(heard, events::Heard::default(), "{kind} is left out and something came of it"),
        }
    }
}

#[test]
fn each_kind_through_the_bridge_reaches_the_engine_as_the_list_says() {
    for (kind, way) in KINDS {
        let (mut rig, session) = open_rig(Server::new());
        rig.engine(&prompt_request(3, &session, "go"));
        rig.forget();
        let before = rig.server.heard.len();
        rig.server_says(&event(&session, kind, sample(kind)));
        assert_eq!(rig.server.heard.len(), before, "{kind}: an event is told to the engine and never answered to the server");
        let updates = rig.updates();
        match way {
            Way::Told => assert!(!updates.is_empty(), "{kind} is told and the engine heard nothing"),
            Way::Left(_) | Way::Kept => assert!(rig.told.is_empty(), "{kind} is left out and the engine was told {:?}", rig.told),
            Way::Marks => assert!(updates.is_empty(), "{kind} moves the bridge and tells nothing: {updates:?}"),
        }
        for update in &updates {
            assert!(update["sessionUpdate"].as_str().is_some_and(|name| !name.is_empty()), "{kind} made an update that has no kind: {update}");
        }
    }
}

#[test]
fn what_is_marked_moves_the_state_of_the_bridge() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "go"));
    rig.server_says(&event(&session, "job/registered", json!({"jobId": "j1"})));
    assert!(rig.bridge.jobs.contains("j1"), "a job that began is known");
    rig.server_says(&event(&session, "job/settled", json!({"jobId": "j1"})));
    assert!(rig.bridge.jobs.is_empty(), "and one that settled is not");
    rig.server_says(&user_message(&session, "m1", "go"));
    assert!(rig.bridge.prompts.front().is_some_and(|prompt| prompt.read), "a message that entered a step is read");
    rig.server_says(&turn_end(&session, "completed"));
    assert!(rig.bridge.prompts.is_empty(), "and the end of the turn answers it");
    let mut tracker = events::Tracker::default();
    let call = tracker.hear(&json!({"type": "tool/call", "data": {"callId": "h1", "name": "subagent", "arguments": {"name": "scout", "prompt": "look around"}}}));
    assert!(matches!(call.marks.as_slice(), [Mark::HelperCalled { .. }]), "a call of the helper tool is marked for the helper that comes of it: {call:?}");
}

#[test]
fn a_kind_that_is_not_on_the_list_and_a_record_of_a_plugin_are_left_alone() {
    for kind in ["plugin:acme/ledger", "plugin:", "a/kind/from/a/newer/program", "", "TURN/END", "turn/end "] {
        assert!(matches!(way_of(kind), Way::Left(_)), "{kind:?}");
        let (mut rig, session) = open_rig(Server::new());
        rig.engine(&prompt_request(3, &session, "go"));
        rig.forget();
        rig.server_says(&event(&session, kind, json!({"reason": {"kind": "error"}, "message": {"content": "words"}, "todos": [{"content": "x"}]})));
        assert!(rig.told.is_empty(), "{kind:?}: {:?}", rig.told);
        assert_eq!(rig.bridge.prompts.len(), 1, "{kind:?} ended the turn that runs");
    }
}

#[test]
fn an_event_of_a_session_that_is_not_the_threads_is_not_told_as_the_threads() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "go"));
    rig.forget();
    rig.server_says(&assistant_says("some-other-session", "x1", "words of somebody else"));
    rig.server_says(&turn_end("some-other-session", "completed"));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    assert!(rig.response_to(3).is_none());
}
