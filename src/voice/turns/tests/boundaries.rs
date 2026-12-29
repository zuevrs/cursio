//! Where a voice stops and where a conversation goes on, measured on the synthetic room (`acoustic`) and with stand-ins for the devices: how long after a person begins to speak the voice
//! is cut, that the microphone is handed on in that very step, and that nothing that guards a conversation is shortened or loosened to show it: with nobody speaking, a conversation that may be
//! cut in on does what one that may not does, to the millisecond, but for the microphone that is open for the level. These are the times of a model on a quiet machine and no more. How long it takes on a
//! real headset in a real room is a thing to measure on one (and the numbers of the guard are a first guess until it is).

use super::acoustic::{Din, Outcome, Scene, THEIR_WORDS, TIGHT, run_with};
use super::barge::{asked, stage};
use super::cut_in::{FRAME, SPEECH, quiet};
use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;
use std::time::Duration;

/// A conversation as it ships (cutting in not asked for), in the same hands-free setting.
fn as_it_ships() -> Config {
    Config { interrupt_by_voice: false, ..asked() }
}

/// What the conversation asked for, in order and in time, without what only the open microphone is for and without the numbers, which count the watch too.
fn without_the_watch(out: &Outcome) -> Vec<(u64, String)> {
    out.timeline
        .iter()
        .filter(|(_, effect)| !matches!(effect, Effect::Watch { .. } | Effect::Unwatch(_)))
        .map(|(at, effect)| {
            let said = match effect {
                Effect::Open { .. } => "open".to_string(),
                Effect::Stop(_) => "stop".to_string(),
                Effect::Cancel(_) => "cancel".to_string(),
                Effect::Submit { text, .. } => format!("submit {text}"),
                Effect::Speak { text, .. } => format!("speak {text}"),
                Effect::Silence(_) => "silence".to_string(),
                Effect::Disarm => "disarm".to_string(),
                other => format!("{other:?}"),
            };
            (*at, said)
        })
        .collect()
}

#[test]
fn the_voice_is_cut_within_a_second_of_the_first_sound_and_the_microphone_is_handed_on_in_the_same_step() {
    // The new confirmation window starts at 100 ms.
    let begins = 6500;
    let mut slowest = 0;
    for loudness in [0.06, 0.09, 0.12, 0.2] {
        for leak in [TIGHT, 0.03] {
            let out = run_with(&Scene::through(Route::Headset, leak).person(begins, begins + 2500, loudness), asked());
            let (cut, preroll) = out.cut.unwrap_or_else(|| panic!("loudness {loudness}, leak {leak}: not cut: {out:?}"));
            let after = cut - begins;
            assert!((100..=800).contains(&after), "loudness {loudness}, leak {leak}: cut {after} ms after the first sound");
            assert!(preroll >= Duration::from_millis(after), "{preroll:?} reaches back to the first sound");
            slowest = slowest.max(after);
            // The voice is stopped and the microphone is handed on in one step, in this order, and nothing is asked for between.
            let at: Vec<usize> = (0..out.timeline.len()).filter(|i| matches!(out.timeline[*i].1, Effect::Silence(_))).collect();
            let [silence] = at[..] else { panic!("{:?}", out.timeline) };
            assert!(matches!(out.timeline[silence + 1].1, Effect::Adopt { .. }));
            assert_eq!(out.timeline[silence].0, out.timeline[silence + 1].0, "the same step");
        }
    }
    assert!(slowest < 800, "{slowest}");
}

#[test]
fn a_conversation_that_did_not_ask_for_it_is_not_changed_by_a_person_who_speaks_over_the_voice() {
    let scene = Scene::through(Route::Headset, TIGHT).person(6500, 9000, 0.12);
    let out = run_with(&scene, as_it_ships());
    assert_eq!((out.silenced, out.adopted, out.watched_ms), (0, 0, 0), "{out:?}");
    assert_eq!(out.cut, None);
    assert_eq!((out.spoken, out.sent.len()), (1, 1));
}

#[test]
fn with_nobody_speaking_a_conversation_that_may_be_cut_in_on_does_what_one_that_may_not_does_to_the_millisecond() {
    for (name, scene) in [
        ("the voice alone", Scene::through(Route::Headset, TIGHT)),
        ("typing", Scene::through(Route::Headset, TIGHT).with(Din::Typing { from: 1500, to: 6000 })),
        ("a door", Scene::through(Route::Headset, TIGHT).with(Din::Door { at: 3000 })),
        ("loudspeakers", Scene::through(Route::Speakers, 0.4)),
    ] {
        let on = run_with(&scene, asked());
        let off = run_with(&scene, as_it_ships());
        assert!(!on.timeline.is_empty() && !off.timeline.is_empty(), "{name}");
        assert_eq!(without_the_watch(&on), without_the_watch(&off), "{name}: the same asks, at the same times");
        assert_eq!((on.sent, on.spoken), (off.sent, off.spoken), "{name}");
    }
}

