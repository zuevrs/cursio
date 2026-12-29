//! The message that a person puts together while a conversation is on: what they say, type and paste is one text, sent once by them and by nothing else. Run with no devices and a
//! clock that only moves when the test says, and then with each of the three agents' turns around it.

use super::super::*;
use super::fixtures::*;
use crate::speech::Heard;

fn edited(text: &str, caret: usize) -> Input {
    Input::Edited { text: text.into(), caret, composing: false }
}

/// The field holds `text` and the caret is at its end.
fn typed(text: &str) -> Input {
    edited(text, text.len())
}

fn marked(text: &str, caret: usize) -> Input {
    Input::Edited { text: text.into(), caret, composing: true }
}

fn message(b: &Bench, ms: u64) -> String {
    b.snap(ms).message.expect("a message is put together")
}

/// What the effects hand to the Thread.
fn sends(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Submit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn turn_in(effects: &[Effect]) -> TurnId {
    match effects {
        [Effect::Submit { turn, .. }] => *turn,
        other => panic!("the message was not handed over: {other:?}"),
    }
}

// Beginning to write.

#[test]
fn a_phrase_in_its_grace_period_becomes_a_message_that_waits_for_the_person() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::HandsFree(true));
    b.at(10, Input::Listen);
    let id = b.id();
    b.at(300, words(id, "fix this"));
    b.at(1600, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    b.at(1700, said(id, "Fix this."));
    // MENDED TO THE NEW FACT: the final that the recognizer says by itself in the grace period has a recognizer begun after it (`goes_on`), and it is that one that is let go of when the person asks
    // to write.
    let id = b.id();
    // The grace period is going when the person asks to write in it.
    assert_eq!(b.at(2000, Input::Edit), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(message(&b, 2000), "Fix this.");
    // The time that the grace period had goes by many times over: nothing is sent.
    assert!(b.at(5000, Input::Tick).is_empty());
    assert!(b.at(60_000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty());
    // A path is pasted after the words, and the person sends one message.
    b.at(61_000, typed("Fix this. /Users/me/a.rs"));
    let fx = b.at(61_100, Input::Send);
    assert_eq!(sends(&fx), vec!["Fix this. /Users/me/a.rs"]);
}

#[test]
fn asking_to_write_while_the_key_is_held_takes_the_last_words_into_the_message_and_sends_nothing() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "look at the"));
    assert_eq!(b.at(900, Input::Edit), vec![Effect::Stop(id)]);
    assert_eq!(b.phase(), Phase::Editing);
    // Letting the key go is no end of a talk that nothing waits for any more.
    assert!(b.at(950, Input::KeyUp).is_empty());
    assert!(b.at(1000, said(id, "Look at the log.")).is_empty());
    assert_eq!(message(&b, 1000), "Look at the log.");
    assert!(b.at(1100, said(id, "Look at the log.")).is_empty(), "a repeat of the final is dropped");
    assert_eq!(message(&b, 1100), "Look at the log.");
    assert!(b.submitted().is_empty());
    assert_eq!(b.phase(), Phase::Editing);
}

#[test]
fn what_was_not_finished_when_the_person_asked_to_write_is_never_made_into_text() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::HandsFree(true));
    b.at(10, Input::Listen);
    let id = b.id();
    b.at(300, words(id, "fix this"));
    b.at(1600, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(1800, Input::Edit), vec![Effect::Stop(id)]);
    assert_eq!(message(&b, 1800), "", "what was heard so far is not text");
    assert_eq!(b.snap(1800).words, "fix this", "it is shown as what is heard");
    // The recognizer does not give its last words: what it had is dropped and not put in. MENDED TO THE NEW FACT: it is given five seconds (`Timing::finalize`) and not three.
    assert!(b.at(6700, Input::Tick).is_empty());
    assert_eq!(b.at(6800, Input::Tick), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(6800).notice, Some(Notice::DidNotFinish));
    assert_eq!(message(&b, 6800), "");
    assert!(b.at(7000, said(id, "Fix this.")).is_empty(), "a final that comes after that has nowhere to go");
    assert_eq!(message(&b, 7000), "");
    assert!(b.submitted().is_empty());
}

