//! A talk by the key whose microphone is lost under it before the key is let go (`machine.rs`, `mic_lost`; `machine/held.rs`, `keep_what_was_said_under_the_key`). What the recognizers before the open
//! one said in full (and the last words that the open one said by itself in its first second) are the person's: they are kept as the words of a phrase that waits to go are (`kept_in_a_loss`), not
//! sent, not by the loss and not by the key that is let go after it, and they are the person's to send, write over or let go. What the open recognizer had made of anything after them is nobody's,
//! and what an old recognizer says late changes nothing. Run with no devices and a clock that only moves when the test says.

use super::super::*;
use super::fixtures::*;
use super::held::gone_on;
use super::kept_in_a_loss::{opened, stands_by};
use super::next_phrase::{failed, gone, waiting};
use crate::speech::Trouble;

/// What `gone_on` says in full, as the first recognizer's last words.
const PHRASE: &str = "Run the tests.";

/// The words that were said in full under the key and are kept for what went, with the system's own words for it.
fn kept() -> Option<Kept> {
    Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::Declined(gone())) })
}

/// The two ways that a microphone that went is told: as itself (the Mac's adapter, and the port of Windows while the talk is listened to) and as the failure of what listens (the port of Windows,
/// once the key was let go and the last words of the talk are waited for).
fn lost_ways() -> [(&'static str, fn(CaptureId) -> Input); 2] {
    [("lost", |capture| Input::MicLost { capture, why: gone() }), ("failed", |capture| failed(capture, &gone()))]
}

#[test]
fn a_microphone_that_goes_under_a_held_key_keeps_what_was_said_in_full_and_the_key_let_go_after_it_sends_nothing() {
    let (mut b, _, second) = gone_on();
    b.at(3000, words(second, "and the lint"));
    assert_eq!(b.snap(3000).words, "Run the tests. and the lint");
    let fx = b.at(3300, Input::MicLost { capture: second, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(3300);
    assert_eq!((shown.words.as_str(), shown.kept_ways.resend), ("", true), "what the open recognizer heard of the rest is nobody's, and the person is offered the words");
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Idle, Some(Notice::Failed(gone())), kept()));
    assert_eq!(b.m.unsent().as_deref(), Some(PHRASE), "the end of the call would hand them to the composer, and not take them away");
    // The key is let go after the loss: that is the end of a talk that is over, and it sends nothing.
    assert!(b.at(4000, Input::KeyUp).is_empty());
    stands_by(&mut b, 4100);
    assert!(b.submitted().is_empty(), "nothing is sent after a loss, and half of what came after the words is no part of them");
    assert_eq!((b.snap(70_000).kept, opened(&b)), (kept(), 2), "they wait for the person, and nothing was opened over them");
}

#[test]
fn the_loss_keeps_the_words_whichever_way_it_is_told_and_whether_the_key_is_down_or_was_let_go() {
    for (how, tell) in lost_ways() {
        for released in [false, true] {
            let (mut b, _, second) = gone_on();
            b.at(3000, words(second, "and the lint"));
            if released {
                assert_eq!(b.at(3200, Input::KeyUp), vec![Effect::Stop(second)], "{how}");
                assert_eq!(b.phase(), Phase::Finalizing);
            }
            let fx = b.at(3400, tell(second));
            assert_eq!(fx, vec![Effect::Cancel(second)], "{how}, key let go {released}: {fx:?}");
            let shown = b.snap(3400);
            assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Idle, Some(Notice::Failed(gone())), kept()), "{how}, key let go {released}");
            stands_by(&mut b, 4000);
            assert!(b.submitted().is_empty(), "{how}, key let go {released}: nothing is sent after a loss");
        }
    }
}

