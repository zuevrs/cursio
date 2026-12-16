//! What dsh says late, twice, or of another session, and whom the Thread puts it to, at the bridge. The server says the status of every agent of its runtime and the end of a command long after its answer (a goal ends after its
//! rounds), so a status or an end that names another session or another command is neither the end of the Thread's turn nor of the query that waits. The shapes are those of the package's own types: `session.status` is
//! `{sessionId, status}`, `session.query.completed` is `{sessionId, commandId, finalResponse, finishReason}`, and the answer to a query for a command is `{kind: "command", execution: {commandId, result}}`. No real dsh was asked.

use super::*;

/// The answer of `session/query` for a command that settled with `words` (none where it printed none), under the id that the server gave it.
fn settled(command: &str, words: &str) -> Reply {
    Reply::Result(json!({"kind": "command", "execution": {"commandId": command, "result": {"kind": "text", "text": words}}}))
}

/// The notice that the activity of a command is over.
fn completed(session: &str, command: &str, reason: &str, words: &str) -> String {
    server_notice("session.query.completed", json!({"sessionId": session, "commandId": command, "finalResponse": words, "finishReason": reason}))
}

/// The status of the agent that has the session `who`.
fn status(who: &str, state: &str) -> String {
    server_notice("session.status", json!({"sessionId": who, "status": state}))
}

/// The answer of a prompt that a turn or a command ended well.
fn end_turn() -> Value {
    json!({"stopReason": "end_turn"})
}

/// The notes that the engine was told, as `(level, words)`.
fn notes(rig: &Rig) -> Vec<(String, String)> {
    rig.updates_of("notice").iter().map(|note| (note["level"].as_str().unwrap_or_default().to_string(), note["message"].as_str().unwrap_or_default().to_string())).collect()
}

#[test]
fn the_status_of_a_helper_is_no_end_of_the_turn_of_the_thread() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "do it"));
    rig.server_says(&user_message(&session, "m1", "do it"));
    // A helper works and goes quiet while the agent of the Thread waits for its result: the server says the status of each agent.
    rig.server_says(&status("child-1", "running"));
    rig.server_says(&status("child-1", "idle"));
    assert!(rig.response_to(3).is_none(), "the turn goes on: {:?}", rig.told);
    // The agent of the Thread going quiet is the end, as it was.
    rig.server_says(&status(&session, "idle"));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
    // A status that names no session is the Thread's, as the notice of the end of a command that names none is.
    rig.engine(&prompt_request(4, &session, "and then"));
    rig.server_says(&user_message(&session, "m2", "and then"));
    rig.server_says(&server_notice("session.status", json!({"status": "idle"})));
    assert_eq!(rig.response_to(4), Some(Ok(end_turn())));
}

#[test]
fn a_status_that_is_said_twice_ends_the_turn_once_and_answers_no_message_that_no_step_has_read() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    rig.engine(&prompt_request(4, &session, "second"));
    rig.server_says(&user_message(&session, "m1", "first"));
    rig.server_says(&status(&session, "idle"));
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
    assert!(rig.response_to(4).is_none(), "the second message waits at the server for the next turn: {:?}", rig.told);
    // The same status again is no end of what has not begun.
    rig.forget();
    rig.server_says(&status(&session, "idle"));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // The next turn reads it and ends as a turn does, once.
    rig.server_says(&user_message(&session, "m2", "second"));
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(rig.response_to(4), Some(Ok(end_turn())));
    assert_eq!(rig.responses().iter().filter(|(id, _)| id.as_u64() == Some(4)).count(), 1, "{:?}", rig.told);
}

#[test]
fn the_late_end_of_a_command_that_was_answered_is_no_end_of_the_query_that_waits_now() {
    // A goal is set and answered at once; the notice of its end comes when its rounds are over. A compaction that was asked meanwhile is still at work.
    let (mut rig, session) = open_rig(Server::new().answer("session/query", settled("c1", "")).answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/goal keep the build green"));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn", "stateFollows": ["goal_updated"]}))), "{:?}", rig.told);
    rig.engine(&prompt_request(4, &session, "/compact"));
    rig.forget();
    let rounds_over = completed(&session, "c1", "completed", "The build is green.");
    rig.server_says(&rounds_over);
    assert!(rig.told.is_empty(), "the goal's end is not the compaction's, and its words are not said: {:?}", rig.told);
    // Said again, it is no more than it was.
    rig.server_says(&rounds_over);
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // The end of the compaction is what ends it.
    rig.server_says(&completed(&session, "c2", "completed", ""));
    assert_eq!(rig.response_to(4), Some(Ok(end_turn())));
}