#[test]
fn what_is_said_into_a_message_goes_in_when_the_key_is_let_go_and_not_before() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("see ", 4));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "the failing test"));
    assert_eq!(message(&b, 200), "see ", "what is not final is not text");
    assert_eq!(b.snap(200).words, "the failing test");
    // The recognizer ended by itself while the key is down: it waits for the key.
    b.at(300, said(id, "the failing test"));
    assert_eq!(message(&b, 300), "see ");
    b.at(400, Input::KeyUp);
    assert_eq!(message(&b, 400), "see the failing test");
    assert!(b.submitted().is_empty());
    assert_eq!(b.phase(), Phase::Editing);
}

#[test]
fn the_words_of_two_talks_and_the_words_between_them_stay_in_the_order_they_were_given() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "first"));
    b.at(500, Input::KeyUp);
    b.at(600, said(id, "First."));
    assert_eq!(message(&b, 600), "First.");
    assert_eq!(b.snap(600).message_caret, 6);
    b.at(700, typed("First. /tmp/x.log"));
    b.at(800, down());
    let id = b.id();
    b.at(900, words(id, "second"));
    b.at(1200, Input::KeyUp);
    b.at(1300, said(id, "Second."));
    assert_eq!(message(&b, 1300), "First. /tmp/x.log Second.");
}

// Writing while a talk is open.

#[test]
fn text_pasted_while_words_are_coming_keeps_its_place_and_the_words_theirs() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("tail", 4));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "fix"));
    // A path is pasted at the start while the words are being said: they go after what was there, where the talk began.
    b.at(250, edited("/Users/me/a.rs tail", 15));
    assert_eq!(message(&b, 250), "/Users/me/a.rs tail");
    assert_eq!(b.snap(250).words, "fix");
    b.at(300, said(id, "fix the bug."));
    b.at(400, Input::KeyUp);
    assert_eq!(message(&b, 400), "/Users/me/a.rs tail fix the bug.");
    assert_eq!(b.snap(400).message_caret, 15, "the caret stays where the person left it");
    assert!(b.submitted().is_empty());
}

#[test]
fn text_typed_at_the_place_of_the_words_stays_behind_them_and_the_caret_after_it_goes_along() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("abc def", 3));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "X"));
    b.at(250, edited("abc, def", 4));
    b.at(300, said(id, "X"));
    b.at(400, Input::KeyUp);
    assert_eq!(message(&b, 400), "abc X, def", "the comma was typed where the talk began and stays behind the words, which do not push a space before it");
    assert_eq!(b.snap(400).message_caret, 6, "the caret was after the comma, and it is still after it");
}

#[test]
fn letters_marked_by_an_input_method_hold_the_words_back_until_they_are_let_go() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("see ", 4));
    b.at(100, down());
    let id = b.id();
    b.at(150, marked("see ni", 6));
    b.at(200, words(id, "the file"));
    b.at(450, Input::KeyUp);
    b.at(500, said(id, "the file"));
    assert_eq!(message(&b, 500), "see ni", "the words do not go in among letters that are being composed");
    // Return that ends the composition is no send.
    assert!(b.at(550, Input::Send).is_empty());
    assert!(b.submitted().is_empty());
    b.at(600, edited("see \u{4f60}\u{597d}", 10));
    assert_eq!(message(&b, 600), "see the file \u{4f60}\u{597d}");
    assert_eq!(b.snap(600).message_caret, 19, "the caret was after the letters, which moved along");
}

// Sending.

#[test]
fn pressing_send_twice_is_one_message() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("ok go", 5));
    let fx = b.at(20, Input::Send);
    assert_eq!(sends(&fx), vec!["ok go"]);
    assert!(b.at(21, Input::Send).is_empty(), "the second press, a moment later, has nothing to send");
    assert!(b.at(22, Input::Send).is_empty());
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.phase(), Phase::Sending);
    assert_eq!(b.snap(30).message, None, "the message is the Thread's now");
}

#[test]
fn a_send_that_waits_for_the_last_words_sends_them_with_the_rest_and_never_a_partial() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("now ", 4));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "ship it"));
    assert_eq!(b.at(300, Input::Send), vec![Effect::Stop(id)]);
    assert!(b.submitted().is_empty(), "what is heard so far is not sent");
    let fx = b.at(500, said(id, "Ship it."));
    assert_eq!(sends(&fx), vec!["now Ship it."]);
    assert_eq!(fx.len(), 1);
}

