//! The list of the helpers of dsh's own process: `subagent.started` and `subagent.finished` become the helper events that the Agents chip and the Subagents view are drawn from, with the name, what
//! the helper was asked, where it is and its end. Nothing here stops or steers ONE helper (the card says no Stop for it); reading one is `helper_words`.

use super::*;

fn running() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.forget();
    (rig, session)
}

/// A call of the `subagent` tool, as the stream tells it.
fn calls(rig: &mut Rig, session: &str, call: &str, name: Option<&str>, task: &str) {
    let mut arguments = json!({"task": task});
    if let Some(name) = name {
        arguments["name"] = json!(name);
    }
    rig.server_says(&event(session, "tool/call", json!({"callId": call, "name": "subagent", "arguments": arguments})));
}

fn begins(rig: &mut Rig, parent: &str, child: &str) {
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": parent, "childSessionId": child})));
}

fn ends(rig: &mut Rig, parent: &str, child: &str, how: Value) {
    let mut finished = json!({"parentSessionId": parent, "childSessionId": child});
    for (key, value) in how.as_object().cloned().unwrap_or_default() {
        finished[key] = value;
    }
    rig.server_says(&server_notice("subagent.finished", finished));
}

fn limit() -> String {
    "dsh lists the subagents that run inside its own process. A subagent that runs somewhere else is not listed, and its end is not told.".to_string()
}

#[test]
fn a_helper_is_told_with_its_name_what_it_was_asked_where_it_is_and_its_end() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("scout"), "find the loaders\nand list them");
    rig.forget();
    begins(&mut rig, &session, "child-1");
    let began = rig.updates_of("subagent_update");
    assert_eq!(began.len(), 1, "{:?}", rig.updates());
    assert_eq!(began[0]["sessionId"], json!("child-1"));
    assert_eq!(began[0]["title"], json!("scout"), "its name is the one the call gave it");
    assert_eq!(began[0]["description"], json!("find the loaders"), "what it was asked, as one line");
    assert_eq!(began[0]["state"], json!({"state": "running"}));
    assert_eq!(began[0]["capabilities"], json!({}), "nothing of it can be stopped or told");
    rig.forget();
    ends(&mut rig, &session, "child-1", json!({"status": "ok", "stopReason": "end_turn"}));
    let over = rig.updates_of("subagent_update");
    assert_eq!(over, [json!({"sessionUpdate": "subagent_update", "sessionId": "child-1", "state": {"state": "idle", "stopReason": "end_turn"}})]);
}

#[test]
fn the_list_says_once_that_it_is_the_helpers_of_dsh_s_own_process() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("one"), "first");
    calls(&mut rig, &session, "c2", Some("two"), "second");
    rig.forget();
    begins(&mut rig, &session, "child-1");
    begins(&mut rig, &session, "child-2");
    let notes: Vec<String> = rig.updates_of("notice").iter().filter_map(|note| note["message"].as_str().map(str::to_string)).collect();
    assert_eq!(notes, [limit()], "once for the Thread, where the first helper is told, and in the words of the card: a helper that runs elsewhere is not here");
    assert_eq!(rig.updates_of("subagent_update").len(), 2);
}

#[test]
fn a_helper_is_the_one_of_the_oldest_call_that_no_helper_was_taken_for() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("alpha"), "task of alpha");
    calls(&mut rig, &session, "c2", Some("beta"), "task of beta");
    calls(&mut rig, &session, "c3", None, "a task with no name");
    rig.forget();
    for child in ["child-a", "child-b", "child-c"] {
        begins(&mut rig, &session, child);
    }
    let told: Vec<(String, Option<String>, String)> = rig
        .updates_of("subagent_update")
        .iter()
        .map(|update| (update["sessionId"].as_str().unwrap().to_string(), update["title"].as_str().map(str::to_string), update["description"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(
        told,
        [
            ("child-a".to_string(), Some("alpha".to_string()), "task of alpha".to_string()),
            ("child-b".to_string(), Some("beta".to_string()), "task of beta".to_string()),
            ("child-c".to_string(), None, "a task with no name".to_string()),
        ]
    );
}

#[test]
fn a_call_that_began_no_helper_does_not_name_the_helpers_that_come_after_it() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("refused"), "a task that never began");
    rig.server_says(&event(&session, "tool/result", json!({"message": {"toolCallId": "c1", "isError": true, "content": "no such kind of helper"}})));
    calls(&mut rig, &session, "c2", Some("scout"), "the task of the second call");
    rig.forget();
    begins(&mut rig, &session, "child-1");
    let began = rig.updates_of("subagent_update");
    assert_eq!((began[0]["title"].as_str(), began[0]["description"].as_str()), (Some("scout"), Some("the task of the second call")), "{:?}", rig.updates());
}

#[test]
fn the_result_of_a_call_that_began_a_helper_takes_no_other_call_away() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("alpha"), "task of alpha");
    calls(&mut rig, &session, "c2", Some("beta"), "task of beta");
    begins(&mut rig, &session, "child-a");
    let result = json!({"message": {"source": {"kind": "tool", "callId": "c1"}, "content": [{"type": "tool-result", "toolCallId": "c1", "isError": false, "content": [{"type": "text", "text": "alpha is done"}]}]}});
    rig.server_says(&event(&session, "tool/result", result));
    rig.forget();
    begins(&mut rig, &session, "child-b");
    assert_eq!(rig.updates_of("subagent_update")[0]["title"], json!("beta"), "{:?}", rig.updates());
}

