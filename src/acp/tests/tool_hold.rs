//! A question of the tool `ask_user_question` that outlives the hold of the door (build90 q1 and q2). dsh gives a call up after 60 s whatever the
//! person is doing, so the door ends a call at its HOLD with a result that says "not answered yet, call again", and the question stays on the screen
//! as the same card. Here the whole way is walked, as `tool_ask` walks the first one: a real door with a hold that a test can wait for, a client
//! that speaks to it, and the engine on the thread of the test. What is pinned: the card stays, the call that comes again attaches to it (no second
//! card), an answer that comes while no call waits is kept, a call that asks something else closes the held question, and the endings (the turn, a
//! Stop, the door, three minutes). The client that cancels a call on ANOTHER connection is `tool_cancel`.

use super::tool_ask::{Thread, colour, the_ask, thread};
use super::*;
use std::thread::JoinHandle;
use std::time::Duration as Wait;

/// The hold that these Threads' doors are given: short enough to wait for, long enough that the first call surely begins before it ends.
pub(super) const HOLD: Wait = Wait::from_millis(300);

/// A Thread of dsh at work, whose door ends a call that waits at `hold`. The guard keeps the lowered hold while the test runs.
pub(super) fn held_thread_for(hold: Wait) -> (Thread, impl Drop) {
    let lowered = crate::mcp_http::lowered_for_this_test(hold);
    let mut thread = thread();
    thread.at_work();
    (thread, lowered)
}

pub(super) fn held_thread() -> (Thread, impl Drop) {
    held_thread_for(HOLD)
}

/// The hold of the tests that cancel a call after the hold: long enough that the notice, which is a few milliseconds, comes long before the
/// second hold, and the door's look at its calls (a tenth of a second) comes between.
pub(super) const LONG_HOLD: Wait = Wait::from_millis(1500);

/// How long the engine keeps a question that no call attached to, and an answer that no call came for: three minutes, as the task says.
const THREE_MINUTES: Wait = Wait::from_secs(180);

/// What a call that the hold ended is told: the result of the task, as JSON.
pub(super) fn pending() -> Value {
    serde_json::from_str(crate::mcp::ask::PENDING).expect("JSON")
}

/// Gives the engine what the door sends until the call has its answer.
pub(super) fn until_answered(thread: &mut Thread, call: JoinHandle<(u16, String)>) -> (bool, Value) {
    let began = std::time::Instant::now();
    while !call.is_finished() {
        assert!(began.elapsed() < crate::testkit::slack_for(Wait::from_secs(10)), "the call was not answered");
        if let Ok(event) = thread.events.recv_timeout(Wait::from_millis(50)) {
            thread.talk.ev(event);
        }
    }
    Thread::result_of(call)
}

/// A question asked and left to the hold: the call was told that the person has not answered, and the card is still asked. Its id is given back.
pub(super) fn held(thread: &mut Thread) -> u64 {
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    let (failed, said) = until_answered(thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, pending());
    thread.talk.heard();
    ask
}

/// What the person is told of a card that was taken away.
pub(super) fn card_went(told: &[chat::Event], ask: u64) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Answered { id, label: None, ok: false } if *id == ask))
}

pub(super) fn no_card(told: &[chat::Event]) -> bool {
    told.iter().all(|event| !matches!(event, chat::Event::Ask { .. }))
}

#[test]
fn a_question_that_the_person_has_not_answered_when_the_hold_ends_is_a_pending_result_and_the_card_stays_as_it_was() {
    let (mut thread, _hold) = held_thread();
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    let screen = thread.talk.screen.clone();
    let (failed, said) = until_answered(&mut thread, call);
    // A result and not an error, with the words of the task: the agent is to call again, and ask nothing else.
    assert!(!failed, "{said}");
    assert_eq!(said, pending());
    assert_eq!(said["pending"], true);
    assert_eq!(said["call_again"], true);
    // The card is the one that was drawn: the engine drew nothing, told the window nothing, and the question is asked still.
    assert_eq!(thread.talk.screen, screen, "the card on the screen is the one that was asked");
    let told = thread.talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Answered { .. } | chat::Event::Ask { .. })), "{told:?}");
    assert_eq!(thread.talk.engine.asks.len(), 1);
    // The person can answer it still, and nothing of the hold went to the agent as a line of its own.
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(thread.talk.heard().iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)));
    assert!(thread.talk.sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{:?}", thread.talk.sent);
}

