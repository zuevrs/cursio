//! What dsh says late, twice, or of another session, across turns that follow one another, the whole way that a Thread goes (`DshWired`): a goal that comes after its turn is over, a silent command after a silent command, the
//! agents of a helper beside the agent of the Thread, a Stop just before the answer, and an ordinary reply with all of that around it. The note that a command was answered with nothing waits for the effect that the command names
//! (`engine/late_state.rs`); nothing in these turns may end it, begin it or say it for another command, another session or another turn. The server is the stand-in's, and no real dsh was asked.

use super::late_state::{GOAL, PERMISSION, at_rest, effect, effect_told, how_it_ended, nothing_said, pass};
use super::*;
use crate::acp::engine::GRACE;

/// The answer of `session/query` for a command that settled with no words, under the id that the server gave it (`execution.commandId`).
fn settled(command: &str) -> Reply {
    Reply::Result(json!({"kind": "command", "execution": {"commandId": command, "result": {"kind": "text", "text": ""}}}))
}

/// The notice that the activity of a command is over.
fn completed(session: &str, command: &str) -> String {
    server_notice("session.query.completed", json!({"sessionId": session, "commandId": command, "finalResponse": "", "finishReason": "completed"}))
}

/// The status that the server says of the agent that has the session `who`.
fn status(who: &str, state: &str) -> String {
    server_notice("session.status", json!({"sessionId": who, "status": state}))
}

#[test]
fn a_goal_that_dsh_tells_when_no_command_waits_is_news_and_begins_and_ends_nothing() {
    let (mut wired, session) = at_rest(Server::new());
    wired.server_says(&effect(GOAL, &session));
    let told = wired.heard();
    assert!(effect_told(GOAL, &told), "{told:?}");
    assert!(dones(&told).is_empty(), "no turn was open, and none ends: {told:?}");
    assert!(nothing_said(&told).is_empty(), "{told:?}");
    // The same news again changes nothing else, and no wait is begun by it.
    wired.server_says(&effect(GOAL, &session));
    pass(&mut wired, GRACE * 2);
    let told = wired.heard();
    assert!(dones(&told).is_empty(), "{told:?}");
    assert!(nothing_said(&told).is_empty(), "{told:?}");
}

#[test]
fn an_effect_that_is_said_again_when_its_turn_and_its_wait_are_over_is_news_and_not_a_command_answered_twice() {
    for line in [GOAL, PERMISSION] {
        let (mut wired, session) = at_rest(Server::new());
        wired.say(line);
        wired.server_says(&effect(line, &session));
        let mut told = wired.heard();
        pass(&mut wired, GRACE * 2);
        told.extend(wired.heard());
        assert_eq!(how_it_ended(&told), [chat::How::Fine], "{line}: {told:?}");
        assert!(effect_told(line, &told), "{line}: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: {told:?}");
        // The server says it once more, when nothing waits for it.
        wired.server_says(&effect(line, &session));
        pass(&mut wired, GRACE * 2);
        let told = wired.heard();
        assert!(how_it_ended(&told).is_empty(), "{line}: the command is not ended a second time: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: {told:?}");
    }
}

#[test]
fn a_command_that_follows_a_silent_one_is_called_empty_by_its_own_name_and_the_first_is_let_go() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say(GOAL);
    let mut told = wired.heard();
    // The next command is typed while the wait for the goal's effect is open.
    wired.say(PERMISSION);
    told.extend(wired.heard());
    pass(&mut wired, GRACE * 2);
    told.extend(wired.heard());
    assert_eq!(how_it_ended(&told), [chat::How::Fine, chat::How::Fine], "{told:?}");
    let said = nothing_said(&told);
    assert!(said.len() == 1 && said[0].contains("/permission"), "only the later command is named, and once: {told:?}");
    // What dsh tells of the goal after that is the news it is, and nothing is said again.
    wired.server_says(&effect(GOAL, &session));
    let told = wired.heard();
    assert!(effect_told(GOAL, &told), "{told:?}");
    assert!(nothing_said(&told).is_empty(), "{told:?}");
}

#[test]
fn what_a_helper_says_of_a_goal_a_preset_or_an_end_does_not_end_the_wait_of_the_thread() {
    for (line, name) in [(GOAL, "goal"), (PERMISSION, "permission")] {
        let (mut wired, _) = at_rest(Server::new());
        wired.say(line);
        wired.heard();
        // A helper has a goal, a preset and an end of a command of its own: the server says them all, each in its own session.
        wired.server_says(&effect(line, "child-1"));
        wired.server_says(&completed("child-1", "c7"));
        wired.server_says(&status("child-1", "idle"));
        let told = wired.heard();
        assert!(!effect_told(line, &told), "{line}: the state of a helper is not the Thread's: {told:?}");
        pass(&mut wired, GRACE * 2);
        let said = nothing_said(&wired.heard());
        assert!(said.len() == 1 && said[0].contains(&format!("/{name}")), "{line}: the command of the Thread is still the one that waits: {said:?}");
    }
}

#[test]
fn an_update_that_another_session_says_does_not_end_the_wait_of_the_thread_whatever_it_is() {
    for (line, kind) in [(GOAL, "goal_updated"), (PERMISSION, "config_option_update")] {
        let (mut wired, _) = at_rest(Server::new());
        wired.say(line);
        wired.heard();
        // The agent's own words to the engine, as an agent that has helpers says them: the kind that would end the wait, and a refusal, each of a session that is not the Thread's.
        for update in [json!({"sessionUpdate": kind}), json!({"sessionUpdate": "notice", "level": "error", "message": "a helper could not go on"})] {
            wired.talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "child-1", "update": update}}));
        }
        pass(&mut wired, GRACE * 2);
        assert_eq!(nothing_said(&wired.heard()).len(), 1, "{line}: the note is said, for nothing of the Thread's came");
    }
}