#[test]
fn a_send_that_the_recognizer_never_answers_sends_nothing_and_the_message_stays() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("now ", 4));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "ship it"));
    b.at(300, Input::Send);
    // MENDED TO THE NEW FACT: the recognizer is given five seconds (`Timing::finalize`) and not three.
    assert_eq!(b.at(5400, Input::Tick), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(5400).notice, Some(Notice::DidNotFinish));
    assert_eq!(message(&b, 5400), "now ");
    assert!(b.at(5500, said(id, "Ship it.")).is_empty());
    assert!(b.submitted().is_empty(), "the late final finds nothing that waits for it");
    // The person's own press, once the words are decided, is what sends.
    let fx = b.at(6000, Input::Send);
    assert_eq!(sends(&fx), vec!["now"]);
}

#[test]
fn nothing_is_sent_that_is_only_space() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("  \n \n", 5));
    assert!(b.at(20, Input::Send).is_empty());
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(b.snap(20).message_blocked, None);
}

#[test]
fn a_pasted_error_goes_as_it_was_with_its_line_breaks() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    let error = "what does this mean\n\nerror[E0308]: mismatched types\n  --> src/main.rs:4:9\n   |\n4  |     let x: u32 = \"a\";\n   |                  ^^^ expected `u32`\n";
    b.at(10, edited(error, error.len()));
    let fx = b.at(20, Input::Send);
    assert_eq!(sends(&fx), vec![error.trim_end()]);
}

// What the Thread says.

#[test]
fn a_message_that_the_thread_cannot_take_yet_stays_in_the_field_and_says_why() {
    let cases = [
        (Facts { working: true, ..Facts::open() }, Refusal::Busy),
        (Facts { ask_waits: true, working: true, ..Facts::open() }, Refusal::AskWaits),
        (Facts { queued: 2, ..Facts::open() }, Refusal::QueueWaits),
        (Facts { ready: false, ..Facts::open() }, Refusal::NotReady),
        (Facts { budget_stops: true, ..Facts::open() }, Refusal::Budget),
        (Facts { first_choice: true, ..Facts::open() }, Refusal::FirstChoice),
        (Facts { link_up: false, ..Facts::open() }, Refusal::LinkDown),
        (Facts { takes_text: false, ..Facts::open() }, Refusal::NoText),
    ];
    for (facts, why) in cases {
        let mut b = Bench::new(Config::default());
        b.at(0, Input::Edit);
        b.at(10, edited("see the log", 11));
        b.at(20, Input::Look(look_with(Agent::Claude, facts)));
        assert_eq!(b.phase(), Phase::Editing, "{why:?}: the message stays under the person's hands");
        assert_eq!(b.snap(20).message_blocked, Some(why.clone()), "{why:?}");
        assert!(b.at(30, Input::Send).is_empty(), "{why:?}");
        assert_eq!(b.snap(30).notice, Some(Notice::NotSent(why.clone())), "{why:?}");
        assert_eq!(message(&b, 30), "see the log", "{why:?}");
        // Time never sends it.
        assert!(b.at(60_000, Input::Tick).is_empty(), "{why:?}");
        // The Thread can take it: it goes, once, and it is the same text.
        b.at(61_000, Input::Look(open_look(Agent::Claude)));
        assert_eq!(b.snap(61_000).message_blocked, None, "{why:?}");
        let fx = b.at(61_100, Input::Send);
        assert_eq!(sends(&fx), vec!["see the log"], "{why:?}");
    }
}

#[test]
fn a_message_that_begins_like_a_command_is_not_sent_and_says_why() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, typed("/compact the context"));
    assert_eq!(b.snap(10).message_blocked, Some(Refusal::Command));
    assert!(b.at(20, Input::Send).is_empty());
    assert_eq!(b.snap(20).notice, Some(Notice::NotSent(Refusal::Command)));
    assert_eq!(message(&b, 20), "/compact the context", "what the person wrote is never changed for them");
    b.at(30, typed("what does /compact do"));
    assert_eq!(b.snap(30).message_blocked, None);
    assert_eq!(b.snap(30).notice, None, "a notice about the words that were is gone with them");
    assert_eq!(sends(&b.at(40, Input::Send)), vec!["what does /compact do"]);
}