#[test]
fn a_phrase_that_a_cut_began_waits_exactly_as_long_as_one_that_hands_free_began_by_itself() {
    // From the last word that the recognizer gave to the moment that the words go: the grace period, with the quiet that ends a phrase inside it. A cut changes neither.
    let timing = Timing::default();
    let mut normal = Bench::new(asked());
    normal.at(0, Input::Listen);
    let capture = normal.id();
    normal.at(500, words(capture, "run the tests first"));
    let gone_normally = {
        let mut at = 500;
        loop {
            at += 100;
            let fx = normal.at(at, Input::Tick);
            if fx.iter().any(|effect| matches!(effect, Effect::Stop(_))) {
                break at - 500;
            }
            assert!(at < 10_000);
        }
    };
    let mut cut = Bench::new(asked());
    let (_, _, fx, at) = super::cut_in::spoken_over(&mut cut);
    let (talk, _) = super::cut_in::adopt_in(&fx).expect("a talk");
    cut.at(at + 100, words(talk, "run the tests first"));
    let gone_after_a_cut = {
        let mut now = at + 100;
        loop {
            now += 100;
            let fx = cut.at(now, Input::Tick);
            if fx.iter().any(|effect| matches!(effect, Effect::Stop(_))) {
                break now - (at + 100);
            }
            assert!(now < at + 10_000);
        }
    };
    assert_eq!(gone_normally, gone_after_a_cut, "a cut does not shorten the wait before the words go");
    // MENDED TO THE NEW FACT: the quiet that ends a phrase is inside the grace period, which is counted from the last words, so the wait is the grace period alone and not the two one after the other.
    let wait = timing.grace.as_millis() as u64;
    assert!(gone_normally >= wait && gone_normally <= wait + 100, "{gone_normally} ms for a wait of {wait} ms");
}

#[test]
fn through_the_devices_the_voice_is_stopped_and_the_microphone_handed_on_in_one_beat() {
    let mut s = stage(asked(), Route::Headset);
    s.speaking();
    let watch = *s.watches.borrow().opened.last().expect("a watch");
    let mut at = 4000;
    let mut cut_at = None;
    for level in quiet(1000).into_iter().chain(SPEECH) {
        at += FRAME;
        s.rig.mic.borrow_mut().events.push(MicEvent::Heard(watch, Heard::Level(level)));
        s.rig.turns.tick(s.rig.at(at));
        let stopped = s.rig.voice.borrow().stopped.len();
        let adopted = s.watches.borrow().adopted.len();
        assert_eq!(stopped, adopted, "the voice is never stopped without the microphone being handed on, nor the other way round");
        if stopped == 1 {
            cut_at.get_or_insert(at);
        }
    }
    let cut_at = cut_at.expect("it was cut");
    assert!((100..=800).contains(&(cut_at - 4000 - 1000)), "{cut_at}");
}

#[test]
fn an_unproven_way_never_opens_a_microphone_through_the_devices_either() {
    let mut s = stage(Config { proven: &[], ..asked() }, Route::Headset);
    s.speaking();
    assert!(s.watches.borrow().opened.is_empty(), "nothing was tried on real equipment: no microphone is opened");
    // A person speaks over the voice all the same: nobody is listening, so nothing is heard and nothing is cut.
    let mut at = 4000;
    for _ in 0..(quiet(1000).len() + SPEECH.len()) {
        at += FRAME;
        s.rig.turns.tick(s.rig.at(at));
    }
    assert!(s.rig.voice.borrow().stopped.is_empty());
    // Mended to the new fact: a device that is both the output and the input is held back as a way of its own.
    assert_eq!(s.rig.snap(at).cut_in, CutIn::Held(Limit::NotProven(Way::Headset)));
}

#[test]
fn what_the_person_says_after_a_cut_is_the_same_words_a_stand_in_recognizer_was_given() {
    // The scene's person says one thing; what goes to the Thread is that and nothing of the voice.
    let out = run_with(&Scene::through(Route::Headset, TIGHT).person(6500, 9000, 0.12), asked());
    assert_eq!(out.sent.last().map(String::as_str), Some(THEIR_WORDS));
    assert!(!out.sent.iter().any(|text| text.contains("build is green")), "none of the reply is sent back as the person's: {:?}", out.sent);
}