#[test]
fn a_helper_that_goes_idle_while_the_thread_works_ends_no_turn_of_the_thread() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.heard();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    wired.server_says(&status("child-1", "running"));
    wired.server_says(&status("child-1", "idle"));
    let told = wired.heard();
    assert!(dones(&told).is_empty(), "the end of the helper is not the end of the Thread's turn: {told:?}");
    wired.server_says(&server_notice("subagent.finished", json!({"parentSessionId": session, "childSessionId": "child-1", "status": "ok", "stopReason": "end_turn"})));
    wired.server_says(&assistant_says(&session, "a1", "The scout found three loaders."));
    wired.server_says(&turn_end(&session, "completed"));
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "The scout found three loaders.")), "{told:?}");
}

#[test]
fn a_turn_that_the_server_ends_twice_or_whose_idle_is_said_twice_is_over_once() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.heard();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&assistant_says(&session, "a1", "Done."));
    wired.server_says(&turn_end(&session, "completed"));
    wired.server_says(&turn_end(&session, "completed"));
    wired.server_says(&status(&session, "idle"));
    wired.server_says(&status(&session, "idle"));
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "one turn, ended once: {told:?}");
}

#[test]
fn a_stop_that_comes_before_the_answer_of_a_command_ends_it_stopped_and_no_wait_follows() {
    for line in [GOAL, PERMISSION] {
        let (mut wired, session) = at_rest(Server::new().answer("session/query", Reply::Silence));
        wired.say(line);
        wired.heard();
        wired.says(chat::Input::Cancel);
        let mut told = wired.heard();
        pass(&mut wired, GRACE * 2);
        told.extend(wired.heard());
        assert!(dones(&told).iter().any(|(how, _)| *how == chat::How::Stopped), "{line}: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: a command that was stopped was not answered with nothing: {told:?}");
        // What the process that was begun after the Stop says of it is news, as ever, and calls nothing empty.
        wired.server_says(&effect(line, &session));
        pass(&mut wired, GRACE * 2);
        assert!(nothing_said(&wired.heard()).is_empty(), "{line}");
    }
}

#[test]
fn a_stop_at_rest_while_the_wait_is_open_ends_nothing_and_leaves_the_wait_as_it_was() {
    for line in [GOAL, PERMISSION] {
        let (mut wired, session) = at_rest(Server::new());
        wired.say(line);
        wired.heard();
        wired.says(chat::Input::Cancel);
        let told = wired.heard();
        assert!(dones(&told).is_empty(), "{line}: no turn runs, and none ends: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: a Stop does not hurry the note: {told:?}");
        // The effect that comes after the Stop is told, and it ends the wait.
        wired.server_says(&effect(line, &session));
        assert!(effect_told(line, &wired.heard()), "{line}");
        pass(&mut wired, GRACE * 2);
        assert!(nothing_said(&wired.heard()).is_empty(), "{line}");
    }
}

#[test]
fn an_answer_that_was_on_its_way_when_the_person_stopped_begins_no_wait() {
    // The engine alone: the answer left the agent before the Stop reached it, ends well, and names the update that may follow.
    let mut talk = thread();
    let first = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk.says(chat::Input::Say { text: GOAL.into(), files: Vec::new() });
    talk.heard();
    talk.says(chat::Input::Cancel);
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn", "stateFollows": ["goal_updated"]}}));
    talk.later(GRACE * 2);
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(nothing_said(&told).is_empty(), "a turn that the person stopped is not one that was answered with nothing: {told:?}");
    assert!(!dones(&told).is_empty(), "the turn is over: {told:?}");
    // The effect that comes after that is news.
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "goal", "objective": "make the build green", "status": "active"}}));
    talk.later(GRACE * 2);
    talk.ev(Ev::Tick);
    let told = talk.heard();
    assert!(nothing_said(&told).is_empty(), "{told:?}");
}

#[test]
fn an_ordinary_reply_keeps_its_words_in_its_turn_beside_a_late_end_a_helpers_idle_and_a_repeated_status() {
    let (mut wired, session) = at_rest(Server::new().answer("session/query", settled("c1")));
    wired.say(GOAL);
    wired.heard();
    wired.say("what is left?");
    wired.server_says(&user_message(&session, "m2", "what is left?"));
    wired.server_says(&status(&session, "running"));
    wired.server_says(&status(&session, "running"));
    // The goal's rounds end inside the turn of the message that came after it, and a helper that the model has goes quiet.
    wired.server_says(&completed(&session, "c1"));
    wired.server_says(&status("child-1", "idle"));
    wired.server_says(&assistant_says(&session, "a2", "Two tasks are left."));
    wired.server_says(&turn_end(&session, "completed"));
    let mut told = wired.heard();
    pass(&mut wired, GRACE * 2);
    told.extend(wired.heard());
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "the message ends once, at its own end: {told:?}");
    let said_at = told.iter().position(|event| matches!(event, chat::Event::Said { text, .. } if text == "Two tasks are left.")).expect("the words are told");
    let end_at = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("the turn ends");
    assert!(said_at < end_at, "the words are told in the turn, and the turn does not end before them: {told:?}");
    assert!(nothing_said(&told).is_empty(), "{told:?}");
}