#[test]
fn a_path_at_the_head_of_a_message_is_sent_as_the_words_it_is() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, typed("/Users/me/a.rs is wrong"));
    assert_eq!(b.snap(10).message_blocked, None);
    assert_eq!(sends(&b.at(20, Input::Send)), vec!["/Users/me/a.rs is wrong"]);
}

#[test]
fn a_message_that_the_thread_refuses_comes_back_to_the_field_with_the_reason() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("run the tests", 13));
    let turn = turn_in(&b.at(20, Input::Send));
    let why = Refusal::Declined("The words are too long to be sent as one message".into());
    assert_eq!(b.at(30, Input::Sent { turn, outcome: Submitted::Refused(why.clone()) }), vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(message(&b, 30), "run the tests");
    assert_eq!(b.snap(30).kept, None, "it is in the field, not set aside");
    assert_eq!(b.snap(30).notice, Some(Notice::NotSent(why)));
    assert!(b.at(60_000, Input::Tick).is_empty());
    assert_eq!(b.submitted().len(), 1, "nothing is sent again by itself");
    // The person decides: the same text, a message of its own.
    let again = b.at(61_000, Input::Send);
    assert_ne!(turn_in(&again), turn);
}

#[test]
fn a_message_that_may_or_may_not_have_gone_is_kept_and_never_sent_again_by_itself() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("run the tests", 13));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Uncertain });
    assert_eq!(b.phase(), Phase::Paused(Pause::Uncertain));
    assert_eq!(b.snap(30).kept.map(|kept| kept.text), Some("run the tests".to_string()));
    // Nothing is sent by the time that passes, by an acknowledgement that comes late, or by another press of Send.
    assert!(b.at(60_000, Input::Tick).is_empty());
    assert!(b.at(60_001, Input::Send).is_empty());
    assert_eq!(b.submitted().len(), 1);
    // The person takes it back into the field: it is theirs to change and to send, and that is a message of its own.
    assert_eq!(b.at(61_000, Input::Edit), vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(message(&b, 61_000), "run the tests");
    assert_eq!(b.snap(61_000).kept, None);
    let again = b.at(61_100, Input::Send);
    assert_eq!(sends(&again), vec!["run the tests"]);
    assert_ne!(turn_in(&again), turn);
    assert_eq!(b.submitted().len(), 2);
}

#[test]
fn a_message_that_may_have_gone_and_then_showed_as_a_turn_is_not_brought_back_when_the_thread_moves() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("run the tests", 13));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Uncertain });
    // The Thread then shows the turn: it did go, and the words that were kept for the person are let go of.
    b.at(40, Input::Saw(Seen::Took { turn, queued: false }));
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(b.snap(40).kept, None);
    // The Thread moves away while its reply is waited for: nothing of the message is put into the field again as one that may not have gone.
    let other = Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() };
    b.at(50, Input::Look(other));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert_eq!(b.snap(50).message, None);
    assert_eq!(b.snap(50).kept, None);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_message_that_was_accepted_is_gone_from_the_field_and_a_late_refusal_cannot_bring_it_back() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("run the tests", 13));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Accepted });
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(b.snap(30).message, None);
    b.at(40, Input::Sent { turn, outcome: Submitted::Refused(Refusal::Busy) });
    assert_eq!(b.snap(40).message, None, "a refusal that comes after the Thread said it took the message is not a message in the field");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn another_thread_pauses_the_call_and_the_message_waits_for_the_one_it_was_for() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("check /tmp/x.log", 16));
    let other = Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() };
    b.at(20, Input::Look(other));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert_eq!(message(&b, 20), "check /tmp/x.log");
    // The field is shut while the call stands still: an edit and a send do nothing.
    assert!(b.at(30, edited("changed", 7)).is_empty());
    assert_eq!(message(&b, 30), "check /tmp/x.log");
    assert!(b.at(40, Input::Send).is_empty());
    assert!(b.submitted().is_empty());
    // The same Thread comes back: the person resumes, and the message is where it was.
    b.at(50, Input::Look(open_look(Agent::Claude)));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    b.at(60, Input::Resume);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(message(&b, 60), "check /tmp/x.log");
    assert_eq!(sends(&b.at(70, Input::Send)), vec!["check /tmp/x.log"]);
}

