//! A talk by the key that the key still holds when its recognizer is over (`machine/held.rs`), at the order of the conversation: the words that are said under the key go on being heard, and the
//! words that were said in full are never lost to what comes after them.

use super::super::*;
use super::fixtures::*;
use crate::speech::{Heard, Trouble};

/// A recognizer that gave up on a room where nothing was said, in the words that the system says it in.
fn nobody(capture: CaptureId) -> Input {
    failed(capture, &Trouble::NoSpeech.words().expect("the words of it"))
}

fn failed(capture: CaptureId, why: &str) -> Input {
    Input::Heard { capture, heard: Heard::Failed(why.into()) }
}

/// A talk that is a few seconds old under a key that is held, whose recognizer said its last words: the bench, the first capture, and the one that took over from it.
pub(super) fn gone_on() -> (Bench, CaptureId, CaptureId) {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    b.at(300, words(first, "run the"));
    let fx = b.at(2500, said(first, "Run the tests."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    (b, first, second)
}

#[test]
fn a_talk_whose_recognizer_said_its_last_words_under_the_key_goes_on_and_is_one_message() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.snap(2600).words, "Run the tests.", "what was said in full stays in front of the person");
    b.at(3500, words(second, "and the lint"));
    assert_eq!(b.snap(3600).words, "Run the tests. and the lint", "and what is said next follows it");
    assert!(b.submitted().is_empty(), "nothing goes while the key is down");
    assert_eq!(b.at(4000, Input::KeyUp), vec![Effect::Stop(second)]);
    let fx = b.at(4400, said(second, "And the lint."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run the tests. And the lint."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1, "the words of both recognizers go once, in the order that they were said");
}

#[test]
fn a_key_let_go_when_the_next_recognizer_has_heard_nothing_sends_what_was_said_in_full() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.at(2900, Input::KeyUp), vec![Effect::Stop(second)]);
    let fx = b.at(3300, said(second, ""));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run the tests."), "{fx:?}");
}

#[test]
fn the_age_of_a_talk_is_the_first_recognizers_so_a_key_let_go_at_once_after_the_change_is_no_tap() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.at(2550, Input::KeyUp), vec![Effect::Stop(second)], "the talk is two seconds old, whatever the age of the recognizer that is listening");
    assert_ne!(b.snap(2550).notice, Some(Notice::TooShort));
}

#[test]
fn a_talk_that_goes_over_three_recognizers_is_one_message_in_order() {
    let (mut b, _, second) = gone_on();
    b.at(3000, words(second, "and the lint"));
    let fx = b.at(4500, said(second, "And the lint."));
    let third = b.id();
    assert_eq!(fx, vec![Effect::Cancel(second), Effect::Open { id: third }]);
    assert_eq!(b.snap(4600).words, "Run the tests. And the lint.");
    b.at(5000, Input::KeyUp);
    let fx = b.at(5300, said(third, "Then stop."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run the tests. And the lint. Then stop."), "{fx:?}");
}

#[test]
fn a_recognizer_that_ends_within_a_second_of_its_beginning_is_not_followed_by_another() {
    // One that ends at once is a fault, and a fault must not become a loop: the words are kept for the key, as they were.
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(100, words(id, "run it"));
    assert!(b.at(900, said(id, "Run it.")).is_empty());
    assert_eq!(b.at(1500, Input::KeyUp).len(), 2, "the microphone that was left open is let go of, and the words go");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_recognizer_that_gives_up_on_a_room_where_nothing_was_said_is_followed_by_another_under_the_key() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    let fx = b.at(5200, nobody(first));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }]);
    assert_eq!((b.phase(), b.snap(5300).notice), (Phase::Listening, None), "no fault: the person is thinking with the key down");
    b.at(7000, words(second, "hello"));
    b.at(7500, Input::KeyUp);
    let fx = b.at(7900, said(second, "Hello."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Hello."), "{fx:?}");
}

#[test]
fn a_recognizer_that_gives_up_at_once_under_the_key_is_a_fault_and_is_told_as_it_was() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    let fx = b.at(400, nobody(first));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Open { .. })), "it is not begun again: {fx:?}");
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_failure_that_is_not_a_room_without_speech_is_told_under_a_key_that_is_held_as_it_was() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    b.at(2500, failed(first, "The input changed"));
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.snap(2600).notice, Some(Notice::Failed("The input changed".into())));
}

