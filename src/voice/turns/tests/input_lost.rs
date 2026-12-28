//! One loss of the input of a talk, as the port of Windows tells it (`MicEvent::Lost`, once, whether it was the stream of the recognizer or the meter of the microphone that said that the input was
//! gone), and what the conversation does of it: one notice, the reply that waited for the talk read once, what the old recognizer says late counted and let go of, and the next try heard on a
//! capture of its own with nothing of the first in it.

use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;

const GONE: &str = "the input changed";

/// Every speech that these effects ask for, with its words.
fn speeches(fx: &[Effect]) -> Vec<(SpeechId, String)> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Speak { id, text } => Some((*id, text.clone())),
            _ => None,
        })
        .collect()
}

/// Every capture that these effects open.
fn opens(fx: &[Effect]) -> Vec<CaptureId> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Open { id } => Some(*id),
            _ => None,
        })
        .collect()
}

/// What was handed to the Thread so far, in words.
fn sent(b: &Bench) -> Vec<String> {
    b.submitted().into_iter().map(|(_, text)| text).collect()
}

/// A message of the conversation that the Thread took, whose reply is waited for.
fn waiting() -> (Bench, TurnId) {
    let mut b = Bench::new(Config::default());
    let turn = b.talk(0, 900, "ask the tester to run the checks");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1100, Input::Saw(Seen::Took { turn, queued: false }));
    assert_eq!(b.phase(), Phase::Waiting);
    (b, turn)
}

#[test]
fn a_follow_up_whose_input_is_lost_as_the_reply_comes_says_so_once_reads_the_reply_once_and_is_tried_again_on_a_new_capture() {
    let (mut b, turn) = waiting();
    b.at(2000, down());
    let id = b.id();
    b.at(2200, words(id, "and the linter"));
    assert_eq!(b.snap(2200).words, "and the linter");
    // The reply comes in the middle of the follow-up: the voice never talks over the microphone, so it waits.
    assert!(b.at(2500, Input::Saw(Seen::Replied { turn, text: "The tests pass.".into() })).is_empty());
    assert!(b.snap(2500).reply_held);
    // The input is gone. The words that were not finished are nobody's, the reply that waited is read once, and the loss is told once.
    let fx = b.at(2600, Input::MicLost { capture: id, why: GONE.into() });
    let spoken = speeches(&fx);
    assert_eq!(spoken.len(), 1, "{fx:?}");
    assert_eq!(spoken[0].1, "The tests pass.");
    assert_eq!(sent(&b), ["ask the tester to run the checks"], "no word of the cut follow-up goes");
    let snap = b.snap(2600);
    assert_eq!(snap.notice, Some(Notice::Failed(GONE.into())));
    assert!(!snap.reply_held);
    assert_eq!(snap.words, "");
    // What the old recognizer says late is let go of and counted, and nothing is told a second time.
    let ignored = b.m.ignored();
    assert!(b.at(2700, said(id, "and the linter")).is_empty());
    assert!(b.at(2710, Input::MicLost { capture: id, why: GONE.into() }).is_empty());
    assert!(b.at(2720, words(id, "stale words")).is_empty());
    assert_eq!(b.m.ignored(), ignored + 3);
    assert_eq!(b.snap(2720).notice, Some(Notice::Failed(GONE.into())));
    assert_eq!(b.snap(2720).words, "");
    // The voice is over, and a press is heard on a capture of its own: what they say now is all that goes.
    b.at(4000, Input::Spoke { speech: spoken[0].0, how: Spoke::Finished });
    assert_eq!(b.phase(), Phase::Idle);
    let fx = b.at(5000, down());
    let fresh = opens(&fx);
    assert_eq!(fresh.len(), 1, "{fx:?}");
    assert_ne!(fresh[0], id);
    b.at(5200, words(fresh[0], "and the linter"));
    b.at(5600, Input::KeyUp);
    let fx = b.at(5700, said(fresh[0], "and the linter"));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "and the linter"), "{fx:?}");
    assert_eq!(sent(&b), ["ask the tester to run the checks", "and the linter"]);
}

#[test]
fn a_hands_free_call_that_loses_its_input_stands_still_says_so_once_and_listens_on_a_new_capture_when_the_person_goes_on() {
    let mut b = Bench::new(hands_free_config());
    let fx = b.at(0, Input::Listen);
    let id = opens(&fx)[0];
    b.at(200, words(id, "delete every"));
    b.at(400, Input::MicLost { capture: id, why: GONE.into() });
    assert_eq!(b.phase(), Phase::Paused(Pause::Device));
    assert_eq!(b.snap(400).notice, Some(Notice::Failed(GONE.into())));
    assert!(sent(&b).is_empty(), "half a sentence is never sent");
    // Nothing listens behind their back, and what the old recognizer says late is nobody's.
    for second in 1..=40u64 {
        assert!(b.at(400 + second * 1000, Input::Tick).is_empty());
    }
    assert!(b.at(41_500, said(id, "delete every")).is_empty());
    assert!(b.at(41_510, Input::MicLost { capture: id, why: GONE.into() }).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Device));
    // They go on, and the next capture is for the input that is there now.
    let mut fx = b.at(42_000, Input::Resume);
    fx.extend(b.at(42_100, Input::Tick));
    let fresh = opens(&fx);
    assert_eq!(fresh.len(), 1, "{fx:?}");
    assert_ne!(fresh[0], id);
    // Hands-free now treats "never mind" as cancellation, so resume with a fresh request.
    b.at(42_300, words(fresh[0], "show changes"));
    b.at(44_000, said(fresh[0], "show changes"));
    for ms in (44_100..48_000).step_by(100) {
        b.at(ms, Input::Tick);
    }
    assert_eq!(sent(&b), ["show changes"], "what is said is its own, and it goes once");
}