#[test]
fn the_same_question_asked_again_is_the_card_that_waits_for_another_hold_and_not_a_second_card() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    let screen = thread.talk.screen.clone();
    // The agent calls again, as the result asked it to. It words the header and one note otherwise: the person reads the same question.
    let again = json!({"questions": [{
        "id": "colour", "header": "Colour, once more", "question": "Which colour should the button be?",
        "options": [{"label": "Green"}, {"label": "Red", "description": "louder than ever"}]
    }]});
    let call = thread.calls(again.clone());
    let told = thread.takes();
    assert!(no_card(&told), "no second card: {told:?}");
    assert_eq!(thread.talk.engine.asks.len(), 1);
    assert_eq!(thread.talk.screen, screen, "the card is not drawn again");
    // It waits another hold, and ends with the same result when the person is still thinking: the card stays through the second hop too.
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, pending());
    assert_eq!(thread.talk.screen, screen, "the card is the same after the second hop");
    assert_eq!(thread.talk.engine.asks.len(), 1);
    // And the third call is given the answer that the person gives it, in the words of the labels that the question was asked with.
    let call = thread.calls(again);
    let told = thread.takes();
    assert!(no_card(&told), "{told:?}");
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
    assert!(thread.talk.engine.asks.is_empty());
}

#[test]
fn an_answer_that_comes_while_no_call_waits_is_kept_and_the_call_that_comes_is_given_it_at_once() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: true, .. } if *id == ask)), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty(), "the person answered: the card is gone");
    // Nothing is said of an answer that was not read: the agent was asked to come back and may yet.
    assert!(!thread.talk.plain().contains("not read"), "{}", thread.talk.plain());
    // The call comes back with the same arguments and is given the answer at once, with no card of its own.
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(no_card(&told), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
    // It is given once: a further call is a new question.
    let call = thread.calls(colour());
    let (second, ..) = the_ask(&thread.takes());
    assert_ne!(second, ask);
    thread.talk.says(chat::Input::Answer { ask: second, choice: None });
    let (_, said) = until_answered(&mut thread, call);
    assert_eq!(said, json!({"answers": [], "skipped": true}));
}

#[test]
fn a_person_who_goes_by_a_held_question_is_a_skip_for_the_call_that_comes_and_not_an_error() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: None });
    let call = thread.calls(colour());
    thread.takes();
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [], "skipped": true}));
}

#[test]
fn a_call_that_asks_something_else_is_a_new_question_and_the_held_one_is_closed_as_not_answered() {
    let (mut thread, _hold) = held_thread();
    let first = held(&mut thread);
    let other = json!({"questions": [{"id": "size", "question": "How big?", "options": [{"label": "Small"}, {"label": "Large"}]}]});
    let call = thread.calls(other);
    let told = thread.takes();
    assert!(card_went(&told, first), "the held question is given up: {told:?}");
    let (second, _, offers) = the_ask(&told);
    assert_ne!(second, first);
    assert_eq!(offers, ["Small", "Large"]);
    assert_eq!(thread.talk.engine.asks.len(), 1);
    assert!(thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
    thread.talk.says(chat::Input::Answer { ask: second, choice: Some(1) });
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Large"]}]}));
}

#[test]
fn an_answer_that_nobody_came_for_is_dropped_when_the_agent_asks_something_else_and_the_person_is_told_once() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread.talk.heard();
    let other = json!({"questions": [{"id": "size", "question": "How big?", "options": [{"label": "Small"}, {"label": "Large"}]}]});
    let call = thread.calls(other);
    let told = thread.takes();
    let (second, ..) = the_ask(&told);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("your answer was not read"))), "{told:?}");
    assert_eq!(thread.talk.plain().matches("your answer was not read").count(), 1, "{}", thread.talk.plain());
    // The dropped answer is not given to a later call of the first question: that is a question of its own now.
    thread.talk.says(chat::Input::Answer { ask: second, choice: Some(0) });
    until_answered(&mut thread, call);
    let call = thread.calls(colour());
    let (third, ..) = the_ask(&thread.takes());
    assert_ne!(third, ask);
    thread.talk.says(chat::Input::Answer { ask: third, choice: Some(1) });
    let (_, said) = until_answered(&mut thread, call);
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
}