#[test]
fn a_thread_that_moved_while_the_message_was_going_gives_it_back_as_one_that_may_have_gone() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("run the tests", 13));
    let turn = turn_in(&b.at(20, Input::Send));
    let other = Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() };
    assert_eq!(b.at(30, Input::Look(other)), vec![Effect::Disarm]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert_eq!(message(&b, 30), "run the tests", "it is not lost with the wait");
    assert_eq!(b.snap(30).notice, Some(Notice::Uncertain));
    assert!(b.at(40, Input::Sent { turn, outcome: Submitted::Accepted }).is_empty(), "what was waited for is not waited for any more");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_pause_keeps_the_message_and_what_comes_after_it_is_the_persons_to_say() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("half a", 6));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "thought"));
    assert_eq!(b.at(300, Input::Pause), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Paused(Pause::Person));
    assert_eq!(message(&b, 300), "half a");
    assert!(b.at(400, said(id, "Thought.")).is_empty());
    assert_eq!(message(&b, 400), "half a", "what the dropped talk says is nothing");
    b.at(500, Input::Resume);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(message(&b, 500), "half a");
}

#[test]
fn a_link_that_goes_down_does_not_take_the_message_out_of_the_persons_hands() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("later", 5));
    b.at(20, Input::Look(look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() })));
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(b.snap(20).message_blocked, Some(Refusal::LinkDown));
    b.at(30, edited("later, please", 13));
    assert_eq!(message(&b, 30), "later, please", "it can still be written");
}

#[test]
fn ending_the_call_ends_the_message_and_the_talk() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("never sent", 10));
    b.at(100, down());
    let id = b.id();
    assert_eq!(b.at(200, Input::End), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(200).message, None);
    assert!(b.at(300, Input::Send).is_empty());
    assert!(b.submitted().is_empty());
}

// What the person can do besides.

#[test]
fn discarding_drops_the_message_and_the_talk_that_was_for_it() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("old text", 8));
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "more"));
    assert_eq!(b.at(300, Input::Discard), vec![Effect::Cancel(id)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(300).message, None);
    assert!(b.at(400, said(id, "More.")).is_empty());
    assert_eq!(b.snap(400).message, None);
    assert!(b.at(500, Input::Send).is_empty());
    assert!(b.submitted().is_empty());
    // And the call goes on as before: the key talks, and what is said goes by itself again.
    b.at(600, down());
    assert_eq!(b.phase(), Phase::Listening);
}

#[test]
fn hands_free_does_not_listen_again_behind_a_message_that_was_thrown_away() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::HandsFree(true));
    b.at(10, Input::Listen);
    let id = b.id();
    b.at(300, words(id, "oops"));
    b.at(400, Input::Edit);
    b.at(500, said(id, "Oops."));
    assert_eq!(message(&b, 500), "Oops.");
    b.at(600, Input::Discard);
    assert!(b.at(5000, Input::Tick).is_empty(), "it is the person who says when to listen again");
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_talk_that_nothing_is_said_in_ends_with_a_word_and_the_message_stays() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::HandsFree(true));
    b.at(10, Input::Edit);
    b.at(20, edited("typed", 5));
    b.at(30, Input::Listen);
    let id = b.id();
    assert_eq!(b.phase(), Phase::Editing, "the stage stays what it is: a message is put together");
    assert!(b.snap(30).listening);
    // MENDED TO THE NEW FACT: the notice is told by what the microphone gave over the stretch (`evidence`), and a room that is alive and has nobody speaking in it is `Silence`.
    b.at(100, level(id, 0.05));
    assert_eq!(b.at(30_100, Input::Tick), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(30_100).notice, Some(Notice::Silence));
    assert_eq!(message(&b, 30_100), "typed");
    assert!(b.at(90_000, Input::Tick).is_empty(), "nothing opens by itself behind a message");
    assert!(b.submitted().is_empty());
}

