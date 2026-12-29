//! A phrase that was said in full and waits to go, and a person who goes on talking (`machine/goes_on.rs`): what is said while it waits is the rest of one phrase and is sent once with it, the
//! end of a phrase is not taken while a person is speaking, and a microphone that went is told and not begun again as a quiet room is. Run with no devices and a clock that only moves when the
//! test says. A level made by hand is no room and no voice: nothing here says that the numbers hold for a real one.

use super::super::*;
use super::barge::asked;
use super::cut_in::{FRAME, SPEECH, adopt_in, quiet, spoken_over};
use super::fixtures::*;
use crate::speech::{Heard, MIC_GONE};
use std::time::Duration;

/// A hands-free conversation that listens, and the recognizer that it opened.
pub(super) fn listening() -> (Bench, CaptureId) {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Listen);
    let id = b.id();
    (b, id)
}

/// A phrase that the recognizer said in full by itself, so that it waits to go, and the recognizer that was begun for what the person says next.
pub(super) fn waiting() -> (Bench, CaptureId, CaptureId) {
    let (mut b, first) = listening();
    b.at(500, words(first, "open the settings"));
    let fx = b.at(1500, said(first, "Open the settings."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    (b, first, second)
}

pub(super) fn failed(capture: CaptureId, why: &str) -> Input {
    Input::Heard { capture, heard: Heard::Failed(why.into()) }
}

pub(super) fn gone() -> String {
    tr!(MIC_GONE).to_string()
}

/// What a person's voice does to a level, for as long as `ms`.
fn voice(ms: u64) -> Vec<f32> {
    SPEECH.iter().cycle().take((ms / FRAME) as usize).copied().collect()
}

/// What the conversation asked for, and when, while `levels` came a frame apart from `from` on and the clock was looked at after each: the effects with their times, and the time of the last level.
fn beats(b: &mut Bench, id: CaptureId, from: u64, levels: &[f32]) -> (Vec<(u64, Effect)>, u64) {
    let mut asked = Vec::new();
    let mut at = from;
    for each in levels {
        at += FRAME;
        for effect in b.at(at, level(id, *each)).into_iter().chain(b.at(at, Input::Tick)) {
            asked.push((at, effect));
        }
    }
    (asked, at)
}

/// When the first effect that `is` was asked for.
fn when(asked: &[(u64, Effect)], is: impl Fn(&Effect) -> bool) -> Option<u64> {
    asked.iter().find(|(_, effect)| is(effect)).map(|(at, _)| *at)
}

pub(super) fn goes(fx: &[Effect], last: CaptureId, text: &str) -> bool {
    matches!(fx, [Effect::Cancel(id), Effect::Submit { text: sent, .. }] if *id == last && sent == text)
}

// What is said while a phrase waits to go.

#[test]
fn a_hands_free_final_that_comes_by_itself_leaves_a_recognizer_listening_for_what_follows() {
    let (mut b, first) = listening();
    b.at(500, words(first, "open the settings"));
    // The recognizer says its last words by itself, before the quiet that ends a phrase: the phrase waits out its grace period, and the person may go on.
    let fx = b.at(1500, said(first, "Open the settings."));
    let second = b.id();
    assert_ne!(second, first, "a recognizer was begun for what comes after");
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    assert_eq!(b.phase(), Phase::Pending);
    let shown = b.snap(1500);
    assert_eq!((shown.words.as_str(), shown.listening), ("Open the settings.", true), "the phrase is what the strip shows, and the microphone is open");
    // MENDED TO THE NEW FACT: the grace period is counted from the last words (500 ms), so a second of it is left at 1500 ms and not two.
    assert_eq!(shown.grace_left, Some(Duration::from_millis(1000)));
}

#[test]
fn a_final_that_comes_in_the_grace_period_goes_on_listening_and_the_phrase_goes_when_it_would_have() {
    let (mut b, first) = listening();
    b.at(500, words(first, "open the settings"));
    b.at(1700, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    // MENDED TO THE NEW FACT: the phrase has until 2500 ms (2000 ms after its last words), so the final comes at 2000 ms, inside it, and 500 ms are left and not 1200.
    let fx = b.at(2000, said(first, "Open the settings."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    assert_eq!(b.snap(2000).grace_left, Some(Duration::from_millis(500)), "the time that the phrase had is not given again");
    assert!(b.at(2400, Input::Tick).is_empty());
    let fx = b.at(2500, Input::Tick);
    assert!(goes(&fx, second, "Open the settings."), "{fx:?}");
}

#[test]
fn what_is_said_while_a_phrase_waits_to_go_is_one_message_with_it_and_goes_once() {
    let (mut b, _, second) = waiting();
    // More is said in the grace period, to the recognizer that was begun for it: the phrase is taken back from its grace period.
    b.at(2400, words(second, "and the theme"));
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.snap(2400).words, "Open the settings. and the theme");
    assert!(b.at(3500, Input::Tick).is_empty(), "the time that the first phrase had is out, and it does not go: it was taken back");
    // That recognizer says its last by itself too: the same again, over a third.
    let fx = b.at(3600, said(second, "And the theme."));
    let third = b.id();
    assert_eq!(fx, vec![Effect::Cancel(second), Effect::Open { id: third }], "{fx:?}");
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.snap(3600).words, "Open the settings. And the theme.");
    // Nothing more is said: the whole of it goes once, when the grace period of the last words is out.
    // MENDED TO THE NEW FACT: that is 2000 ms after the last words (at 2400 ms), so at 4400 ms, and not 2000 ms after the final came.
    assert!(b.at(4300, Input::Tick).is_empty());
    let fx = b.at(4400, Input::Tick);
    assert!(goes(&fx, third, "Open the settings. And the theme."), "{fx:?}");
    assert!(b.at(9000, Input::Tick).is_empty(), "and it does not go twice");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_second_phrase_that_begins_as_the_grace_period_of_the_first_runs_out_is_waited_for_and_is_one_message_with_it() {
    let (mut b, _, second) = waiting();
    // MENDED TO THE NEW FACT: the first phrase has until 2500 ms (2000 ms after its last words, at 500 ms), so the quiet lasts for 700 ms and not 1700.
    let (fx, at) = beats(&mut b, second, 1500, &quiet(700));
    assert!(fx.is_empty(), "{fx:?}");
    // A person begins to speak a moment before the grace period is out, and the recognizer has made no word of it yet.
    let (fx, at) = beats(&mut b, second, at, &voice(1000));
    assert!(fx.is_empty(), "the phrase does not go while a person speaks over its end: {fx:?}");
    assert!(b.submitted().is_empty());
    b.at(at + 100, words(second, "and the theme"));
    assert_eq!(b.snap(at + 100).words, "Open the settings. and the theme");
    let fx = b.at(at + 600, said(second, "And the theme."));
    let third = b.id();
    assert_eq!(fx, vec![Effect::Cancel(second), Effect::Open { id: third }], "{fx:?}");
    let fx = b.at(at + 2600, Input::Tick);
    assert!(goes(&fx, third, "Open the settings. And the theme."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_recognizer_that_ends_at_once_is_not_gone_on_over() {
    let (mut b, first) = listening();
    b.at(500, words(first, "yes"));
    // It listened for a moment only: that is a fault and no end of what it was asked to hear, and a fault does not become a loop of recognizers.
    let fx = b.at(600, said(first, "Yes."));
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.m.open_capture(), Some(first));
    let fx = b.at(2600, Input::Tick);
    assert!(goes(&fx, first, "Yes."), "{fx:?}");
}

#[test]
fn a_talk_as_long_as_one_may_be_is_not_gone_on_over() {
    let (mut b, first) = listening();
    b.at(54_000, words(first, "a long phrase"));
    let fx = b.at(55_100, said(first, "A long phrase."));
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.phase(), Phase::Pending);
    let fx = b.at(57_100, Input::Tick);
    assert!(goes(&fx, first, "A long phrase."), "{fx:?}");
}

#[test]
fn a_recognizer_that_takes_its_words_back_leaves_the_phrase_that_was_said_in_full_waiting() {
    let (mut b, _, second) = waiting();
    b.at(2000, words(second, "and"));
    assert_eq!(b.phase(), Phase::Listening);
    b.at(2100, words(second, ""));
    assert_eq!(b.phase(), Phase::Pending, "nothing is being said any more: the phrase waits to go");
    assert_eq!(b.snap(2100).words, "Open the settings.");
    let fx = b.at(4100, Input::Tick);
    assert!(goes(&fx, second, "Open the settings."), "{fx:?}");
}

// What comes late, what is cancelled and what fails.

#[test]
fn what_the_first_recognizer_says_after_the_next_was_begun_is_let_go_of_and_counted() {
    let (mut b, first, second) = waiting();
    let before = b.m.ignored();
    assert!(b.at(1600, said(first, "Open the settings and quit.")).is_empty());
    assert!(b.at(1700, words(first, "open the settings and quit")).is_empty());
    assert!(b.at(1800, failed(first, "late")).is_empty());
    assert!(b.at(1900, level(first, 0.9)).is_empty());
    assert!(b.at(2000, Input::MicLost { capture: first, why: "gone".into() }).is_empty());
    assert_eq!(b.m.ignored(), before + 5);
    assert_eq!((b.phase(), b.m.open_capture()), (Phase::Pending, Some(second)), "the phrase that waits is not touched by it");
    let fx = b.at(3500, Input::Tick);
    assert!(goes(&fx, second, "Open the settings."), "{fx:?}");
}

#[test]
fn a_cancel_while_a_phrase_waits_with_a_recognizer_listening_drops_the_whole_of_it() {
    let (mut b, _, second) = waiting();
    b.at(2400, words(second, "and the theme"));
    assert_eq!(b.at(2500, Input::Cancel), vec![Effect::Cancel(second)]);
    assert_eq!((b.phase(), b.snap(2500).armed), (Phase::Idle, false));
    assert!(b.at(2600, said(second, "And the theme.")).is_empty(), "what the recognizer says late is let go of");
    assert!(b.at(9000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty());
}

#[test]
fn what_was_for_something_else_takes_the_whole_talk_with_it() {
    let (mut b, _, second) = waiting();
    assert_eq!(b.at(2000, Input::Overheard { capture: second, interrupt: false }), vec![Effect::Cancel(second)]);
    assert!(b.at(9000, Input::Tick).iter().all(|effect| !matches!(effect, Effect::Submit { .. })));
    assert!(b.submitted().is_empty(), "nothing of a talk that was for something else goes");
}

#[test]
fn a_failure_of_the_recognizer_that_was_begun_does_not_take_the_phrase_that_was_said_in_full() {
    let (mut b, _, second) = waiting();
    assert!(b.at(2000, failed(second, "The recognizer would not go on")).is_empty());
    assert_eq!(b.phase(), Phase::Pending, "the phrase still waits, and the person can still cancel it");
    let fx = b.at(3500, Input::Tick);
    assert!(goes(&fx, second, "Open the settings."), "{fx:?}");
}

#[test]
fn a_microphone_that_goes_while_a_phrase_waits_to_go_keeps_the_phrase_and_is_told() {
    // The Mac says it as a microphone that was lost, and Windows as a failure that has those words.
    let ways: [fn(CaptureId) -> Input; 2] = [|capture| Input::MicLost { capture, why: gone() }, |capture| failed(capture, &gone())];
    for way in ways {
        let (mut b, _, second) = waiting();
        let fx = b.at(2000, way(second));
        // MENDED TO THE NEW FACT: what was said in full is kept for the person and no longer goes over a microphone that went (`keep_what_was_said_in_full`).
        assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
        assert_eq!(b.phase(), Phase::Paused(Pause::Device));
        let shown = b.snap(2000);
        assert_eq!(shown.notice, Some(Notice::Failed(gone())));
        assert_eq!(shown.kept, Some(Kept { text: "Open the settings.".into(), why: KeptWhy::NotSent(Refusal::Declined(gone())) }));
        assert!(b.at(9000, Input::Tick).is_empty(), "nothing is opened in its place");
        assert!(b.submitted().is_empty());
    }
}

#[test]
fn a_microphone_that_went_is_told_and_not_begun_again_as_a_quiet_room_is() {
    let ways: [fn(CaptureId) -> Input; 2] = [|capture| Input::MicLost { capture, why: gone() }, |capture| failed(capture, &gone())];
    for way in ways {
        let (mut b, id) = listening();
        let fx = b.at(3000, way(id));
        assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
        assert_eq!(b.phase(), Phase::Paused(Pause::Device));
        assert_eq!(b.snap(3000).notice, Some(Notice::Failed(gone())), "the person is told what became of the microphone");
        assert!(b.at(3100, Input::Tick).is_empty());
        assert!(b.at(9000, Input::Tick).is_empty(), "no microphone is opened in its place behind the person's back");
    }
}

#[test]
fn asking_to_write_in_the_grace_period_of_a_phrase_that_has_a_recognizer_listening_makes_the_phrase_text() {
    let (mut b, _, second) = waiting();
    assert_eq!(b.at(2000, Input::Edit), vec![Effect::Cancel(second)]);
    assert_eq!(b.phase(), Phase::Editing);
    assert_eq!(b.snap(2000).message.as_deref(), Some("Open the settings."));
    assert!(b.at(9000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty(), "the message is the person's to send");
}

// The voice that comes back, and a person who cuts it short.

#[test]
fn the_replys_own_words_that_the_recognizer_ends_by_itself_are_not_gone_on_over() {
    // Exercise the cancellable countdown with a grace longer than the endpoint.
    let mut b = Bench::new(Config { timing: long_grace_config().timing, ..asked() });
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "the build is green all of it"));
    b.at(at + 1400, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    let fx = b.at(at + 2000, said(talk, "The build is green. All of it."));
    assert!(fx.is_empty(), "the voice that came back in the microphone is not listened over: {fx:?}");
    assert_eq!(b.at(at + 3500, Input::Tick), vec![Effect::Cancel(talk)]);
    let shown = b.snap(at + 3500);
    assert_eq!((shown.notice, shown.cut_in), (Some(Notice::Echo), CutIn::Held(Limit::Leaks)), "and what was told for a person was the voice");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn what_a_cut_began_goes_on_over_another_recognizer_and_cutting_in_stays_on() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests first"));
    let fx = b.at(at + 1500, said(talk, "Wait, run the tests first."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(talk), Effect::Open { id: second }], "{fx:?}");
    assert_eq!(b.snap(at + 1500).cut_in, CutIn::On(Way::Isolated), "what was told for a person was one");
    b.at(at + 2500, words(second, "and the lint"));
    let fx = b.at(at + 3000, said(second, "And the lint."));
    let third = b.id();
    assert_eq!(fx, vec![Effect::Cancel(second), Effect::Open { id: third }], "{fx:?}");
    let fx = b.at(at + 5000, Input::Tick);
    assert!(goes(&fx, third, "Wait, run the tests first. And the lint."), "{fx:?}");
    assert_eq!(b.submitted().len(), 2, "the turn before the reply, and the one phrase");
}

// The end of a phrase is not taken while a person speaks.

/// A phrase that waited for the quiet that ends it, in a room with no sound in it, and the time of the last level that was given.
fn pending_in_a_quiet_room() -> (Bench, CaptureId, u64) {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    // MENDED TO THE NEW FACT: the phrase has until 2500 ms (2000 ms after its last words), so the room is quiet until 2000 ms, where the phrase is shown and still waits, and not until 3000 ms.
    let (fx, at) = beats(&mut b, id, 0, &quiet(2000));
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.phase(), Phase::Pending);
    (b, id, at)
}

#[test]
fn a_person_who_goes_on_speaking_as_the_phrase_would_go_is_not_cut_off() {
    let (mut b, id, at) = pending_in_a_quiet_room();
    // The grace period is out about now; the recognizer has no word of what the person says next yet.
    let (fx, ends) = beats(&mut b, id, at, &voice(2000));
    assert!(fx.is_empty(), "nothing goes while a person speaks: {fx:?}");
    let (fx, last) = beats(&mut b, id, ends, &quiet(3500));
    let stop = when(&fx, |effect| *effect == Effect::Stop(id)).expect("the phrase goes when they are done");
    assert!(stop >= ends + 1500 && stop <= ends + 3500, "the grace period is counted from their last sound: {stop} after {ends}");
    let fx = b.at(last + 100, said(id, "Open the settings and more."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and more."), "{fx:?}");
}

#[test]
fn a_sound_that_goes_on_and_is_no_ones_words_holds_the_phrase_for_a_while_only() {
    let (mut b, id, at) = pending_in_a_quiet_room();
    // Something that sounds like speech and is made out as no word goes on for a quarter of a minute.
    let (fx, _) = beats(&mut b, id, at, &voice(15_000));
    let stop = when(&fx, |effect| *effect == Effect::Stop(id)).expect("a sound that is no one's words does not hold a phrase for ever");
    assert!(stop > 4000 && stop <= 10_000, "{stop}");
}

#[test]
fn a_steady_hum_is_the_room_and_holds_nothing() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    let (fx, _) = beats(&mut b, id, 0, &[0.4; 150]);
    let stop = when(&fx, |effect| *effect == Effect::Stop(id)).expect("the phrase goes");
    assert!(stop <= 4600, "{stop}");
}

#[test]
fn a_quiet_room_holds_nothing_and_the_phrase_goes_at_its_time() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    let (fx, _) = beats(&mut b, id, 0, &quiet(6000));
    let stop = when(&fx, |effect| *effect == Effect::Stop(id)).expect("the phrase goes");
    // MENDED TO THE NEW FACT: the quiet that ends a phrase (1.2 s) is inside its grace period (2 s), which is counted from the last words, so the phrase goes 2 s after them to the beat of the clock,
    // and not 3.2 s after them. Not before either: the person has the whole of it.
    assert!(stop <= 500 + 2000 + 2 * FRAME, "{stop}");
    assert!(stop >= 500 + 2000, "{stop}");
}