#[test]
fn the_last_words_of_a_recognizer_that_ended_by_itself_under_the_key_are_kept_too() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(100, words(id, "run it"));
    // It ends within a second of its beginning: that is a fault and no end of what it was asked to hear, so nothing is begun after it (`held`), and the words wait for the key.
    assert!(b.at(900, said(id, "Run it.")).is_empty());
    let fx = b.at(1200, Input::MicLost { capture: id, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(1200);
    assert_eq!((shown.phase, shown.kept), (Phase::Idle, Some(Kept { text: "Run it.".into(), why: KeptWhy::NotSent(Refusal::Declined(gone())) })));
    assert!(b.at(1500, Input::KeyUp).is_empty(), "the key that is let go after the loss ends nothing that is open");
    assert!(b.submitted().is_empty());
}

#[test]
fn a_talk_by_the_key_that_could_not_go_on_keeps_what_it_said_in_full_and_the_loss_that_names_the_talk_that_is_over_is_let_go_of() {
    // The speech layer says the words of a talk whose microphone went, and then that it went, in one beat: the words begin the one new talk, and the loss names the talk that is over.
    let (mut b, first, second) = gone_on();
    let ignored = b.m.ignored();
    assert!(b.at(2500, Input::MicLost { capture: first, why: gone() }).is_empty());
    assert_eq!(b.m.ignored(), ignored + 1);
    // The new talk cannot be opened on the input that went: it is told, the words are kept, and nothing is begun in its place.
    let fx = b.at(2600, Input::OpenFailed { capture: second, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(2600);
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Idle, Some(Notice::Failed(gone())), kept()));
    assert!(b.at(3000, Input::KeyUp).is_empty());
    stands_by(&mut b, 4000);
    assert_eq!((opened(&b), b.submitted().len()), (2, 0), "the first talk and the one that went on over it, and no third");
}

#[test]
fn what_an_old_recognizer_says_late_changes_nothing_of_the_words_that_were_kept_under_the_key() {
    let (mut b, first, second) = gone_on();
    b.at(3000, Input::MicLost { capture: second, why: gone() });
    let before = b.m.ignored();
    let late = [
        words(second, "and the lint"),
        said(second, "And the lint."),
        failed(second, "late"),
        level(second, 0.9),
        Input::MicLost { capture: second, why: gone() },
        words(first, "run the tests and quit"),
        said(first, "Run the tests and quit."),
    ];
    let count = late.len() as u32;
    for (n, input) in late.into_iter().enumerate() {
        let fx = b.at(3100 + 100 * n as u64, input);
        assert!(fx.is_empty(), "{fx:?}");
    }
    assert_eq!(b.m.ignored(), before + count, "each was let go of and counted");
    let shown = b.snap(4000);
    assert_eq!((shown.words.as_str(), shown.phase, shown.kept), ("", Phase::Idle, kept()));
    assert!(b.at(4100, Input::KeyUp).is_empty());
    stands_by(&mut b, 5000);
    assert!(b.submitted().is_empty());
}

#[test]
fn a_key_pressed_again_after_the_loss_hears_a_talk_of_its_own_and_its_words_take_the_place_of_the_ones_that_were_kept() {
    let (mut b, first, second) = gone_on();
    b.at(3000, Input::MicLost { capture: second, why: gone() });
    assert!(b.at(3500, Input::KeyUp).is_empty());
    assert_eq!(b.snap(4900).kept, kept());
    let fx = b.at(5000, down());
    let third = b.id();
    assert_eq!(fx, vec![Effect::Open { id: third }], "{fx:?}");
    assert!(third != first && third != second, "the next talk has a capture of its own");
    assert_eq!(b.snap(5100).words, "", "nothing of the talk that was lost is in this one");
    let ignored = b.m.ignored();
    assert!(b.at(5200, said(second, "And the lint.")).is_empty());
    assert_eq!(b.m.ignored(), ignored + 1, "what the lost recognizer says now is nobody's");
    b.at(5300, words(third, "and the lint"));
    assert_eq!(b.at(6000, Input::KeyUp), vec![Effect::Stop(third)]);
    let fx = b.at(6400, said(third, "And the lint."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "And the lint."), "only what is said now goes, and not the lost words with it: {fx:?}");
    assert_eq!(b.snap(6400).kept, None, "the words that were kept are not kept to be sent a second time");
    assert!(b.at(7000, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn the_words_that_were_kept_by_a_loss_under_the_key_go_once_when_the_person_sends_them() {
    let (mut b, _, second) = gone_on();
    b.at(3000, Input::MicLost { capture: second, why: gone() });
    stands_by(&mut b, 4000);
    let fx = b.at(70_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(70_100, Input::Resend).is_empty(), "a second press sends nothing");
    assert_eq!((b.submitted().len(), opened(&b)), (1, 2), "one message, and no microphone was opened over it");
    assert_eq!(b.snap(70_100).kept, None);
}

#[test]
fn the_words_that_were_kept_by_a_loss_under_the_key_are_let_go_of_when_the_person_says_so() {
    let (mut b, _, second) = gone_on();
    b.at(3000, Input::MicLost { capture: second, why: gone() });
    assert_eq!(b.snap(3050).kept, kept());
    assert!(b.at(3100, Input::Discard).is_empty());
    assert_eq!((b.snap(3100).kept, b.m.unsent()), (None, None));
    assert!(b.at(3200, Input::Resend).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn the_words_that_were_kept_by_a_loss_under_the_key_can_be_taken_in_hand_and_go_once_when_they_are_sent() {
    let (mut b, _, second) = gone_on();
    b.at(3000, Input::MicLost { capture: second, why: gone() });
    stands_by(&mut b, 4000);
    assert!(b.at(5000, Input::Edit).is_empty());
    let shown = b.snap(5000);
    assert_eq!((shown.phase, shown.kept), (Phase::Editing, None), "they are the message now, and they are not kept a second time");
    assert_eq!(b.m.unsent().as_deref(), Some(PHRASE));
    let fx = b.at(5500, Input::Send);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(5600, Input::Send).is_empty(), "a second press sends nothing");
    assert_eq!((b.submitted().len(), opened(&b)), (1, 2), "one message, and no microphone was opened over it");
}

#[test]
fn words_that_wait_for_an_agent_at_work_are_not_taken_away_by_a_loss_under_the_key() {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "ask the tester to run the checks");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1100, Input::Saw(Seen::Took { turn, queued: false }));
    assert_eq!(b.phase(), Phase::Waiting);
    // A follow-up while the agent works is kept for the person to place: it is not sent as a turn of its own beside it.
    b.at(2000, down());
    let follow_up = b.id();
    b.at(2200, words(follow_up, "and the linter"));
    b.at(2600, Input::KeyUp);
    b.at(2900, said(follow_up, "And the linter."));
    let waiting_for_the_agent = |text: &str| Some(Kept { text: text.into(), why: KeptWhy::NotSent(Refusal::Busy) });
    assert_eq!(b.snap(2900).kept, waiting_for_the_agent("And the linter."));
    // The next one is said over two recognizers, and its microphone goes before the key is let go.
    b.at(4000, down());
    let first = b.id();
    b.at(4300, words(first, "then the"));
    let fx = b.at(6500, said(first, "Then the docs."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    b.at(6800, words(second, "and the"));
    let fx = b.at(7000, Input::MicLost { capture: second, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(7000);
    assert_eq!((shown.phase, shown.kept), (Phase::Waiting, waiting_for_the_agent("And the linter. Then the docs.")), "neither is lost, and both wait, in the order that they were said");
    assert_eq!(b.submitted().len(), 1, "only the first message went, and the agent is not told of the rest by a loss");
}

#[test]
fn an_ordinary_failure_under_the_key_still_sends_what_was_said_in_full_when_the_key_is_let_go() {
    let ordinary = [Trouble::Interrupted.words().expect("the words of it"), Trouble::DictationOff.words().expect("the words of it"), "The input changed".to_string()];
    for why in ordinary {
        let (mut b, _, second) = gone_on();
        assert!(b.at(3000, failed(second, &why)).is_empty(), "{why}");
        assert_eq!((b.phase(), b.snap(3000).kept), (Phase::Listening, None), "the person still holds the key, and nothing is kept: {why}");
        let fx = b.at(3500, Input::KeyUp);
        assert!(matches!(&fx[..], [Effect::Cancel(_), Effect::Submit { text, .. }] if text == PHRASE), "{why}: {fx:?}");
    }
}

#[test]
fn a_loss_with_nothing_said_in_full_keeps_what_was_heard_as_text_to_write_over_whichever_way_it_is_told() {
    // MENDED TO THE NEW FACT: this pin said that nothing was kept. Half a sentence is still never sent, not by the loss, not by the key that is let go and not by a press on send again, but what the
    // recognizer had heard of it is the person's, and it is kept as text for them to write over by hand (`KeptWhy::Partial`).
    for (how, tell) in lost_ways() {
        let mut b = Bench::new(Config::default());
        b.at(0, down());
        let id = b.id();
        b.at(500, words(id, "delete every"));
        let fx = b.at(900, tell(id));
        assert_eq!(fx, vec![Effect::Cancel(id)], "{how}: {fx:?}");
        let shown = b.snap(900);
        let heard = Some(Kept { text: "delete every".into(), why: KeptWhy::Partial });
        assert_eq!((shown.phase, shown.notice, shown.kept, shown.kept_ways), (Phase::Idle, Some(Notice::Failed(gone())), heard, KeptWays::default()), "{how}");
        assert!(b.at(1500, Input::KeyUp).is_empty(), "{how}");
        assert!(b.at(1600, Input::Resend).is_empty(), "{how}");
        assert!(b.submitted().is_empty(), "{how}: half a sentence is never sent");
        assert_eq!(b.snap(1600).kept.map(|kept| kept.text).as_deref(), Some("delete every"), "{how}: and the words are still there to write over");
    }
}

#[test]
fn a_call_that_listens_by_itself_keeps_the_same_words_by_the_same_loss_and_stands_still() {
    // By the key the call is at rest after the loss; hands-free stands still (`Pause::Device`), as it did. What is kept, and how, is the same.
    let (mut by_the_key, _, second) = gone_on();
    by_the_key.at(3000, Input::MicLost { capture: second, why: gone() });
    let (mut by_itself, _, other) = waiting();
    by_itself.at(2000, Input::MicLost { capture: other, why: gone() });
    let (key, itself) = (by_the_key.snap(3000), by_itself.snap(2000));
    assert_eq!((key.phase, itself.phase), (Phase::Idle, Phase::Paused(Pause::Device)));
    assert_eq!((key.kept.map(|kept| kept.why), itself.kept.map(|kept| kept.why)), (kept().map(|kept| kept.why), kept().map(|kept| kept.why)));
    assert_eq!((by_the_key.submitted().len(), by_itself.submitted().len()), (0, 0));
}