#[test]
fn a_phrase_that_ends_a_hands_free_talk_goes_into_the_message_and_not_to_the_thread() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::HandsFree(true));
    b.at(10, Input::Edit);
    b.at(20, edited("see ", 4));
    b.at(30, Input::Listen);
    let id = b.id();
    b.at(300, words(id, "the log"));
    // The same 1350 ms pause ends a dictated addition to the draft.
    assert!(b.at(1649, Input::Tick).is_empty());
    assert_eq!(b.at(1650, Input::Tick), vec![Effect::Stop(id)]);
    assert!(b.at(1700, said(id, "the log")).is_empty());
    assert_eq!(message(&b, 1700), "see the log");
    assert!(b.at(10_000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn the_call_cannot_be_asked_to_write_while_its_message_is_out_or_its_reply_is_read() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("go", 2));
    let turn = turn_in(&b.at(20, Input::Send));
    for ms in [30, 40] {
        assert!(b.at(ms, Input::Edit).is_empty());
        assert_eq!(b.phase(), Phase::Sending);
    }
    b.at(50, Input::Sent { turn, outcome: Submitted::Accepted });
    assert!(b.at(60, Input::Edit).is_empty());
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(b.snap(60).message, None);
}

#[test]
fn the_reply_that_was_just_read_is_not_taken_into_a_message_as_what_the_person_said() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited("go", 2));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = b.at(100, Input::Saw(Seen::Replied { turn, text: "The tests pass and the fix is in the parser.".into() }));
    let speech = fx.iter().find_map(|effect| if let Effect::Speak { id, .. } = effect { Some(*id) } else { None }).expect("the reply is read");
    b.at(200, Input::Spoke { speech, how: Spoke::Finished });
    b.at(300, Input::Edit);
    b.at(400, down());
    let id = b.id();
    b.at(500, words(id, "the tests pass and the fix is in the parser"));
    b.at(750, Input::KeyUp);
    // A reply of ten words: the room giving back a few words of one is not taken for an echo (`echo::is_echo`), and this is the whole of it.
    b.at(800, said(id, "The tests pass and the fix is in the parser."));
    assert_eq!(message(&b, 800), "", "that was the voice of the reply in the room");
    assert_eq!(b.snap(800).notice, Some(Notice::Echo));
}

// What the call goes back to.

#[test]
fn after_a_message_is_delivered_hands_free_listens_again_and_push_to_talk_waits_for_the_key() {
    for hands_free in [false, true] {
        let mut b = Bench::new(hands_free_config());
        if hands_free {
            b.at(0, Input::HandsFree(true));
            b.at(10, Input::Listen);
            let id = b.id();
            b.at(300, words(id, "ok go"));
            b.at(400, Input::Edit);
            b.at(500, said(id, "Ok go."));
        } else {
            b.at(0, Input::Edit);
            b.at(10, edited("ok go", 5));
        }
        let turn = turn_in(&b.at(1000, Input::Send));
        b.at(1100, Input::Sent { turn, outcome: Submitted::Accepted });
        let fx = b.at(1200, Input::Saw(Seen::Replied { turn, text: "Done.".into() }));
        let speech = fx.iter().find_map(|effect| if let Effect::Speak { id, .. } = effect { Some(*id) } else { None }).expect("the reply is read");
        b.at(1300, Input::Spoke { speech, how: Spoke::Finished });
        let fx = b.at(3000, Input::Tick);
        if hands_free {
            assert!(matches!(fx[..], [Effect::Open { .. }]), "hands-free is back to listening: {fx:?}");
        } else {
            assert!(fx.is_empty(), "push to talk waits for the key");
            assert_eq!(b.phase(), Phase::Idle);
        }
    }
}

// The same through the window's driver, with each agent.

const REPLY: &str = "The fix is in the parser. Nothing else changed.";

fn talk_at(rig: &mut Rig, from: u64, said: &str) -> Submission {
    assert!(rig.turns.key_down(false, false, rig.at(from)).is_none());
    assert!(rig.hear(from + 300, Heard::Words(said.into())).is_none());
    assert!(rig.turns.key_up(rig.at(from + 900)).is_none());
    rig.hear(from + 1000, Heard::Said(said.into())).expect("the final words are handed over")
}

