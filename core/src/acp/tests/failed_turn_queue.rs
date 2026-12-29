//! A turn that fails with messages waiting behind it (`build140_switch_text_and_agent_faults` t5, b854). The messages are the person's and are never
//! dropped silently. They used to go one after the other into the session that had just failed, and to fail there too (a card for each, and the
//! words of each spent); now they wait, the Thread says so once, in a line of its own, and the ways out of a queue that a person already has are
//! what they are: Send now sends the one they pressed and the rest follow, Take it back gives the words to the field, and a new message sets the
//! whole queue going again, in the order it was said.

use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;

/// A Thread, up and ready, with no setting for sending a failed turn again: a failure ends the turn at once.
fn thread() -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// The agent fails the request that is at work.
fn fail(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Something broke inside the agent"}}));
}

/// The agent ends the request that is at work well.
fn finish(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

fn dones(told: &[chat::Event]) -> Vec<chat::How> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

/// The quiet notes that were told: the text of each one that is no failure.
fn notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A Thread whose first turn went to the agent, with two messages said behind it, and the first turn failed. What was told since is returned too.
fn failed_with_two_waiting() -> (Talk, Vec<chat::Event>) {
    let mut talk = thread();
    say(&mut talk, "first");
    say(&mut talk, "second");
    say(&mut talk, "third");
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first"], "the others wait behind the first turn");
    assert_eq!(talk.engine.queued_words(), ["second", "third"]);
    fail(&mut talk);
    let told = talk.heard();
    (talk, told)
}

const TWO_WAIT: &str = "2 messages are waiting. Send them now or take them back.";

#[test]
fn a_turn_that_fails_leaves_the_messages_that_waited_waiting_and_the_thread_says_so_once() {
    let (mut talk, told) = failed_with_two_waiting();
    assert_eq!(dones(&told), [chat::How::Failed], "{told:?}");
    assert_eq!(notes(&told), [TWO_WAIT], "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "nothing went into the session that just failed: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["second", "third"], "both are still there, in their order");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Started | chat::Event::QueueDropped { .. } | chat::Event::Unqueued { .. })), "{told:?}");
    // They are not sent by themselves later either, nor is the line said again.
    talk.later(Duration::from_secs(600));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["first"]);
    assert!(notes(&talk.heard()).is_empty());
}

#[test]
fn one_message_that_waited_is_told_in_the_singular() {
    let mut talk = thread();
    say(&mut talk, "first");
    say(&mut talk, "second");
    talk.heard();
    fail(&mut talk);
    assert_eq!(notes(&talk.heard()), ["1 message is waiting. Send it now or take it back."]);
    assert_eq!(talk.engine.queued_words(), ["second"]);
}

#[test]
fn a_turn_that_fails_with_nothing_waiting_says_nothing_more_than_it_did() {
    let mut talk = thread();
    say(&mut talk, "first");
    talk.heard();
    fail(&mut talk);
    let told = talk.heard();
    assert_eq!(dones(&told), [chat::How::Failed]);
    assert!(notes(&told).is_empty(), "{told:?}");
    assert!(talk.engine.is_at_rest());
}

#[test]
fn send_now_on_a_waiting_message_sends_it_and_the_rest_follow_in_their_order() {
    let (mut talk, _) = failed_with_two_waiting();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the one that was pressed goes");
    assert_eq!(talk.engine.queued_words(), ["third"]);
    // It goes well, and the queue is not paused any more: the one that is left goes after it.
    finish(&mut talk);
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first", "second", "third"]);
    assert!(talk.engine.queued_words().is_empty());
}

#[test]
fn send_now_on_the_second_message_sends_that_one_first_and_the_first_stays_waiting() {
    let (mut talk, _) = failed_with_two_waiting();
    talk.says(chat::Input::SendNow { at: 1, text: "third".into() });
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first", "third"]);
    assert_eq!(talk.engine.queued_words(), ["second"]);
}

#[test]
fn taking_a_waiting_message_back_gives_it_up_to_the_field_and_the_rest_keep_waiting_until_the_last_is_gone() {
    let (mut talk, _) = failed_with_two_waiting();
    talk.says(chat::Input::Unqueue { at: 0, text: "second".into() });
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Unqueued { at: 0 })), "the window is told which one: {told:?}");
    assert_eq!(talk.engine.queued_words(), ["third"]);
    assert_eq!(prompts_sent(&talk), ["first"], "taking one back sends no other");
    talk.says(chat::Input::Unqueue { at: 0, text: "third".into() });
    talk.heard();
    assert!(talk.engine.queued_words().is_empty());
    // Nothing waits any more, and a message said now is begun at once, as in any Thread that is at rest.
    say(&mut talk, "fourth");
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["first", "fourth"]);
}