#[test]
fn a_held_key_whose_input_is_lost_after_a_phrase_was_said_in_full_keeps_the_words_once_and_sends_nothing_at_the_release() {
    // The port tells the words that were said in full, and in the same beat the loss of that capture. After a second the talk goes on over another recognizer, which finds no input and is told as
    // the loss too: the words are kept, the loss is told once, and the key that is let go afterwards sends nothing and opens nothing.
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let first = b.id();
    b.at(300, words(first, "run the tests"));
    let fx = b.at(1500, said(first, "run the tests"));
    let second = opens(&fx)[0];
    assert_ne!(second, first, "the talk goes on over another recognizer");
    assert!(b.at(1500, Input::MicLost { capture: first, why: GONE.into() }).is_empty(), "the loss of a capture that ended is the loss of nothing that is open");
    b.at(1510, Input::MicLost { capture: second, why: GONE.into() });
    assert_eq!(b.snap(1510).notice, Some(Notice::Failed(GONE.into())), "one notice");
    assert_eq!(b.snap(1510).kept.map(|kept| kept.text), Some("run the tests".to_string()), "the words that were said in full are kept");
    b.at(2000, Input::KeyUp);
    for ms in (2100..6000).step_by(100) {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert!(sent(&b).is_empty(), "nothing is sent at the release, nor after it: {:?}", sent(&b));
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 2, "nothing is opened again by itself");
    assert_eq!(b.snap(6000).kept.map(|kept| kept.text), Some("run the tests".to_string()), "the words are kept, once");

    // The same where the recognizer ended in less than a second: the talk does not go on, and the loss comes after its words in the same beat.
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let only = b.id();
    b.at(300, words(only, "run the tests"));
    b.at(700, said(only, "run the tests"));
    b.at(700, Input::MicLost { capture: only, why: GONE.into() });
    assert_eq!(b.snap(700).notice, Some(Notice::Failed(GONE.into())), "one notice");
    assert_eq!(b.snap(700).kept.map(|kept| kept.text), Some("run the tests".to_string()));
    b.at(1500, Input::KeyUp);
    for ms in (1600..5000).step_by(100) {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert!(sent(&b).is_empty(), "nothing is sent: {:?}", sent(&b));
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 1, "nothing is opened again by itself");
}

#[test]
fn a_held_key_whose_recognizer_ended_by_itself_in_under_a_second_and_whose_input_is_lost_before_the_release_keeps_the_words_once_and_is_tried_again_on_a_press() {
    // The recognizer ended by itself in less than a second with its words said, and the talk does not go on over another. The port goes on looking at the microphone and tells that it went in a beat of
    // its own, with the key still down: the words are kept and told once, the release sends nothing, and the press that follows is heard on a capture of its own.
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let only = b.id();
    b.at(300, words(only, "run the tests"));
    let fx = b.at(700, said(only, "run the tests"));
    assert!(opens(&fx).is_empty(), "under a second the talk does not go on over another recognizer: {fx:?}");
    assert!(sent(&b).is_empty(), "the words wait for the release");
    b.at(1200, Input::MicLost { capture: only, why: GONE.into() });
    assert_eq!(b.snap(1200).notice, Some(Notice::Failed(GONE.into())), "one notice");
    assert_eq!(b.snap(1200).kept.map(|kept| kept.text), Some("run the tests".to_string()), "the words were said in full: they are kept");
    b.at(1800, Input::KeyUp);
    for ms in (1900..5000).step_by(100) {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    assert!(sent(&b).is_empty(), "nothing is sent at the release, nor after it: {:?}", sent(&b));
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count(), 1, "nothing is opened again by itself");
    assert_eq!(b.snap(5000).kept.map(|kept| kept.text), Some("run the tests".to_string()), "the words are kept, once");
    // What the recognizer of the first says late is let go of and counted.
    let ignored = b.m.ignored();
    assert!(b.at(5100, Input::MicLost { capture: only, why: GONE.into() }).is_empty());
    assert_eq!(b.m.ignored(), ignored + 1);
    // The press that follows is heard on a capture of its own, and what they say now is all that goes.
    let fx = b.at(6000, down());
    let fresh = opens(&fx);
    assert_eq!(fresh.len(), 1, "{fx:?}");
    assert_ne!(fresh[0], only);
    b.at(6200, words(fresh[0], "run the tests again"));
    b.at(6600, Input::KeyUp);
    let fx = b.at(6700, said(fresh[0], "run the tests again"));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "run the tests again"), "{fx:?}");
    assert_eq!(sent(&b), ["run the tests again"]);
}