#[test]
fn the_failure_of_a_later_recognizer_does_not_take_the_words_that_were_said_in_full() {
    let (mut b, _, second) = gone_on();
    b.at(3000, failed(second, "Speech recognition was interrupted"));
    assert_eq!(b.phase(), Phase::Listening, "the person still holds the key");
    assert!(b.submitted().is_empty());
    let fx = b.at(3500, Input::KeyUp);
    assert!(matches!(&fx[..], [Effect::Cancel(_), Effect::Submit { text, .. }] if text == "Run the tests."), "{fx:?}");
}

#[test]
fn a_failure_that_comes_after_the_key_is_let_go_sends_what_was_said_in_full_at_once() {
    let (mut b, _, second) = gone_on();
    b.at(3000, Input::KeyUp);
    let fx = b.at(3200, failed(second, "Speech recognition was interrupted"));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Run the tests."), "{fx:?}");
}

#[test]
fn last_words_that_do_not_come_leave_the_words_before_them_as_the_talk() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.at(3000, Input::KeyUp), vec![Effect::Stop(second)]);
    // MENDED TO THE NEW FACT: the last words are waited for five seconds (`Timing::finalize`) and not three.
    assert!(b.at(7900, Input::Tick).is_empty(), "the last words are waited for");
    let fx = b.at(8100, Input::Tick);
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Cancel(second), "the recognizer that did not answer is let go of");
    assert!(matches!(&fx[1], Effect::Submit { text, .. } if text == "Run the tests."), "{fx:?}");
}

#[test]
fn last_words_that_do_not_come_after_words_that_were_shown_keep_all_of_them_for_the_person_and_send_none() {
    let (mut b, _, second) = gone_on();
    b.at(3500, words(second, "and do not"));
    assert_eq!(b.at(4000, Input::KeyUp), vec![Effect::Stop(second)]);
    assert!(b.at(8900, Input::Tick).is_empty(), "the last words are waited for");
    let fx = b.at(9100, Input::Tick);
    assert_eq!(fx, vec![Effect::Cancel(second)], "the recognizer that did not answer is let go of, and nothing is sent: {fx:?}");
    assert!(b.submitted().is_empty(), "what was said in full is only a part of what was said, and a negation that is not finished takes it back");
    let shown = b.snap(9100);
    assert_eq!(shown.kept, Some(Kept { text: "Run the tests. and do not".into(), why: KeptWhy::Partial }), "the part and what followed it are the person's, to write over");
    assert_eq!(shown.notice, Some(Notice::DidNotFinish));
}

#[test]
fn an_empty_last_after_words_that_were_shown_behind_a_part_that_was_said_in_full_sends_none_of_it() {
    let (mut b, _, second) = gone_on();
    b.at(3500, words(second, "and do not"));
    assert_eq!(b.at(4000, Input::KeyUp), vec![Effect::Stop(second)]);
    let fx = b.at(4300, said(second, ""));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "{fx:?}");
    assert!(b.submitted().is_empty(), "the part that was said in full is not the whole of what was said");
    assert_eq!(b.snap(4300).kept, Some(Kept { text: "Run the tests. and do not".into(), why: KeptWhy::Partial }), "all that was heard is the person's, to write over");
}

#[test]
fn a_hands_free_recognizer_that_ends_empty_after_showing_words_behind_a_phrase_does_not_let_the_phrase_go_alone() {
    let (mut b, _, second) = super::next_phrase::waiting();
    b.at(2500, words(second, "and do not"));
    let fx = b.at(3000, said(second, ""));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "{fx:?}");
    for at in (4000..12_000).step_by(1000) {
        let fx = b.at(at, Input::Tick);
        assert!(!fx.iter().any(|effect| matches!(effect, Effect::Submit { .. })), "at {at}: {fx:?}");
    }
    assert!(b.submitted().is_empty(), "the phrase is only a part of what was said, and the words after it were never said in full");
    let shown = b.snap(12_000);
    assert_eq!(shown.kept, Some(Kept { text: "Open the settings. and do not".into(), why: KeptWhy::Partial }), "all that was heard is the person's, to write over");
}

