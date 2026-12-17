//! The person speaking over the voice: the voice is cut at once, the talk that begins over it is heard from its first word, a late word from the system about the voice that was cut is no
//! news to it, a voice that never tells that it was cut holds nothing, and the agent's work is nobody's but its own.

use super::fixtures::*;
use super::super::*;

fn replied(b: &mut Bench, ms: u64, turn: TurnId, text: &str) -> Vec<Effect> {
    b.at(ms, Input::Saw(Seen::Replied { turn, text: text.into() }))
}

/// A push-to-talk turn that has been answered, the answer being said.
fn answered(b: &mut Bench, reply: &str) -> SpeechId {
    let turn = b.talk(0, 900, "tell me about the build");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(b, 2000, turn, reply);
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    *id
}

#[test]
fn a_late_word_that_the_voice_was_cut_does_not_end_the_talk_that_began_over_it() {
    let mut b = Bench::new(Config::default());
    let id = answered(&mut b, "The build is green. All of it.");
    let fx = b.at(2500, down());
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Silence(id), "the voice is cut in the same step as the microphone is opened");
    let capture = b.id();
    // The system tells, a moment later and from its own thread, that the voice was cut.
    assert!(b.at(2550, Input::Spoke { speech: id, how: Spoke::Cut }).is_empty());
    assert_eq!(b.phase(), Phase::Listening, "the talk goes on");
    assert_eq!(b.m.open_capture(), Some(capture), "and it is the same capture");
    assert_eq!(b.m.ignored(), 1);
    // What is said from the press on is heard from its first word, and goes whole.
    b.at(2600, words(capture, "and"));
    b.at(2900, words(capture, "and the tests"));
    b.at(3400, Input::KeyUp);
    let fx = b.at(3500, said(capture, "And the tests"));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "And the tests"), "{fx:?}");
}

#[test]
fn the_end_of_a_voice_that_a_stale_callback_names_is_nothing_to_a_newer_reply() {
    let mut b = Bench::new(Config::default());
    let first = answered(&mut b, "The build is green. All of it.");
    b.at(2500, Input::Interrupt);
    // A second answer is said; the first one's late word must not end it.
    let turn = b.talk(3000, 3900, "and the tests");
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    let fx = replied(&mut b, 5000, turn, "The tests passed too.");
    let [Effect::Speak { id: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_ne!(first, *second);
    assert!(b.at(5100, Input::Spoke { speech: first, how: Spoke::Cut }).is_empty());
    assert_eq!(b.phase(), Phase::Speaking, "the voice that is on is not ended by the word about one that was cut");
    assert!(b.at(5200, Input::Spoke { speech: *second, how: Spoke::Finished }).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_voice_that_never_tells_that_it_was_cut_holds_the_microphone_for_no_longer_than_a_moment() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let capture = b.id();
    b.at(500, words(capture, "how did the build go"));
    b.at(1700, Input::Tick);
    b.at(3700, Input::Tick);
    let fx = b.at(3800, said(capture, "How did the build go."));
    let [Effect::Submit { turn, .. }] = &fx[..] else { panic!("{fx:?}") };
    let turn = *turn;
    b.at(8000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(9000, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = replied(&mut b, 12_000, turn, "The build is green.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(b.at(12_500, Input::Interrupt), vec![Effect::Silence(*id)]);
    let after_cut = Config::default().timing.after_cut.as_millis() as u64;
    assert!(b.at(12_500 + after_cut - 10, Input::Tick).is_empty(), "the room rings for a moment");
    assert!(matches!(&b.at(12_500 + after_cut + 10, Input::Tick)[..], [Effect::Open { .. }]), "and then it listens, with no word from the voice");
}

#[test]
fn speaking_over_the_voice_stops_nothing_of_the_agents() {
    let mut b = Bench::new(Config::default());
    let id = answered(&mut b, "The build is green. All of it.");
    let fx = b.at(2500, down());
    assert!(fx.iter().all(|effect| matches!(effect, Effect::Silence(_) | Effect::Open { .. })), "only the voice stops and the microphone opens: {fx:?}");
    assert!(b.at(2550, Input::Spoke { speech: id, how: Spoke::Cut }).is_empty());
    // The word that the person said is a message of its own: it goes once, and nothing withdraws the earlier one.
    let capture = b.id();
    b.at(2600, words(capture, "and the lint"));
    b.at(3300, Input::KeyUp);
    let fx = b.at(3400, said(capture, "And the lint"));
    assert!(matches!(&fx[..], [Effect::Submit { .. }]), "{fx:?}");
    assert_eq!(b.submitted().len(), 2);
}
