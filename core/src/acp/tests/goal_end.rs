//! omp's goal that goes on between turns (b153). What the agent begins while the goal goes on is told as work (`Engine::at_work`, pinned by
//! `hostile`), with no `Started` before it, and the end of a turn is what takes `Working` away: a goal that ends has no turn to end. So the
//! end of the goal takes it away. A stand-in agent is a list of messages, never a real one.

use super::*;

/// A Thread whose first turn (the request with the id 3) has just ended, and what a window made of what it was told.
fn after_a_turn() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let mut log = chat::ChatLog::default();
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none());
    (talk, log)
}

/// What a window keeps of what it was told since it last looked.
fn thread_of(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

fn goal(status: &str) -> Value {
    json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": status}})
}

#[test]
fn a_goal_that_ends_takes_away_the_work_that_was_told_between_turns_and_the_thread_offers_send_again() {
    for (how, ended) in [
        ("done", goal("completed")),
        ("stopped", goal("stopped")),
        ("failed", goal("failed")),
        ("paused", goal("paused")),
        // A goal that omp dropped: the bridge words it as none (`parse_goal`), and that is what the engine is given.
        ("cleared", json!({"sessionUpdate": "goal_updated", "goal": null})),
    ] {
        let (mut talk, mut log) = after_a_turn();
        talk.update(goal("active"));
        talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_some(), "{how}: a goal that goes on is work");

        talk.update(ended);
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_none(), "{how}: nothing is at work, and the Thread would offer a Stop that has no turn to stop");
    }
}

#[test]
fn a_goal_that_omp_stopped_for_what_it_spent_waits_as_a_paused_one_does_and_takes_away_the_work_that_was_told_between_turns() {
    let (mut talk, mut log) = after_a_turn();
    talk.update(goal("active"));
    talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_some(), "a goal that goes on is work");

    talk.update(goal("budget-limited"));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none(), "a goal that has used its budget waits for the person: nothing is at work, and the Thread would offer a Stop that has no turn to stop");
    assert_eq!(talk.told.last().unwrap().state, Some(AgentState::Waiting), "and the rail says that it waits, as it does for a paused one");
}

#[test]
fn a_goal_that_goes_on_or_is_changed_and_goes_on_leaves_the_work_alone() {
    let (mut talk, mut log) = after_a_turn();
    talk.update(goal("active"));
    talk.update(call("g-tool", "Working on the goal", "other", "in_progress"));
    thread_of(&mut talk, &mut log);
    // Told again, with what it has used: it goes on.
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active", "tokensUsed": 120}}));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_some(), "a goal that goes on is work");
}

#[test]
fn a_goal_that_ends_in_a_turn_does_not_take_away_the_work_of_the_turn() {
    let (mut talk, mut log) = after_a_turn();
    talk.update(goal("active"));
    thread_of(&mut talk, &mut log);
    // The person says something: a turn is open, and its end is what takes its work away.
    talk.says(chat::Input::Say { text: "and then?".into(), files: vec![] });
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_some(), "a turn is at work");
    for status in ["paused", "completed"] {
        talk.update(goal(status));
        thread_of(&mut talk, &mut log);
        assert!(log.working.is_some(), "{status}: the goal ended in the turn, and the turn is still at work");
    }
    talk.hears(json!({"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}));
    thread_of(&mut talk, &mut log);
    assert!(log.working.is_none(), "the end of the turn takes it away");
}

#[test]
fn what_a_window_is_told_as_work_with_no_turn_begun_ends_with_the_goal_and_what_a_turn_began_does_not() {
    use chat::{Event, Goal};
    let paused = || Event::Goal { goal: Some(Goal { status: "paused".into(), ..Goal::default() }) };
    // As the engine tells it at idle: `Working` and no `Started`.
    let mut log = chat::ChatLog::default();
    log.apply(Event::Working { doing: Some("a tool".into()), secs: 0 });
    log.apply(Event::Working { doing: Some("another".into()), secs: 1 });
    assert!(log.working.is_some());
    log.apply(paused());
    assert!(log.working.is_none());
    // As it tells a turn: `Started`, and `Working` after it.
    let mut log = chat::ChatLog::default();
    log.apply(Event::Started);
    log.apply(Event::Working { doing: Some("a tool".into()), secs: 0 });
    log.apply(paused());
    assert!(log.working.is_some(), "the turn is still at work");
    log.apply(Event::Done { how: chat::How::Fine, words: String::new(), secs: 1 });
    assert!(log.working.is_none());
    // A goal that is none, or goes on, is no end: the work that a turn began is not the goal's, and the goal's is its own.
    let mut log = chat::ChatLog::default();
    log.apply(Event::Working { doing: None, secs: 0 });
    log.apply(Event::Goal { goal: Some(Goal { status: "active".into(), ..Goal::default() }) });
    assert!(log.working.is_some());
    log.apply(Event::Goal { goal: None });
    assert!(log.working.is_none());
}
