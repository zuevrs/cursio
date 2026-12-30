//! A hands-free call from its start to its end, as a person lives it once: a press of Start with nothing held, a phrase, the reply that is read, the voice that is stopped, the room that
//! stays silent until the call gives up, Start again, a second phrase, the end. Each piece has its own tests; these keep the order of them, so that what one leaves behind is what the next
//! finds. Stand-ins for the microphone and the voice say what is written here: what a real recognizer, microphone or voice does is not in them.

use super::super::*;
use super::fixtures::*;
use crate::chat::Event;
use crate::speech::Heard;

const SENTENCE: &str = "Another voice says this one instead.";
const REPLY: &str = "The suite is green. Two files changed.";
const SECOND_REPLY: &str = "Every test passes now.";

#[test]
fn local_endpoints_use_audio_time_including_the_pause_before_decode() {
    use crate::speech::local::ear::SampleClock;
    use std::sync::Arc;
    for (text, grace) in [("Открой окно", 700), ("open the file and", 2200)] {
        let mut b = Bench::new(hands_free_config().for_system_call());
        b.m.conversation(0, "");
        b.at(0, Input::Listen);
        let id = b.id();
        let clock = Arc::new(SampleClock::default());
        b.m.local_clock(Some((id, clock.clone())));
        clock.speech_then_silence(text, grace - 1);
        b.at(4000, words(id, text));
        assert!(b.at(4000, Input::Tick).is_empty());
        // Wall time alone must not end an unfinished clause.
        assert!(b.at(6000, Input::Tick).is_empty());
        clock.speech_then_silence(text, grace);
        assert_eq!(b.at(6001, Input::Tick), [Effect::Stop(id)]);
        assert!(b.submitted().is_empty());
        assert!(matches!(b.at(6010, super::fixtures::said(id, text)).as_slice(), [Effect::Submit { .. }]));
    }
}