#[test]
fn words_and_a_pasted_path_are_one_message_and_a_spoken_turn_follows_it_in_the_same_call_with_each_agent() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let call = rig.turns.call().expect("a call");
        // The person speaks and, before the words go, writes in them.
        assert!(rig.turns.key_down(false, false, rig.at(0)).is_none());
        assert!(rig.hear(300, Heard::Words("fix this error".into())).is_none());
        assert!(rig.turns.edit(rig.at(900)).is_none());
        assert!(rig.turns.key_up(rig.at(950)).is_none());
        assert!(rig.hear(1000, Heard::Said("Fix this error.".into())).is_none(), "{agent:?}: nothing goes by itself");
        assert_eq!(rig.snap(1000).message.as_deref(), Some("Fix this error."), "{agent:?}");
        let pasted = "Fix this error. /Users/me/a.rs";
        assert!(rig.turns.edited(pasted, pasted.len(), false, rig.at(1100)).is_none());
        let submission = rig.turns.send(rig.at(1200)).expect("the person sends one message");
        assert_eq!(submission.text, "Fix this error. /Users/me/a.rs", "{agent:?}");
        assert!(rig.turns.send(rig.at(1201)).is_none(), "{agent:?}: the second press is nothing");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}: the one talk, and no recording behind it");
        assert_eq!(rig.mic.borrow().cancelled.len() + rig.mic.borrow().stopped.len(), 1, "{agent:?}: the microphone was let go of");

        rig.deliver(1300, &submission, &turn_of(agent, &submission.text, REPLY));
        assert_eq!(rig.snap(2000).phase, Phase::Speaking, "{agent:?}");
        assert_eq!(rig.voice.borrow().said.len(), 1, "{agent:?}: the reply is read once");
        rig.voice_done(3000, Spoke::Finished);
        assert_eq!(rig.snap(3000).phase, Phase::Idle, "{agent:?}");

        // A voice turn in the same conversation, as before.
        let next = talk_at(&mut rig, 4000, "Thanks, run the tests.");
        assert_eq!(next.text, "Thanks, run the tests.", "{agent:?}");
        assert_ne!(next.turn, submission.turn, "{agent:?}");
        assert_eq!(rig.turns.call(), Some(call), "{agent:?}: the same conversation");
        rig.deliver(5200, &next, &turn_of(agent, &next.text, REPLY));
        assert_eq!(rig.voice.borrow().said.len(), 2, "{agent:?}: one reading for each reply");
    }
}

#[test]
fn a_message_that_went_through_the_driver_is_armed_for_its_reply_and_a_refusal_gives_it_back() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    assert!(rig.turns.edit(rig.at(0)).is_none());
    assert!(rig.turns.edited("check the log", 13, false, rig.at(10)).is_none());
    let submission = rig.turns.send(rig.at(20)).expect("handed over");
    assert!(rig.turns.submitted(submission.turn, Submitted::Refused(Refusal::Busy), rig.at(30)).is_none());
    let snap = rig.snap(30);
    assert_eq!(snap.phase, Phase::Editing);
    assert_eq!(snap.message.as_deref(), Some("check the log"));
    assert_eq!(snap.notice, Some(Notice::NotSent(Refusal::Busy)));
    // The reply of that refused turn is never waited for: an event for it says nothing to the call.
    rig.turns.thread_event(7, &turn_of(Agent::Codex, "check the log", REPLY)[0], rig.at(40));
    assert_eq!(rig.snap(50).phase, Phase::Editing);
    assert!(rig.voice.borrow().said.is_empty());
}

// What the person wrote is theirs, the indentation of the first line too.

#[test]
fn a_pasted_message_goes_with_the_indentation_of_its_first_line_as_the_lines_under_it_do() {
    // Code from the middle of a file, as the clipboards of a Mac and of Windows give it, and the blank lines that come before it.
    let cases = [
        ("    fn main() {\n        println!(\"hi\");\n    }\n", "    fn main() {\n        println!(\"hi\");\n    }"),
        ("\tif x {\r\n\t\ty();\r\n\t}\r\n", "\tif x {\r\n\t\ty();\r\n\t}"),
        ("\n  \n    code\n      more\n", "    code\n      more"),
        ("  - one\n  - two", "  - one\n  - two"),
    ];
    for (pasted, goes) in cases {
        let mut b = Bench::new(Config::default());
        b.at(0, Input::Edit);
        b.at(10, edited(pasted, pasted.len()));
        assert_eq!(sends(&b.at(20, Input::Send)), vec![goes], "{pasted:?}");
    }
}