#[test]
fn the_late_end_of_a_command_that_its_own_event_ended_first_is_no_end_of_the_query_that_waits_now() {
    // The pages say that the lifecycle events of a command come before the answer to its query: `command/done` ends the query, the answer that follows finds nothing that waits, and the notice of the goal's
    // end comes after its rounds. The id that the event names is what tells that notice from the end of a query that waits.
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence).answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/goal keep the build green"));
    let asked = rig.server.first_query_id().expect("the goal was asked of the server");
    rig.server_says(&event(&session, "command/run", json!({"commandId": "c1", "name": "goal"})));
    rig.server_says(&event(&session, "command/done", json!({"commandId": "c1", "kind": "success"})));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn", "stateFollows": ["goal_updated"]}))), "{:?}", rig.told);
    rig.server_says(&json!({"jsonrpc": "2.0", "id": asked, "result": {"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "text", "text": ""}}}}).to_string());
    rig.engine(&prompt_request(4, &session, "/compact"));
    rig.forget();
    rig.server_says(&completed(&session, "c1", "completed", "The build is green."));
    assert!(rig.told.is_empty(), "the goal's end is not the compaction's, though the event of its own end came first: {:?}", rig.told);
    rig.server_says(&completed(&session, "c2", "completed", ""));
    assert_eq!(rig.response_to(4), Some(Ok(end_turn())));
}

#[test]
fn the_late_end_of_an_older_command_does_not_use_up_the_failure_that_the_command_answered_last_may_still_tell() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", settled("c1", "")).answer("session/query", settled("c2", "")));
    rig.engine(&prompt_request(3, &session, "/goal keep the build green"));
    rig.engine(&prompt_request(4, &session, "/permission danger-full-access"));
    rig.forget();
    // The goal's rounds are over: news of the goal, none of the permission command that was answered after it.
    rig.server_says(&completed(&session, "c1", "completed", "The build is green."));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // The permission command did not take after all: the notice of its end says so, and it is told.
    rig.server_says(&completed(&session, "c2", "error", "no such preset"));
    let said = notes(&rig);
    assert!(said.iter().any(|(level, words)| level == "error" && words.contains("/permission") && words.contains("no such preset")), "{said:?}");
}

#[test]
fn an_end_that_names_no_command_or_one_whose_answer_has_not_come_is_put_to_the_oldest_query_as_it_always_was() {
    for named in [None, Some("c9")] {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence).answer("session/query", Reply::Silence));
        rig.engine(&prompt_request(3, &session, "/compact"));
        rig.engine(&prompt_request(4, &session, "/permission strict"));
        let notice = match named {
            Some(command) => completed(&session, command, "completed", ""),
            None => server_notice("session.query.completed", json!({"sessionId": session})),
        };
        rig.server_says(&notice);
        assert_eq!(rig.response_to(3), Some(Ok(end_turn())), "{named:?}: {:?}", rig.told);
        assert!(rig.response_to(4).is_none(), "{named:?}: the one that came after waits for its own end: {:?}", rig.told);
    }
}

#[test]
fn a_notice_of_the_end_that_is_said_twice_ends_one_query() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence).answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/compact"));
    let over = completed(&session, "c1", "completed", "");
    rig.server_says(&over);
    assert_eq!(rig.response_to(3), Some(Ok(end_turn())));
    rig.engine(&prompt_request(4, &session, "/permission strict"));
    rig.forget();
    rig.server_says(&over);
    assert!(rig.told.is_empty(), "the repeat ends nothing that was asked after it: {:?}", rig.told);
}

#[test]
fn an_effect_and_an_end_that_are_said_twice_are_told_once_and_change_no_answer() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", settled("c1", "")));
    rig.engine(&prompt_request(3, &session, "/permission danger-full-access"));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn", "stateFollows": ["config_option_update"]}))), "{:?}", rig.told);
    rig.forget();
    let effect = event(&session, "permission/preset", json!({"preset": "danger-full-access"}));
    rig.server_says(&effect);
    rig.server_says(&effect);
    assert_eq!(rig.updates_of("config_option_update").len(), 1, "the preset is told when it changes, and not again: {:?}", rig.told);
    assert_eq!(rig.updates_of("notice").len(), 1, "{:?}", rig.told);
    let told = rig.told.len();
    let over = completed(&session, "c1", "completed", "");
    rig.server_says(&over);
    rig.server_says(&over);
    assert_eq!(rig.told.len(), told, "the end of a command that was answered, said again, says nothing: {:?}", rig.told);
    assert!(rig.responses().is_empty(), "the prompt was answered once, and is not answered again: {:?}", rig.told);
}

#[test]
fn what_a_helper_says_of_a_command_a_goal_or_a_preset_is_not_the_threads() {
    let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
    rig.engine(&prompt_request(3, &session, "/goal keep the build green"));
    rig.forget();
    rig.server_says(&completed("child-1", "c7", "completed", ""));
    rig.server_says(&event("child-1", "goal/change", json!({"operation": "create", "goal": {"objective": "scout the loaders", "phase": "active"}})));
    rig.server_says(&event("child-1", "permission/preset", json!({"preset": "strict"})));
    rig.server_says(&event("child-1", "command/done", json!({"name": "goal"})));
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    // The command of the Thread waits for its own end still.
    rig.server_says(&completed(&session, "c1", "completed", ""));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn", "stateFollows": ["goal_updated"]}))), "{:?}", rig.told);
}
