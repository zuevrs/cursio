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
    b.at(42_300, words(fresh[0], "never mind"));
    b.at(44_000, said(fresh[0], "never mind"));
    for ms in (44_100..48_000).step_by(100) {
        b.at(ms, Input::Tick);
    }
    assert_eq!(sent(&b), ["never mind"], "what is said is its own, and it goes once");
}