#[test]
fn the_end_of_the_turn_takes_a_held_question_away_and_a_call_that_comes_after_it_is_a_new_question() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    prompt_ends(&mut thread.talk);
    let told = thread.talk.heard();
    assert!(card_went(&told, ask), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty());
    // The card's give-up is the tool's own and never a line to the agent.
    assert!(thread.talk.sent.iter().all(|line| !line.to_string().contains("cursio-ask")), "{:?}", thread.talk.sent);
    thread.talk.says(chat::Input::Say { text: "and again".into(), files: Vec::new() });
    thread.talk.heard();
    let call = thread.calls(colour());
    let told = thread.takes();
    let (again, ..) = the_ask(&told);
    assert_ne!(again, ask, "nothing is held for a turn that is over");
    thread.talk.says(chat::Input::Answer { ask: again, choice: Some(0) });
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
}

#[test]
fn an_answer_that_nobody_read_when_the_turn_ends_is_said_once_to_the_person_who_gave_it() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread.talk.heard();
    prompt_ends(&mut thread.talk);
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("your answer was not read"))), "{told:?}");
    assert_eq!(thread.talk.plain().matches("your answer was not read").count(), 1, "{}", thread.talk.plain());
}

#[test]
fn a_stop_takes_a_held_question_away_and_says_nothing_of_an_answer_that_the_person_gave_before_it() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Cancel);
    let told = thread.talk.heard();
    assert!(card_went(&told, ask), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty());
    assert_eq!(thread.talk.sent_methods().last().map(String::as_str), Some("session/cancel"));
    // A person who answered and then stopped is not told that the answer was not read: the Stop was theirs.
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread.talk.says(chat::Input::Cancel);
    let told = thread.talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { text, .. } if text.contains("not read"))), "{told:?}");
    assert!(!thread.talk.plain().contains("not read"), "{}", thread.talk.plain());
    // And nothing is left for a call that comes: it is for a turn that was stopped.
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(no_card(&told), "{told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert!(said.as_str().unwrap_or_default().contains("cancelled"), "{said}");
}

#[test]
fn the_end_of_the_agent_takes_a_held_question_away_with_the_words_that_a_card_that_is_taken_away_has() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.ev(Ev::Gone(Some(1)));
    let told = thread.talk.heard();
    assert!(card_went(&told, ask), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty());
    assert!(thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
}

#[test]
fn a_held_question_that_no_call_came_to_in_three_minutes_is_given_up_and_not_before() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.later(THREE_MINUTES - Wait::from_secs(10));
    thread.talk.ev(Ev::Tick);
    assert_eq!(thread.talk.engine.asks.len(), 1, "ten seconds short of three minutes");
    assert!(!card_went(&thread.talk.heard(), ask));
    thread.talk.later(Wait::from_secs(11));
    thread.talk.ev(Ev::Tick);
    let told = thread.talk.heard();
    assert!(card_went(&told, ask), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty());
    assert!(thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
}

#[test]
fn an_answer_that_no_call_came_for_in_three_minutes_is_dropped_and_said() {
    let (mut thread, _hold) = held_thread();
    let ask = held(&mut thread);
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    thread.talk.heard();
    thread.talk.later(THREE_MINUTES + Wait::from_secs(1));
    thread.talk.ev(Ev::Tick);
    let told = thread.talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("your answer was not read"))), "{told:?}");
    // A call that comes after it is a question of its own.
    let call = thread.calls(colour());
    let (again, ..) = the_ask(&thread.takes());
    assert_ne!(again, ask);
    thread.talk.says(chat::Input::Answer { ask: again, choice: Some(1) });
    let (_, said) = until_answered(&mut thread, call);
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
}
