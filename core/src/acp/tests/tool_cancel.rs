//! A client that gives a call up on ANOTHER connection (build90 q2). dsh cancels a call that has run past its 60 seconds with
//! `notifications/cancelled` on a connection of its own and does not close the one that the call waits on, so the door takes the call back at the
//! notice, and the engine decides what becomes of the card: a question that was never held loses its card with its call, as it always did, and a
//! question that was held (the agent was asked to call again) keeps it, for the call that the agent makes next.

use super::tool_ask::{Thread, colour, the_ask, thread};
use super::tool_hold::{LONG_HOLD, card_went, held, held_thread_for, no_card, until_answered};
use super::tools_door::knock;
use super::*;
use std::time::Duration as Wait;

/// A notice of the client that it gives a call up, as dsh sends it: on a connection of its own, naming the call by its number.
fn cancels(thread: &Thread, request_id: Value) -> u16 {
    let notice = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": request_id, "reason": "timeout"}});
    knock(&thread.url, Some(&thread.key), &notice).0
}

#[test]
fn a_client_that_cancels_a_call_on_another_connection_takes_it_back_at_once_and_the_card_goes() {
    // A question that was never held: its card goes with its call, as it did before there was a hold.
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    // dsh's notice: a request with no answer, on its own connection, naming the call by its number (the number it put in the call).
    assert_eq!(cancels(&thread, json!(9)), 202);
    let told = thread.takes();
    assert!(card_went(&told, ask), "{told:?}");
    assert!(thread.talk.engine.asks.is_empty());
    assert!(thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
    // The call itself is over: nothing waits at the door, and the person is not asked a question that nobody waits for.
    call.join().expect("the call ends");
}

#[test]
fn a_notice_that_names_no_call_that_is_working_is_ignored_whatever_it_looks_like() {
    let mut thread = thread();
    thread.at_work();
    let call = thread.calls(colour());
    let (ask, ..) = the_ask(&thread.takes());
    // Another number, the number as a word (the call's number is a number: the two are not the same), nothing, a list, an object: ignored.
    for wrong in [json!(10), json!("9"), json!(null), json!([9]), json!({"id": 9}), json!(9.5)] {
        assert_eq!(cancels(&thread, wrong.clone()), 202, "{wrong}");
    }
    let no_id = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"reason": "timeout"}});
    assert_eq!(knock(&thread.url, Some(&thread.key), &no_id).0, 202);
    let no_params = json!({"jsonrpc": "2.0", "method": "notifications/cancelled"});
    assert_eq!(knock(&thread.url, Some(&thread.key), &no_params).0, 202);
    // The door looks at its calls every tenth of a second: give it a few before saying that nothing happened.
    assert!(thread.events.recv_timeout(Wait::from_millis(250)).is_err(), "the engine was told that a call was taken back");
    assert_eq!(thread.talk.engine.asks.len(), 1, "the card is asked still");
    thread.talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Red"]}]}));
}

#[test]
fn a_notice_that_names_a_call_of_the_held_question_ends_that_call_and_the_question_stays_for_the_call_that_comes() {
    let (mut thread, _hold) = held_thread_for(LONG_HOLD);
    let ask = held(&mut thread);
    let screen = thread.talk.screen.clone();
    // The agent calls again, and the client gives that call up on another connection before the hold: the call is over, the question is not.
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(no_card(&told), "{told:?}");
    assert_eq!(cancels(&thread, json!(9)), 202);
    until_answered(&mut thread, call);
    assert_eq!(thread.talk.engine.asks.len(), 1, "the card stays: only the call is over");
    assert_eq!(thread.talk.screen, screen, "and it is the card that was drawn");
    let told = thread.talk.heard();
    assert!(!card_went(&told, ask), "{told:?}");
    assert!(!thread.talk.plain().contains("the agent stopped waiting"), "{}", thread.talk.plain());
    // The call that the agent makes next takes it up, and is given the answer.
    let call = thread.calls(colour());
    let told = thread.takes();
    assert!(no_card(&told), "{told:?}");
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let (failed, said) = until_answered(&mut thread, call);
    assert!(!failed, "{said}");
    assert_eq!(said, json!({"answers": [{"id": "colour", "selected": ["Green"]}]}));
}

#[test]
fn a_call_that_is_taken_back_again_and_again_does_not_leave_a_second_card_or_a_call_behind() {
    let (mut thread, _hold) = held_thread_for(LONG_HOLD);
    let ask = held(&mut thread);
    for _ in 0..3 {
        let call = thread.calls(colour());
        let told = thread.takes();
        assert!(no_card(&told), "{told:?}");
        assert_eq!(cancels(&thread, json!(9)), 202);
        until_answered(&mut thread, call);
        assert_eq!(thread.talk.engine.asks.len(), 1);
    }
    thread.talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert!(thread.talk.engine.asks.is_empty());
}