#[test]
fn a_message_that_may_have_gone_is_kept_and_comes_back_as_the_person_wrote_it() {
    let code = "    fn main() {\n        println!(\"hi\");\n    }";
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited(code, code.len()));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Uncertain });
    assert_eq!(b.snap(30).kept.map(|kept| kept.text), Some(code.to_string()), "the words are kept as they went");
    // The person takes it back to mend it: it is the text they wrote, and left as it is and sent again, it goes as they wrote it.
    b.at(40, Input::Edit);
    assert_eq!(message(&b, 40), code);
    assert_eq!(sends(&b.at(50, Input::Send)), vec![code]);
    // The words that were kept go again by the person's press, as they were written.
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited(code, code.len()));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Uncertain });
    assert_eq!(sends(&b.at(40, Input::Resend)), vec![code]);
}

#[test]
fn what_is_said_after_a_message_that_was_kept_for_a_turn_at_work_goes_after_its_last_line_and_its_lines_stay() {
    let code = "    fn main() {\n        println!(\"hi\");\n    }";
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Edit);
    b.at(10, edited(code, code.len()));
    let turn = turn_in(&b.at(20, Input::Send));
    b.at(30, Input::Sent { turn, outcome: Submitted::Uncertain });
    // The agent has gone to work since, and the person sends the words again: they are kept for the turn at work, as they were.
    b.at(40, Input::Look(look_with(Agent::Claude, Facts { working: true, ..Facts::open() })));
    assert!(sends(&b.at(50, Input::Resend)).is_empty());
    assert_eq!(b.snap(50).kept.map(|kept| kept.text), Some(code.to_string()));
    // More is said: it comes after the last line, and the lines are not made into one.
    b.at(100, down());
    let id = b.id();
    b.at(200, words(id, "and add a test"));
    b.at(900, Input::KeyUp);
    b.at(1000, said(id, "And add a test."));
    assert_eq!(b.snap(1000).kept.map(|kept| kept.text), Some(format!("{code} And add a test.")));
    assert_eq!(b.submitted().len(), 1, "nothing went but the first message");
}

#[test]
fn code_pasted_over_what_was_said_for_a_turn_at_work_goes_as_it_was_pasted_once_the_thread_is_free() {
    let code = "    if ok {\n        run();\n    }";
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(look_with(Agent::Claude, Facts { working: true, ..Facts::open() })));
    b.at(100, down());
    let id = b.id();
    b.at(300, words(id, "fix the first one"));
    b.at(1000, Input::KeyUp);
    b.at(1100, said(id, "Fix the first one."));
    assert_eq!(b.snap(1100).kept.map(|kept| kept.text), Some("Fix the first one.".to_string()));
    // The person takes the words back to mend them, and pastes the code in their place.
    b.at(1200, Input::Edit);
    assert_eq!(message(&b, 1200), "Fix the first one.");
    b.at(1300, edited(code, code.len()));
    b.at(1400, Input::Look(open_look(Agent::Claude)));
    assert_eq!(sends(&b.at(1500, Input::Send)), vec![code]);
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.snap(1500).kept, None);
}

#[test]
fn a_message_of_blanks_is_not_sent_whatever_it_is_made_of() {
    for blank in ["", " ", "  \n \n", "\t\r\n\t", "\u{a0}\u{2003}"] {
        let mut b = Bench::new(Config::default());
        b.at(0, Input::Edit);
        b.at(10, edited(blank, blank.len()));
        assert!(b.at(20, Input::Send).is_empty(), "{blank:?}");
        assert_eq!(b.phase(), Phase::Editing, "{blank:?}");
        assert_eq!(message(&b, 20), blank, "{blank:?}: the field is as it was written");
        assert!(b.submitted().is_empty(), "{blank:?}");
    }
}