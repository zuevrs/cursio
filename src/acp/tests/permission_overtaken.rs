//! A permission that the agent went on without (`acp/engine/overtaken.rs`): the call it asks leave for is told as ended while the card of the question still stands. The frames are made by
//! hand, in the order that an agent that runs a call without waiting for the answer sends them; no real agent is run.

use super::*;

/// What the agent said, in the answer to the request with this id, as many times as it was answered.
fn answers_to(talk: &Talk, id: u64) -> Vec<Value> {
    talk.sent.iter().filter(|sent| sent["id"] == id && sent.get("method").is_none()).map(|sent| sent["result"].clone()).collect()
}

fn ends(call: &str, status: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": status})
}

/// A Thread whose agent asked leave for the calls `t1` and `t2` (the requests 40 and 41), the first of them drawn and the second waiting behind it.
fn two_that_wait() -> (Talk, u64) {
    let mut talk = thread();
    talk.update(call("t1", "Run cargo test", "execute", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let (first, ..) = ask_of(&talk.heard());
    talk.update(call("t2", "Run cargo clippy", "execute", "pending"));
    talk.hears(permission_request(41, "t2", &ALLOW_OR_NOT));
    assert_eq!(talk.engine.asks.len(), 2, "one is drawn and one waits behind it");
    (talk, first)
}

#[test]
fn a_permission_whose_call_ended_is_taken_away_and_the_agent_is_answered_as_given_up() {
    for status in ["completed", "failed"] {
        let mut talk = thread();
        talk.update(call("t1", "Run cargo test", "execute", "pending"));
        talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
        let (ask, ..) = ask_of(&talk.heard());
        assert_eq!(talk.engine.asks.len(), 1, "{status}: the card stands");
        assert!(answers_to(&talk, 40).is_empty(), "{status}: nothing is answered while it stands");

        talk.update(call("t1", "Run cargo test", "execute", "in_progress"));
        assert_eq!(talk.engine.asks.len(), 1, "{status}: a call that goes on leaves the card as it is");

        talk.update(ends("t1", status));
        assert!(talk.asks_is_empty(), "{status}: the call ended, so nothing asks leave for it any more");
        let told = talk.heard();
        // The call ran, so the window is told that the card is closed as answered (nothing said) and not as refused, which would say `Skipped` of a command that ran and hide its row.
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: true } if *id == ask)),
            "{status}: the window is told that the card is closed, as answered: {told:?}"
        );
        assert_eq!(answers_to(&talk, 40), [cancelled_outcome()], "{status}: the agent is answered once, as when the turn gives a question up");

        // The end that comes again, or an answer that comes late, finds nothing to answer twice.
        talk.update(ends("t1", status));
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        assert_eq!(answers_to(&talk, 40).len(), 1, "{status}: no second answer");
    }
}

fn cancelled_outcome() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}

#[test]
fn a_permission_stays_while_another_call_ends_or_its_own_call_only_goes_on() {
    let mut talk = thread();
    talk.update(call("t1", "Run cargo test", "execute", "pending"));
    talk.update(call("t9", "Read a file", "read", "pending"));
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    let (ask, ..) = ask_of(&talk.heard());

    talk.update(ends("t9", "completed"));
    talk.update(ends("t9", "failed"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "Run cargo test --release"}));
    talk.update(ends("t1", "in_progress"));
    talk.update(ends("t1", "pending"));
    assert_eq!(talk.engine.asks.len(), 1, "no end of another call, and no word of its own that is not an end, takes it away");
    assert!(answers_to(&talk, 40).is_empty());

    // It is the live card it was: the answer that is given to it goes to the agent.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answers_to(&talk, 40), [json!({"outcome": {"outcome": "selected", "optionId": "once"}})]);
}

#[test]
fn the_question_behind_is_asked_when_the_one_in_front_is_overtaken() {
    let (mut talk, first) = two_that_wait();
    talk.update(ends("t1", "completed"));
    let told = talk.heard();
    assert_eq!(answers_to(&talk, 40), [cancelled_outcome()]);
    assert!(answers_to(&talk, 41).is_empty(), "the one behind is not answered: it is asked now");
    assert_eq!(talk.engine.asks.len(), 1);
    let (second, ..) = ask_of(&told);
    assert_ne!(second, first, "the window is told of the next question as a card of its own: {told:?}");

    talk.says(chat::Input::Answer { ask: second, choice: Some(1) });
    assert_eq!(answers_to(&talk, 41), [json!({"outcome": {"outcome": "selected", "optionId": "always"}})]);
    assert!(talk.asks_is_empty());
}

#[test]
fn a_question_that_waits_behind_is_taken_away_without_touching_the_one_in_front() {
    let (mut talk, first) = two_that_wait();
    talk.update(ends("t2", "failed"));
    assert_eq!(answers_to(&talk, 41), [cancelled_outcome()]);
    assert!(answers_to(&talk, 40).is_empty(), "the one in front is still asked");
    assert_eq!(talk.engine.asks.len(), 1);

    talk.says(chat::Input::Answer { ask: first, choice: Some(2) });
    assert_eq!(answers_to(&talk, 40), [json!({"outcome": {"outcome": "selected", "optionId": "no"}})]);
    assert!(talk.asks_is_empty());
}

/// The permission that Claude Code's adapter sends for `ExitPlanMode`: the plan is in the call, and two offers.
fn plan_request(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {
            "toolCallId": "toolu_plan", "title": "Approve Plan", "kind": "switch_mode", "status": "pending",
            "rawInput": {"plan": "1. Read the parser\n2. Split it in two"},
        },
        "options": [
            {"optionId": "default", "name": "Yes, and manually approve edits", "kind": "allow_once"},
            {"optionId": "plan", "name": "No, keep planning", "kind": "reject_once"},
        ],
    }})
}

#[test]
fn a_plan_whose_call_failed_while_its_card_stood_is_not_closed_as_approved() {
    for (status, left_planning) in [("completed", true), ("failed", false)] {
        let mut talk = thread();
        talk.hears(plan_request(50));
        let (ask, ..) = ask_of(&talk.heard());
        talk.update(ends("toolu_plan", status));
        let told = talk.heard();
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok } if *id == ask && *ok == left_planning)),
            "{status}: the card of a plan says that the agent left planning only where its call completed: {told:?}"
        );
    }
}