#[test]
fn a_new_message_sets_the_whole_queue_going_and_goes_behind_what_was_said_before_it() {
    let (mut talk, _) = failed_with_two_waiting();
    say(&mut talk, "fourth");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { queued: true, .. })), "it is shown waiting behind the others: {told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the oldest goes");
    for next in ["third", "fourth"] {
        finish(&mut talk);
        talk.heard();
        assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some(next));
    }
    assert!(talk.engine.queued_words().is_empty(), "nothing was lost on the way");
}

#[test]
fn a_turn_that_ends_well_still_goes_on_to_the_next_message_as_it_did() {
    let mut talk = thread();
    say(&mut talk, "first");
    say(&mut talk, "second");
    talk.heard();
    finish(&mut talk);
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn a_stop_still_gives_the_waiting_messages_back_to_the_field_and_nothing_is_paused() {
    let mut talk = thread();
    say(&mut talk, "first");
    say(&mut talk, "second");
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts == &["second".to_string()])), "{told:?}");
    assert!(talk.engine.queued_words().is_empty());
    assert!(notes(&told).iter().all(|note| !note.contains("waiting")), "{told:?}");
}

#[test]
fn a_failure_that_the_other_tries_gave_up_on_pauses_the_queue_too_and_a_wait_that_is_still_going_does_not() {
    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    talk.heard();
    say(&mut talk, "first");
    say(&mut talk, "second");
    talk.heard();
    // The service is overloaded: the turn waits to be sent again, and what waits behind it is not told to be waiting for the person.
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    let told = talk.heard();
    assert!(notes(&told).is_empty(), "the turn is not over: {told:?}");
    assert_eq!(talk.engine.queued_words(), ["second"]);
    // The agent is signed out: that failure is never sent again, the turn ends, and the message that waited waits for the person.
    // The first wait is over whatever the Thread's session moved it to: 8 s and a fifth of it, to whole seconds.
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "claude is not signed in: use /login"}}));
    let told = talk.heard();
    assert_eq!(dones(&told), [chat::How::Failed], "{told:?}");
    assert_eq!(notes(&told), ["1 message is waiting. Send it now or take it back."], "{told:?}");
    assert_eq!(prompts_sent(&talk).len(), 2, "first, and first again: not second: {:?}", talk.sent_methods());
}

#[test]
fn a_rate_limit_that_no_account_mends_holds_what_waits_for_the_person() {
    // The limit that a rotation mends is the one failure whose follow-ups go on, on the account that was chosen: `account_restart` pins that
    // (`a_follow_up_that_waited_for_a_turn_that_hit_the_limit_runs_on_the_account_the_rotation_chose`). With one account only there is nothing to
    // rotate to, and the next message would meet the same limit: it waits as after any failure. The folder of accounts is the test's own, and the
    // program is one that no vendor card knows (the engine takes it for Claude's by its name, and nothing of this machine is read).
    let scratch = Scratch::new("failed-queue-limit");
    let base = scratch.create().join("accounts");
    accounts::add_in(&base, Product::Claude, "alpha", 1_760_000_000).unwrap();
    accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/fake_claude_acp".into()], ..chatty() });
    talk.engine.watch_account(base.clone(), Product::Claude, Some(accounts::profile_dir_in(&base, Product::Claude, "alpha")));
    talk.up();
    talk.heard();
    say(&mut talk, "first");
    say(&mut talk, "second");
    talk.heard();
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "rate_limit_error: 5-hour limit reached"}}));
    let told = talk.heard();
    assert_eq!(dones(&told), [chat::How::Failed], "{told:?}");
    assert_eq!(notes(&told), ["1 message is waiting. Send it now or take it back."], "{told:?}");
    assert_eq!(prompts_sent(&talk), ["first"], "{:?}", talk.sent_methods());
    assert_eq!(talk.restarts, 0, "no account to begin the agent again on");
    assert_eq!(talk.engine.queued_words(), ["second"]);
}
