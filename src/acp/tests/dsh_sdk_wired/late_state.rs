//! A command of dsh's own whose effect dsh says as an event (`/goal`, `/permission`), the whole way that a Thread goes (`DshWired`). The server may say the event before it answers the command or after, and the Thread says that dsh
//! answered nothing only where nothing came: where the event is first the turn had work in it, and where it is after the answer the note waits a moment for it (`engine/late_state.rs`, `GRACE`). The server is the stand-in's; what it
//! says of its commands is read as `dsh_sdk/commands.rs` says, and a real capture that corrects a name changes that file and the lines that say it here.

use super::*;
use crate::acp::engine::GRACE;
use std::time::Duration;

pub(super) const GOAL: &str = "/goal make the build green";
pub(super) const PERMISSION: &str = "/permission danger-full-access";

/// A Thread of dsh over its SDK that has had one turn and is at rest.
pub(super) fn at_rest(server: Server) -> (DshWired, String) {
    let mut wired = DshWired::start(server);
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&turn_end(&session, "completed"));
    wired.heard();
    (wired, session)
}

/// Lets `by` pass, and the engine is ticked once.
pub(super) fn pass(wired: &mut DshWired, by: Duration) {
    wired.talk.later(by);
    wired.talk.ev(Ev::Tick);
    wired.run();
}

/// How each turn that the Thread was told about ended.
pub(super) fn how_it_ended(told: &[chat::Event]) -> Vec<chat::How> {
    dones(told).iter().map(|(how, _)| *how).collect()
}

/// The notes that say that dsh answered nothing, in the order told.
pub(super) fn nothing_said(told: &[chat::Event]) -> Vec<String> {
    said_notes(told).into_iter().filter(|note| note.contains("answered nothing")).collect()
}

/// The event by which dsh says what the command `line` did.
pub(super) fn effect(line: &str, session: &str) -> String {
    if line.starts_with("/goal") {
        sdk_event(session, "goal/change", json!({"operation": "create", "goal": {"objective": "make the build green", "phase": "active"}}))
    } else {
        sdk_event(session, "permission/preset", json!({"preset": "danger-full-access"}))
    }
}

/// Whether the Thread was told what the command `line` did: the goal's line, or the preset in the Permissions control.
pub(super) fn effect_told(line: &str, told: &[chat::Event]) -> bool {
    if line.starts_with("/goal") {
        told.iter().any(|event| matches!(event, chat::Event::Goal { goal: Some(_) }))
    } else {
        told.iter().rev().find_map(|event| match event {
            chat::Event::Settings { items } => items.iter().find(|item| item.id == "permission").map(|item| item.current.clone()),
            _ => None,
        }) == Some("danger-full-access".to_string())
    }
}

#[test]
fn a_command_whose_effect_dsh_tells_after_its_answer_is_over_at_once_and_is_never_called_empty() {
    for line in [GOAL, PERMISSION] {
        let (mut wired, session) = at_rest(Server::new());
        wired.say(line);
        let told = wired.heard();
        assert_eq!(how_it_ended(&told), [chat::How::Fine], "{line}: the turn is over when dsh answers, and is not held for what may come: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: {told:?}");
        wired.server_says(&effect(line, &session));
        let told = wired.heard();
        assert!(effect_told(line, &told), "{line}: the effect is told when it comes: {told:?}");
        pass(&mut wired, GRACE * 2);
        let told = wired.heard();
        assert!(nothing_said(&told).is_empty(), "{line}: nothing is said when the wait is over: {told:?}");
    }
}

#[test]
fn a_command_whose_effect_dsh_tells_before_its_answer_is_not_called_empty_either() {
    for line in [GOAL, PERMISSION] {
        let (mut wired, session) = at_rest(Server::new().answer("session/query", Reply::Silence));
        wired.say(line);
        wired.server_says(&effect(line, &session));
        wired.server_says(&server_notice("session.query.completed", json!({"sessionId": session})));
        let told = wired.heard();
        assert_eq!(how_it_ended(&told), [chat::How::Fine], "{line}: {told:?}");
        assert!(effect_told(line, &told), "{line}: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: {told:?}");
        pass(&mut wired, GRACE * 2);
        assert!(nothing_said(&wired.heard()).is_empty(), "{line}: nothing is said when the wait would have been over");
    }
}

#[test]
fn a_command_that_dsh_answers_with_nothing_and_never_tells_an_effect_for_is_told_once_when_the_wait_is_over() {
    for (line, name) in [(GOAL, "goal"), (PERMISSION, "permission")] {
        let (mut wired, _) = at_rest(Server::new());
        wired.say(line);
        let told = wired.heard();
        assert_eq!(how_it_ended(&told), [chat::How::Fine], "{line}: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{line}: not before the wait is over: {told:?}");
        pass(&mut wired, GRACE - Duration::from_millis(500));
        assert!(nothing_said(&wired.heard()).is_empty(), "{line}: still within the wait");
        pass(&mut wired, Duration::from_secs(1));
        let told = wired.heard();
        assert_eq!(nothing_said(&told), [format!("dsh answered nothing to /{name}")], "{line}: {told:?}");
        pass(&mut wired, GRACE * 5);
        assert!(nothing_said(&wired.heard()).is_empty(), "{line}: said once");
    }
}

#[test]
fn a_command_that_dsh_refuses_ends_failed_at_once_with_its_reason_and_is_never_called_empty() {
    let refused = [
        Reply::Failure(-32000, "no such preset"),
        Reply::Result(json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "error", "text": "no such preset"}}})),
    ];
    for reply in refused {
        let (mut wired, _) = at_rest(Server::new().answer("session/query", reply));
        wired.say("/permission nope");
        let told = wired.heard();
        assert_eq!(how_it_ended(&told), [chat::How::Failed], "{told:?}");
        assert!(dones(&told).iter().any(|(_, words)| words.contains("/permission") && words.contains("no such preset")), "{told:?}");
        assert!(nothing_said(&told).is_empty(), "{told:?}");
        pass(&mut wired, GRACE * 2);
        assert!(nothing_said(&wired.heard()).is_empty(), "no wait was begun for a refusal");
    }
}

