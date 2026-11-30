//! The answers that the person gave to held questions of `ask_user_question` while no call waited (`tool_hold`) are each kept for three minutes from when the person gave it. An answer that has waited that
//! long is dropped and said, once, and the answers that came later are kept as they were: the agent that comes back for them is given them still. Two answers are kept at once when two questions are held at
//! once, for a call that asks something else ends what is held for the agent that did not come back (`door_call`), so the two are asked together, as an agent that makes two calls at once does.

use super::tool_ask::{Thread, colour, the_ask};
use super::tool_hold::{LONG_HOLD, held_thread_for, no_card, pending, until_answered};
use super::*;
use std::time::Instant;

/// The second question.
fn size() -> Value {
    json!({"questions": [{"id": "size", "question": "How big?", "options": [{"label": "Small"}, {"label": "Large"}]}]})
}

/// Gives the engine what the door sends until `count` questions wait for the person.
fn until_asked(thread: &mut Thread, count: usize) {
    let began = Instant::now();
    while thread.talk.engine.asks.len() < count {
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the questions were not asked");
        if let Ok(event) = thread.events.recv_timeout(crate::testkit::slack_for(Duration::from_millis(50))) {
            thread.talk.ev(event);
        }
    }
}

fn not_read(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Note { text, .. } if text.starts_with("your answer was not read"))).count()
}

#[test]
fn an_answer_that_waited_three_minutes_is_dropped_and_the_one_given_later_is_kept_for_the_agent() {
    let (mut thread, _hold) = held_thread_for(LONG_HOLD);
    // Two calls at once, each with its own card: the colour is the one that the person sees, and the size waits behind it.
    let first = thread.calls(colour());
    until_asked(&mut thread, 1);
    let (colour_ask, ..) = the_ask(&thread.talk.heard());
    let second = thread.calls(size());
    until_asked(&mut thread, 2);
    thread.talk.heard();
    // The hold of the door ends both calls with the result that says to call again, and both questions are held.
    for call in [first, second] {
        let (failed, said) = until_answered(&mut thread, call);
        assert!(!failed, "{said}");
        assert_eq!(said, pending());
    }
    assert_eq!(thread.talk.engine.asks.len(), 2, "neither card is taken away by the hold");
    thread.talk.heard();
    // The person answers the colour, and the size a hundred and seventy seconds later: both are kept, the second less than three minutes after the first.
    thread.talk.says(chat::Input::Answer { ask: colour_ask, choice: Some(0) });
    let (size_ask, ..) = the_ask(&thread.talk.heard());
    thread.talk.later(Duration::from_secs(170));
    thread.talk.says(chat::Input::Answer { ask: size_ask, choice: Some(0) });
    assert!(thread.talk.engine.asks.is_empty(), "both are answered");
    thread.talk.heard();
    // Eleven seconds on, the colour has waited more than three minutes and the size eleven seconds: the colour is dropped, and the person is told of it once.
    thread.talk.later(Duration::from_secs(11));
    thread.talk.ev(Ev::Tick);
    let told = thread.talk.heard();
    assert_eq!(not_read(&told), 1, "{told:?}");
    assert_eq!(thread.talk.plain().matches("your answer was not read").count(), 1, "{}", thread.talk.plain());
    // The agent that comes back for the size is given the answer at once, with no card of its own: it was given eleven seconds ago and nobody read it yet.
    let call = thread.calls(size());
    let told = thread.takes();
    assert!(no_card(&told), "the answer that was kept is not taken away with the older one: {told:?}");
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Small"]}]}));
    // The one that was dropped is not given to a call of the colour: that is a question of its own now.
    let call = thread.calls(colour());
    let (again, ..) = the_ask(&thread.takes());
    assert_ne!(again, colour_ask);
    thread.talk.says(chat::Input::Answer { ask: again, choice: Some(1) });
    let (_, said) = until_answered(&mut thread, call);
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
}

#[test]
fn the_answers_that_are_all_over_three_minutes_old_are_dropped_together_and_the_person_is_told_once() {
    let (mut thread, _hold) = held_thread_for(LONG_HOLD);
    let first = thread.calls(colour());
    until_asked(&mut thread, 1);
    let (colour_ask, ..) = the_ask(&thread.talk.heard());
    let second = thread.calls(size());
    until_asked(&mut thread, 2);
    thread.talk.heard();
    for call in [first, second] {
        until_answered(&mut thread, call);
    }
    thread.talk.heard();
    thread.talk.says(chat::Input::Answer { ask: colour_ask, choice: Some(0) });
    let (size_ask, ..) = the_ask(&thread.talk.heard());
    thread.talk.says(chat::Input::Answer { ask: size_ask, choice: Some(1) });
    thread.talk.heard();
    thread.talk.later(Duration::from_secs(181));
    thread.talk.ev(Ev::Tick);
    let told = thread.talk.heard();
    assert_eq!(not_read(&told), 1, "{told:?}");
    // Nothing is left for either call, and nothing more is said of them.
    let call = thread.calls(size());
    let (asked, ..) = the_ask(&thread.takes());
    thread.talk.says(chat::Input::Answer { ask: asked, choice: Some(0) });
    let (_, said) = until_answered(&mut thread, call);
    assert_eq!(said, json!({"answers": [{"id": "size", "selected": ["Small"]}]}));
    thread.talk.ev(Ev::Tick);
    assert_eq!(not_read(&thread.talk.heard()), 0);
}