#[test]
fn a_helper_that_no_call_named_says_what_it_was_asked_when_its_own_first_message_comes() {
    let (mut rig, session) = running();
    begins(&mut rig, &session, "child-1");
    rig.forget();
    let first = event("child-1", "user/message", json!({"id": "u1", "message": {"role": "user", "content": [{"type": "text", "text": "read the whole of src/\nand say what is in it"}], "source": {"kind": "user"}}}));
    rig.server_says(&first);
    assert_eq!(rig.updates_of("subagent_update"), [json!({"sessionUpdate": "subagent_update", "sessionId": "child-1", "description": "read the whole of src/"})]);
    rig.forget();
    rig.server_says(&event("child-1", "user/message", json!({"id": "u2", "message": {"content": "and a second one"}})));
    assert!(rig.updates().is_empty(), "what it was asked is said once: {:?}", rig.updates());
}

#[test]
fn what_a_helper_says_and_does_in_its_own_session_is_not_the_threads() {
    let (mut rig, session) = running();
    calls(&mut rig, &session, "c1", Some("scout"), "look");
    begins(&mut rig, &session, "child-1");
    rig.forget();
    rig.server_says(&assistant_says("child-1", "ca1", "the helper's own words"));
    rig.server_says(&event("child-1", "tool/call", json!({"callId": "cc1", "name": "read", "arguments": {"path": "/work/project/a.rs"}})));
    rig.server_says(&turn_end("child-1", "completed"));
    rig.server_says(&event("stranger", "user/message", json!({"message": {"content": "a session that is nobody's"}})));
    // Its words and its call are read since the card of a helper shows them (`helper_words`), and told as the updates of the HELPER's session: none is the Thread's own, and its turn's end moves nothing.
    let notices = rig.notices_of("session/update");
    assert_eq!(notices.len(), 2, "{:?}", rig.updates());
    assert!(notices.iter().all(|params| params["sessionId"] == json!("child-1")), "{notices:?}");
    assert!(rig.responses().is_empty(), "{:?}", rig.responses());
    assert!(rig.bridge.prompts.front().is_some_and(|prompt| prompt.engine_id == json!(3)), "a helper's turn is not the Thread's turn: the prompt still waits");
}

#[test]
fn a_helper_of_a_helper_and_a_helper_that_is_the_session_itself_are_not_listed_and_one_is_made_once() {
    let (mut rig, session) = running();
    rig.forget();
    begins(&mut rig, "child-1", "grandchild");
    begins(&mut rig, &session, &session);
    begins(&mut rig, &session, "");
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session})));
    rig.server_says(&server_notice("subagent.started", json!({})));
    assert!(rig.updates().is_empty(), "{:?}", rig.updates());
    begins(&mut rig, &session, "child-1");
    begins(&mut rig, &session, "child-1");
    assert_eq!(rig.updates_of("subagent_update").len(), 1, "the card is made once");
}

#[test]
fn an_end_with_no_beginning_is_told_as_both_and_a_second_end_changes_nothing() {
    let (mut rig, session) = running();
    rig.forget();
    ends(&mut rig, &session, "child-9", json!({"status": "ok", "stopReason": "end_turn"}));
    let told = rig.updates_of("subagent_update");
    assert_eq!(told.len(), 2, "its row is never an end with no beginning: {:?}", rig.updates());
    assert_eq!(told[0]["state"], json!({"state": "running"}));
    assert_eq!(told[1]["state"]["state"], json!("idle"));
    rig.forget();
    ends(&mut rig, &session, "child-9", json!({"status": "ok"}));
    assert!(rig.updates().is_empty(), "{:?}", rig.updates());
}

#[test]
fn how_a_run_ended_is_told_as_the_end_that_it_was() {
    let table: [(&str, Value, &str, Option<&str>); 6] = [
        ("accepted", json!({"status": "ok", "stopReason": "end_turn"}), "end_turn", None),
        ("cut by the ceiling", json!({"status": "ok", "stopReason": "max_tokens"}), "max_tokens", None),
        ("cancelled", json!({"status": "ok", "stopReason": "cancelled by the user"}), "cancelled", None),
        ("failed", json!({"status": "error", "stopReason": "the model could not be reached"}), "error", Some("the model could not be reached")),
        ("failed and aborted", json!({"status": "error", "stopReason": "aborted"}), "cancelled", Some("aborted")),
        ("failed with no reason", json!({"status": "error"}), "error", Some("the subagent failed")),
    ];
    for (what, how, stop, error) in table {
        let (mut rig, session) = running();
        begins(&mut rig, &session, "child-1");
        rig.forget();
        ends(&mut rig, &session, "child-1", how);
        let state = rig.updates_of("subagent_update")[0]["state"].clone();
        assert_eq!(state["state"], json!("idle"), "{what}");
        assert_eq!(state["stopReason"], json!(stop), "{what}");
        assert_eq!(state["error"]["message"].as_str(), error, "{what}: a failure carries the reason, which the card says");
    }
}

#[test]
fn the_helpers_that_are_kept_in_mind_have_a_bound() {
    let (mut rig, session) = running();
    for at in 0..200 {
        begins(&mut rig, &session, &format!("child-{at}"));
    }
    assert!(rig.bridge.helpers.running() < 200, "{}", rig.bridge.helpers.running());
    for at in 0..200 {
        calls(&mut rig, &session, &format!("c{at}"), Some("n"), "t");
    }
    // The call of a helper that is never started does not pile up either: the helper that comes is the oldest that is kept.
    begins(&mut rig, &session, "the-last");
    assert!(rig.updates_of("subagent_update").last().is_some_and(|update| update["sessionId"] == json!("the-last")));
}