fn said(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

/// A phrase said to a call that listens, from the moment `from` that its microphone was opened: the words as they come, the pause that ends it, and the last words of the recognizer, which
/// are what goes.
fn phrase(rig: &mut Rig, from: u64, words: &str, last: &str) -> Submission {
    assert!(rig.hear(from + 500, Heard::Words(words.into())).is_none());
    assert!(rig.turns.tick(rig.at(from + 1700)).is_none(), "the pause that ends it has begun, and nothing has gone");
    assert!(rig.turns.tick(rig.at(from + 3700)).is_none(), "its grace has run out, and nothing goes before the last words come");
    rig.hear(from + 3800, Heard::Said(last.into())).expect("the phrase goes after its pause")
}

#[test]
fn a_hands_free_call_runs_from_start_through_two_phrases_a_stop_and_a_silence_to_an_end_with_the_microphone_shut() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    // Start: one press, nothing held, and the microphone is open.
    assert!(rig.turns.listen(rig.at(0)).is_none());
    assert_eq!(rig.snap(0).phase, Phase::Listening);
    assert!(rig.snap(0).armed && rig.snap(0).listening);
    assert_eq!(rig.mic.borrow().opened.len(), 1);

    // The first phrase goes once, after its pause, and the reply to it is read with the microphone shut.
    let first = phrase(&mut rig, 0, "fix the parser", "Fix the parser.");
    assert_eq!(first.text, "Fix the parser.");
    rig.deliver(3900, &first, &claude_turn("Fix the parser.", REPLY));
    assert_eq!(said(&rig), [REPLY]);
    assert_eq!(rig.snap(4000).phase, Phase::Speaking);
    assert!(!rig.snap(4000).listening, "the microphone is not open over the voice");

    // The person stops the voice: it is still, and nothing is begun again by itself.
    let reply = rig.voice.borrow().last();
    assert!(rig.turns.interrupt(rig.at(5000)).is_none());
    assert_eq!(rig.voice.borrow().stopped, vec![reply]);
    assert_eq!(rig.snap(5000).phase, Phase::Idle);
    assert_eq!(said(&rig), [REPLY], "the reply that was stopped is not read again");

    // The call goes back to listening once the room has had a moment, and takes the second phrase: that one, and not the first again.
    assert!(rig.turns.tick(rig.at(5100)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 1, "the microphone waits for the room after the cut");
    assert!(rig.turns.tick(rig.at(5300)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 2);
    assert_eq!(rig.snap(5300).phase, Phase::Listening);
    let second = phrase(&mut rig, 5300, "run the tests", "Run the tests.");
    assert_eq!(second.text, "Run the tests.", "what went before is not sent with it");
    rig.deliver(9200, &second, &claude_turn("Run the tests.", SECOND_REPLY));
    assert_eq!(said(&rig), [REPLY, SECOND_REPLY]);

    // The reply is heard to its end, and the call listens again after it.
    rig.voice_done(12_000, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(12_800)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 3);
    assert_eq!(rig.snap(12_800).phase, Phase::Listening);

    // The room is silent: the call gives up listening, says so, and does not go back to it by itself.
    for ms in (12_870..=43_800).step_by(70) {
        rig.hear(ms, Heard::Level(0.12));
    }
    rig.turns.tick(rig.at(43_800));
    let silent = rig.snap(43_900);
    assert_eq!(silent.notice, Some(Notice::Silence), "it says that nothing was said");
    assert_eq!(silent.phase, Phase::Idle);
    assert!(!silent.listening && !silent.armed);
    assert!(rig.mic.borrow().cancelled.contains(&rig.mic.borrow().last()), "and the microphone is let go of");
    rig.turns.tick(rig.at(70_000));
    assert_eq!(rig.mic.borrow().opened.len(), 3, "a call that gave up stays still until it is asked again");

    // Start again: the call listens, and what was said before is where it was left.
    assert!(rig.turns.listen(rig.at(71_000)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 4);
    assert_eq!(rig.snap(71_000).phase, Phase::Listening);
    assert_eq!(said(&rig), [REPLY, SECOND_REPLY], "nothing is read again by it");

    // The end shuts the microphone, and nothing opens or speaks after it.
    let open = rig.mic.borrow().last();
    rig.turns.end(rig.at(72_000));
    assert!(rig.mic.borrow().cancelled.contains(&open), "the microphone that was open is shut");
    assert!(!rig.turns.active());
    rig.turns.tick(rig.at(80_000));
    assert_eq!(rig.mic.borrow().opened.len(), 4, "nothing opens it again");
    assert_eq!(said(&rig), [REPLY, SECOND_REPLY], "and nothing is said");
}

#[test]
fn a_voice_that_is_tried_between_two_phrases_of_a_hands_free_call_leaves_the_call_as_it_was() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    rig.turns.listen(rig.at(0));
    let first = phrase(&mut rig, 0, "fix the parser", "Fix the parser.");
    // The agent is at work when another voice is tried: the sentence is said with the microphone shut, and the reply that comes meanwhile waits for it.
    let events: Vec<Event> = claude_turn("Fix the parser.", REPLY);
    rig.turns.submitted(first.turn, Submitted::Accepted, rig.at(3900));
    for event in &events[..2] {
        rig.turns.thread_event(7, event, rig.at(3950));
    }
    assert_eq!(rig.snap(4000).phase, Phase::Waiting);
    assert!(rig.turns.sample(SENTENCE, rig.at(4100)));
    assert!(!rig.snap(4100).listening);
    for event in &events[2..] {
        rig.turns.thread_event(7, event, rig.at(4500));
    }
    assert_eq!(said(&rig), [SENTENCE], "the reply does not talk over it");
    rig.voice_done(6000, Spoke::Finished);
    assert_eq!(said(&rig), [SENTENCE, REPLY], "it is read from its start once the sentence is over");

    // The person stops it, and the call is ready for the second phrase, which goes alone.
    let reply = rig.voice.borrow().last();
    assert!(rig.turns.interrupt(rig.at(8000)).is_none());
    assert_eq!(rig.voice.borrow().stopped, vec![reply], "the reply that is read is stopped");
    assert_eq!(said(&rig), [SENTENCE, REPLY], "nothing is begun again");
    assert!(rig.turns.tick(rig.at(8300)).is_none());
    assert_eq!(rig.mic.borrow().opened.len(), 2);
    let second = phrase(&mut rig, 8300, "run the tests", "Run the tests.");
    assert_eq!(second.text, "Run the tests.", "the sentence of the voice is no part of it");
    rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(12_200));
    for event in &claude_turn("Run the tests.", SECOND_REPLY)[..2] {
        rig.turns.thread_event(7, event, rig.at(12_300));
    }

    // Another voice is tried, and the call ends over it: the voice is stopped, and nothing opens or speaks afterwards.
    assert!(rig.turns.sample(SENTENCE, rig.at(12_400)));
    let sentence = rig.voice.borrow().last();
    rig.turns.end(rig.at(12_600));
    assert!(rig.voice.borrow().stopped.contains(&sentence));
    assert!(!rig.turns.active());
    rig.turns.tick(rig.at(30_000));
    assert_eq!(rig.mic.borrow().opened.len(), 2, "the microphone is not opened again");
    assert_eq!(said(&rig), [SENTENCE, REPLY, SENTENCE], "and nothing is said after the end");
}