#[test]
fn a_refusal_that_dsh_says_after_an_empty_answer_is_the_answer_and_no_note_of_nothing_follows_it() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say("/permission nope");
    let told = wired.heard();
    assert_eq!(how_it_ended(&told), [chat::How::Fine], "the answer said that the command ended well: {told:?}");
    wired.server_says(&server_notice("session.query.completed", json!({"sessionId": session, "error": "no such preset"})));
    let told = wired.heard();
    assert!(said_notes(&told).iter().any(|note| note.contains("/permission") && note.contains("no such preset")), "the refusal is told: {told:?}");
    pass(&mut wired, GRACE * 2);
    assert!(nothing_said(&wired.heard()).is_empty(), "a command that was refused is not also one that was answered with nothing");
}

#[test]
fn the_change_of_another_state_does_not_answer_a_command_and_neither_does_one_that_came_before_it() {
    for (line, other, name) in [(GOAL, PERMISSION, "goal"), (PERMISSION, GOAL, "permission")] {
        let (mut wired, session) = at_rest(Server::new());
        wired.say(line);
        wired.heard();
        wired.server_says(&effect(other, &session));
        let told = wired.heard();
        assert!(effect_told(other, &told), "{line}: the change that came is told as the news that it is: {told:?}");
        pass(&mut wired, GRACE * 2);
        assert_eq!(nothing_said(&wired.heard()), [format!("dsh answered nothing to /{name}")], "{line}: the change of another state is no answer of this command");
    }
    // A goal that was changed before the command was typed is no answer to it.
    let (mut wired, session) = at_rest(Server::new());
    wired.server_says(&effect(GOAL, &session));
    wired.heard();
    wired.say("/goal pause");
    wired.heard();
    pass(&mut wired, GRACE * 2);
    assert_eq!(nothing_said(&wired.heard()), ["dsh answered nothing to /goal"]);
}

#[test]
fn an_effect_that_comes_after_the_wait_is_told_as_the_news_it_is_and_the_note_stays_said_once() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say(GOAL);
    wired.heard();
    pass(&mut wired, GRACE * 2);
    assert_eq!(nothing_said(&wired.heard()), ["dsh answered nothing to /goal"]);
    wired.server_says(&effect(GOAL, &session));
    let told = wired.heard();
    assert!(effect_told(GOAL, &told), "{told:?}");
    assert!(nothing_said(&told).is_empty(), "{told:?}");
    pass(&mut wired, GRACE * 2);
    assert!(nothing_said(&wired.heard()).is_empty());
}

#[test]
fn each_command_is_waited_for_by_its_own_effect() {
    let (mut wired, session) = at_rest(Server::new());
    // The goal's change comes after the answer and answers the goal; the permission command that follows has no effect told, and is the one that is said.
    wired.say(GOAL);
    wired.server_says(&effect(GOAL, &session));
    wired.heard();
    wired.say(PERMISSION);
    wired.heard();
    pass(&mut wired, GRACE * 2);
    assert_eq!(nothing_said(&wired.heard()), ["dsh answered nothing to /permission"]);
}

#[test]
fn a_message_that_goes_on_from_the_command_lets_the_wait_go_unsaid() {
    let (mut wired, session) = at_rest(Server::new());
    wired.say(GOAL);
    wired.heard();
    wired.say("and then?");
    wired.server_says(&user_message(&session, "m2", "and then?"));
    wired.server_says(&turn_end(&session, "completed"));
    let mut told = wired.heard();
    pass(&mut wired, GRACE * 2);
    told.extend(wired.heard());
    assert!(nothing_said(&told).is_empty(), "the person went on, and is not told that the command was silent: {told:?}");
    // What dsh tells of the goal after that is the news it is.
    wired.server_says(&effect(GOAL, &session));
    assert!(effect_told(GOAL, &wired.heard()));
}

#[test]
fn a_message_and_a_command_that_dsh_does_not_run_itself_are_told_as_they_always_were() {
    // A message that dsh ends with no words of its own, whatever its first word looks like, says nothing of nothing.
    for words in ["hello", "/tmp/build.log has errors"] {
        let (mut wired, session) = at_rest(Server::new());
        wired.say(words);
        wired.server_says(&user_message(&session, "m2", words));
        wired.server_says(&turn_end(&session, "completed"));
        let mut told = wired.heard();
        pass(&mut wired, GRACE * 2);
        told.extend(wired.heard());
        assert_eq!(how_it_ended(&told), [chat::How::Fine], "{words}: {told:?}");
        assert!(nothing_said(&told).is_empty(), "{words}: {told:?}");
    }
    // A command that goes to the model as words is one that the model answered with nothing, and the note is said at once, before the end of the turn, as every agent's is.
    let (mut wired, session) = at_rest(Server::new());
    wired.say("/status");
    wired.server_says(&user_message(&session, "m2", "/status"));
    wired.server_says(&turn_end(&session, "completed"));
    let told = wired.heard();
    assert_eq!(nothing_said(&told), ["dsh answered nothing to /status"], "{told:?}");
    let note_at = told.iter().position(|event| matches!(event, chat::Event::Note { text, .. } if text.contains("answered nothing"))).expect("the note");
    let end_at = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("the end of the turn");
    assert!(note_at < end_at, "{told:?}");
}