#[test]
fn a_recognizer_that_ends_by_itself_under_the_key_with_an_empty_last_after_showing_words_keeps_them_with_the_part_before_and_sends_none() {
    let (mut b, _, second) = gone_on();
    b.at(3500, words(second, "and do not"));
    let fx = b.at(4000, said(second, ""));
    assert_eq!(fx, vec![Effect::Cancel(second)], "no recognizer is begun to go on over what was never said: {fx:?}");
    let shown = b.snap(4000);
    assert_eq!(shown.kept, Some(Kept { text: "Run the tests. and do not".into(), why: KeptWhy::Partial }), "the part and the words after it are the person's, to write over");
    assert!(b.at(5000, Input::KeyUp).is_empty());
    assert!(b.submitted().is_empty(), "what was said in full is only a part of what was said");
}

#[test]
fn a_first_recognizer_that_ends_by_itself_under_the_key_with_an_empty_last_after_showing_words_keeps_them_and_sends_none() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    b.at(300, words(first, "run the tests"));
    let fx = b.at(2000, said(first, ""));
    assert_eq!(fx, vec![Effect::Cancel(first)], "{fx:?}");
    assert_eq!(b.snap(2000).kept, Some(Kept { text: "run the tests".into(), why: KeptWhy::Partial }), "the words that were shown are the person's, to write over");
    assert!(b.at(3000, Input::KeyUp).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn a_later_recognizer_that_fails_after_it_showed_words_does_not_send_the_part_that_was_said_in_full() {
    let (mut b, _, second) = gone_on();
    b.at(3000, words(second, "and do not"));
    let fx = b.at(3200, failed(second, "Speech recognition was interrupted"));
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(3200);
    assert_eq!(shown.kept, Some(Kept { text: "Run the tests. and do not".into(), why: KeptWhy::Partial }));
    assert_eq!(shown.notice, Some(Notice::Failed("Speech recognition was interrupted".into())));
    b.at(3500, Input::KeyUp);
    assert!(b.submitted().is_empty(), "the key that is let go after it sends nothing");
}

#[test]
fn the_words_of_a_talk_that_was_dropped_do_not_come_back_with_the_next() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.at(3000, Input::Focus(false)), vec![Effect::Cancel(second)]);
    b.at(3100, Input::Focus(true));
    b.at(4000, down());
    let next = b.id();
    assert_eq!(b.snap(4100).words, "", "the talk that was dropped is gone, with what it had said");
    b.at(4300, words(next, "again"));
    b.at(4800, Input::KeyUp);
    let fx = b.at(5200, said(next, "Again."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Again."), "{fx:?}");
}

#[test]
fn a_talk_that_is_cancelled_over_a_second_recognizer_sends_nothing() {
    let (mut b, _, second) = gone_on();
    assert_eq!(b.at(3000, Input::Cancel), vec![Effect::Cancel(second)]);
    assert!(b.at(3100, Input::KeyUp).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn a_hold_that_goes_on_over_several_recognizers_is_ended_at_the_longest_that_one_talk_lasts() {
    let (mut b, _, second) = gone_on();
    // The age is the first recognizer's: it was begun at 0, and the longest is 55 seconds.
    assert!(b.at(54_900, Input::Tick).is_empty());
    assert_eq!(b.at(55_100, Input::Tick), vec![Effect::Stop(second)]);
    assert_eq!(b.phase(), Phase::Finalizing);
}

#[test]
fn a_hands_free_phrase_that_the_recognizer_ended_waits_to_go_by_its_own_time_and_not_by_a_key() {
    // MENDED TO THE NEW FACT: this pinned that nothing is begun after the last words of a hands-free recognizer. The phrase still has a rule of its own (it waits, is shown, and is sent once when its
    // time is out), but a recognizer of its own listens for what is said while it waits (`goes_on`), so that a second phrase said in that time is heard and goes with it. What the key does is not it.
    let mut b = Bench::new(Config { hands_free: true, ..Config::default() });
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(300, words(id, "run it"));
    let fx = b.at(1500, said(id, "Run it."));
    let next = b.id();
    assert_eq!(fx, vec![Effect::Cancel(id), Effect::Open { id: next }], "{fx:?}");
    assert_eq!((b.phase(), b.snap(1500).words.as_str()), (Phase::Pending, "Run it."), "it waits, and it is shown");
    // MENDED TO THE NEW FACT: the phrase has 2000 ms from its last words (300 ms), so until 2300 ms, and not 2000 ms from the final.
    assert!(b.at(2200, Input::Tick).is_empty(), "nothing goes before its time");
    let fx = b.at(2300, Input::Tick);
    assert!(matches!(&fx[..], [Effect::Cancel(last), Effect::Submit { text, .. }] if *last == next && text == "Run it."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}
