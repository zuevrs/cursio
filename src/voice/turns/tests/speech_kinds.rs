//! What a conversation does when the voice is asked for two things in turn: a sentence that the person asked to hear it by (`Input::Sample`), and what a helper of the Thread's agent has to tell
//! (`Input::Announce`). There is one speech at a time and one microphone: what is not said waits or is let go of, a pause is never left by either of them, and what the person stops is stopped
//! for good. The order of it is run on the machine alone (`Bench`).

use super::fixtures::*;
use super::super::*;

const SENTENCE: &str = "This is how I sound.";

fn announce(key: u64, text: &str) -> Input {
    Input::Announce { key, text: text.into() }
}

fn sample(text: &str) -> Input {
    Input::Sample { text: text.into() }
}

/// Every speech that these effects ask for, with its words, in the order they were asked.
fn speeches(fx: &[Effect]) -> Vec<(SpeechId, String)> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Speak { id, text } => Some((*id, text.clone())),
            _ => None,
        })
        .collect()
}

/// The one speech that these effects ask for: more or fewer is a fault of the conversation.
fn one(fx: &[Effect]) -> (SpeechId, String) {
    let mut all = speeches(fx);
    assert_eq!(all.len(), 1, "one thing was to be said: {fx:?}");
    all.remove(0)
}

/// Everything that the conversation asked to be said so far.
fn said_so_far(b: &Bench) -> Vec<String> {
    speeches(&b.log).into_iter().map(|(_, text)| text).collect()
}

fn finished(b: &mut Bench, ms: u64, id: SpeechId) -> Vec<Effect> {
    b.at(ms, Input::Spoke { speech: id, how: Spoke::Finished })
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
fn what_a_helper_tells_while_a_sentence_is_said_waits_for_its_end_and_is_never_said_over_it() {
    let mut b = Bench::new(Config::default());
    let (sentence, text) = one(&b.at(100, sample(SENTENCE)));
    assert_eq!(text, SENTENCE);
    assert!(b.at(200, announce(1, "builder is done")).is_empty(), "the voice is not over itself");
    assert_eq!(b.phase(), Phase::Speaking);
    let (_, text) = one(&finished(&mut b, 1500, sentence));
    assert_eq!(text, "builder is done", "and it is said when the sentence is over");
    assert_eq!(said_so_far(&b), [SENTENCE, "builder is done"]);
}

#[test]
fn a_sentence_asked_for_while_a_helper_is_told_takes_its_place_and_what_was_told_is_let_go_of() {
    let mut b = Bench::new(Config::default());
    let (told, _) = one(&b.at(100, announce(1, "builder is done")));
    let fx = b.at(200, sample(SENTENCE));
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == told)), "one voice at a time: {fx:?}");
    let (sentence, text) = one(&fx);
    assert_eq!(text, SENTENCE);
    assert!(!b.snap(200).reply_held, "what a helper told is no reply: it is not put aside to be read again");
    assert!(finished(&mut b, 1600, sentence).is_empty(), "and it is not said again when the sentence is over");
    assert_eq!(said_so_far(&b), ["builder is done", SENTENCE]);
    assert_eq!(b.phase(), Phase::Idle);
}

#[test]
fn a_pause_is_not_left_by_a_sentence_and_no_helper_speaks_over_one() {
    let mut b = Bench::new(Config::default());
    b.at(100, Input::Pause);
    assert_eq!(b.phase(), Phase::Paused(Pause::Person));
    assert!(b.at(200, announce(1, "builder is done")).is_empty(), "a conversation that stands still says nothing of its helpers");
    // Explicit resume now gates previews too, as in Turns::sample.
    assert!(!b.m.can_sample());
    assert!(b.at(300, sample(SENTENCE)).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Person), "a sentence of the voice is no going on");
    assert!(b.at(400, announce(2, "tester needs you")).is_empty(), "and no helper speaks over it");
    assert!(b.at(1500, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Person), "the pause stands after the sentence, and nothing opens the microphone");
    assert!(b.at(1600, Input::Tick).is_empty());
    assert!(said_so_far(&b).is_empty());
    assert!(b.at(1700, Input::Resume).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    let (sentence, _) = one(&b.at(1800, sample(SENTENCE)));
    assert!(finished(&mut b, 3000, sentence).is_empty());
    assert_eq!(said_so_far(&b), [SENTENCE]);
}

#[test]
fn a_mute_stops_what_a_helper_tells_and_leaves_alone_a_sentence_that_the_person_asked_for() {
    let mut b = Bench::new(Config::default());
    let (sentence, _) = one(&b.at(100, sample(SENTENCE)));
    assert!(b.at(150, announce(1, "builder is done")).is_empty(), "it waits for the sentence");
    let fx = b.at(200, Input::Mute(true));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Silence(_))), "a mute is the microphone's: the sentence is said to its end: {fx:?}");
    assert_eq!(b.snap(200).saying.as_deref(), Some(SENTENCE));
    assert!(finished(&mut b, 1500, sentence).is_empty(), "and what waited of the helpers' was let go of by the mute");
    assert_eq!(said_so_far(&b), [SENTENCE]);
}

#[test]
fn a_reply_waits_for_a_sentence_and_is_said_before_what_a_helper_told_in_the_meantime() {
    let (mut b, turn) = waiting();
    let (sentence, _) = one(&b.at(1200, sample(SENTENCE)));
    assert!(b.at(1250, announce(1, "builder is done")).is_empty(), "the voice is not over itself");
    let fx = b.at(1300, Input::Saw(Seen::Replied { turn, text: "Started the checks.".into() }));
    assert!(fx.is_empty(), "nor is it over the sentence: {fx:?}");
    assert!(b.snap(1300).reply_held, "the reply is kept for when the voice is quiet");
    let (reply, text) = one(&finished(&mut b, 2500, sentence));
    assert_eq!(text, "Started the checks.", "what the person waited for goes first");
    let (_, text) = one(&finished(&mut b, 4000, reply));
    assert_eq!(text, "builder is done", "and what the helper told after it");
}

#[test]
fn stopping_the_voice_over_a_sentence_is_for_good_and_what_waited_of_the_helpers_is_not_said_after_it() {
    let mut b = Bench::new(Config::default());
    let (sentence, _) = one(&b.at(100, sample(SENTENCE)));
    assert!(b.at(200, announce(1, "builder is done")).is_empty(), "it waits for the sentence");
    let fx = b.at(300, Input::Interrupt);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(live) if *live == sentence)), "{fx:?}");
    assert!(speeches(&fx).is_empty(), "the person asked for quiet: {fx:?}");
    assert!(b.at(900, Input::Tick).is_empty());
    assert_eq!(said_so_far(&b), [SENTENCE]);
    assert_eq!(b.phase(), Phase::Idle);
}
