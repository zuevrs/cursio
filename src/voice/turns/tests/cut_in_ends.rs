//! What a conversation that lets a person speak over the voice does where it ends, when the system stops saying where the voice goes, when the word is a short one, and when the person
//! presses the button instead. A stand-in is no device, no room and no person: nothing here says that it holds with a real microphone, a real voice or a real headset.

use super::barge::{asked, on, speaking, speaking_with, stage, watch_in};
use super::cut_in::{SPEECH, adopt_in, feed, quiet, spoken_over, watching};
use super::fixtures::*;
use super::super::barge::offered;
use super::super::*;
use crate::speech::Heard;

#[test]
fn a_conversation_that_nobody_set_up_ships_with_no_one_cutting_in_by_speaking() {
    // A person who said nothing gets what was proven, which is nothing in this build. Mended with the list of what was proven (`barge`), and not before.
    let config = Config::default();
    assert_eq!(config.interrupt_by_voice, offered(config.platform, config.proven));
    assert!(config.proven.is_empty());
    assert!(!config.interrupt_by_voice);
    let mut b = Bench::new(Config { hands_free: true, ..Config::default() });
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    assert_eq!(watch_in(&fx), None, "the microphone is shut while the voice is said, as it always was");
    assert!(!b.m.wants_sound(), "and the route is not even asked for");
    assert_eq!(b.snap(5100).cut_in, CutIn::Off, "and nothing is said of it");
}

#[test]
fn ending_the_conversation_shuts_the_voice_and_the_watch_in_the_same_step_whatever_ends_it() {
    for (how, end) in [("the person", Input::End), ("the window", Input::Quit), ("the Thread", Input::ThreadClosed)] {
        let mut b = Bench::new(asked());
        let (voice, fx) = speaking(&mut b, on(Route::Headphones));
        let watch = watch_in(&fx).expect("a watch");
        let (_, at) = feed(&mut b, watch, 5000, &quiet(500));
        assert_eq!(b.at(at + 100, end), vec![Effect::Silence(voice), Effect::Unwatch(watch)], "{how}");
        assert!(matches!(b.phase(), Phase::Ended(_)), "{how}");
        assert_eq!((b.m.watching(), b.m.wants_sound()), (None, false), "{how}: nothing is watched and the route is no longer asked for");
        // A person who speaks after the end, and what the voice and the system say late, change nothing: no one is told apart, nothing is cut, no watch is opened again.
        let (late, at) = feed(&mut b, watch, at + 100, &SPEECH);
        assert!(late.is_empty(), "{how}: {late:?}");
        assert!(b.at(at + 100, Input::Spoke { speech: voice, how: Spoke::Cut }).is_empty(), "{how}");
        assert!(b.at(at + 200, Input::Sound(on(Route::Headset))).is_empty(), "{how}");
        assert_eq!(b.m.onsets(), 0, "{how}");
    }
}

#[test]
fn the_system_going_to_sleep_or_hands_free_being_switched_off_shuts_the_watch_in_the_same_step() {
    for (what, input, voice_is_cut) in [("sleep", Input::Sleep, true), ("hands-free off", Input::HandsFree(false), false)] {
        let mut b = Bench::new(asked());
        let (voice, fx) = speaking(&mut b, on(Route::Headphones));
        let watch = watch_in(&fx).expect("a watch");
        let mut shut = if voice_is_cut { vec![Effect::Silence(voice)] } else { Vec::new() };
        shut.push(Effect::Unwatch(watch));
        assert_eq!(b.at(6000, input), shut, "{what}");
        assert!(b.at(6100, Input::Heard { capture: watch, heard: Heard::Level(0.9) }).is_empty(), "{what}: what the watch says late is let go of");
    }
}

#[test]
fn ending_the_conversation_over_a_talk_that_a_cut_began_cancels_it_and_sends_nothing() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests first"));
    assert_eq!(b.at(at + 200, Input::End), vec![Effect::Cancel(talk)]);
    assert_eq!(b.m.open_capture(), None);
    assert!(b.at(at + 300, said(talk, "Wait, run the tests first.")).is_empty(), "what the recognizer says late is let go of");
    assert_eq!(b.submitted().len(), 1, "only the turn that was said before the reply: what was said over the voice is not sent by an end");
}

#[test]
fn ending_the_conversation_through_the_devices_leaves_no_microphone_open_and_the_voice_stopped() {
    let mut s = stage(asked(), Route::Headset);
    s.speaking();
    let watch = *s.watches.borrow().opened.last().expect("a watch");
    s.rig.turns.end(s.rig.at(6000));
    assert_eq!(s.watches.borrow().shut, vec![watch], "the port is told to shut the watch, once");
    assert_eq!(s.rig.voice.borrow().stopped.len(), 1, "and the voice to stop");
    assert!(!s.rig.turns.active());
    // Whatever the microphone and the route say after that, nothing is opened or handed on.
    s.route.set(Route::Headphones);
    s.rig.mic.borrow_mut().events.push(MicEvent::Heard(watch, Heard::Level(0.9)));
    s.rig.turns.tick(s.rig.at(6100));
    assert_eq!(s.watches.borrow().opened, vec![watch]);
    assert!(s.watches.borrow().adopted.is_empty());
}

#[test]
fn a_window_that_goes_while_the_watch_is_open_shuts_it() {
    let mut s = stage(asked(), Route::Headset);
    s.speaking();
    let watches = s.watches.clone();
    let watch = *watches.borrow().opened.last().expect("a watch");
    drop(s);
    assert_eq!(watches.borrow().shut, vec![watch]);
}

/// Three ways that cutting in was shut for the route, with the time of the last step and what the strip then says.
fn shut_three_ways() -> Vec<(&'static str, Bench, u64, CutIn)> {
    // The voice is in the microphone from the start.
    let mut leaks = Bench::new(asked());
    let (id, opened) = watching(&mut leaks);
    let (_, at) = feed(&mut leaks, id, opened, &SPEECH.repeat(2));
    // A cut that no words follow.
    let mut mistook = Bench::new(asked());
    let (_, _, _, cut) = spoken_over(&mut mistook);
    mistook.at(cut + 3100, Input::Tick);
    // A microphone that gives no level.
    let mut dead = Bench::new(asked());
    let (_, opened) = watching(&mut dead);
    dead.at(opened + 1600, Input::Tick);
    vec![
        ("the voice leaks", leaks, at, CutIn::Held(Limit::Leaks)),
        ("the cut was for no one", mistook, cut + 3100, CutIn::Held(Limit::Mistook)),
        ("the microphone is dead", dead, opened + 1600, CutIn::Held(Limit::Mic(String::new()))),
    ]
}

#[test]
fn a_reading_that_names_no_route_never_lifts_what_shut_cutting_in_and_another_route_does() {
    for (why, mut b, at, shut) in shut_three_ways() {
        assert_eq!(b.snap(at).cut_in, shut, "{why}");
        // The system does not answer for a moment, and then names the same route again: it is no other route, so no watch is opened for it and the same is said.
        assert!(b.at(at + 100, Input::Sound(on(Route::Unknown))).is_empty(), "{why}");
        let fx = b.at(at + 200, Input::Sound(on(Route::Headphones)));
        assert_eq!(watch_in(&fx), None, "{why}: {fx:?}");
        assert_eq!(b.snap(at + 200).cut_in, shut, "{why}");
        // A route that is another one gives it another chance, even when a reading that named none came between.
        b.at(at + 300, Input::Sound(on(Route::Unknown)));
        b.at(at + 400, Input::Sound(on(Route::Headset)));
        // Mended to the new fact: a device that is both the output and the input is a way of its own, and the test's list holds it.
        assert_eq!(b.snap(at + 400).cut_in, CutIn::On(Way::Headset), "{why}");
    }
}

#[test]
fn the_route_that_goes_unnamed_shuts_the_watch_at_once_and_a_route_that_is_named_again_opens_a_new_one() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headphones));
    let first = watch_in(&fx).expect("a watch");
    assert_eq!(b.at(6000, Input::Sound(on(Route::Unknown))), vec![Effect::Unwatch(first)], "no answer is no evidence that the voice stays out of the microphone");
    assert_eq!(b.snap(6000).cut_in, CutIn::Held(Limit::UnknownRoute));
    let fx = b.at(6100, Input::Sound(on(Route::Headphones)));
    assert_ne!(watch_in(&fx).expect("a new watch"), first, "with a settling of its own, and the old one stays let go of");
    assert!(b.at(6200, Input::Heard { capture: first, heard: Heard::Level(0.9) }).is_empty());
}

#[test]
fn a_short_word_over_the_voice_cuts_it_and_goes_whole_even_when_the_reply_had_the_word() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking_with(&mut b, on(Route::Headphones), "I will stop the build now. It is green.");
    let watch = watch_in(&fx).expect("a watch");
    let (_, at) = feed(&mut b, watch, 5000, &quiet(1000));
    // About half a second of speech, which is one short word.
    let (fx, at) = feed(&mut b, watch, at, &SPEECH[..8]);
    let [Effect::Silence(silenced), Effect::Adopt { id: talk, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(*silenced, voice);
    b.at(at + 100, words(*talk, "stop"));
    b.at(at + 1400, Input::Tick);
    assert_eq!(b.submitted().len(), 1, "nothing goes while the phrase waits out its grace");
    b.at(at + 3500, Input::Tick);
    let fx = b.at(at + 3600, said(*talk, "Stop."));
    let [Effect::Submit { text, .. }] = &fx[..] else { panic!("a word that is also in the reply is not the reply's echo: {fx:?}") };
    assert_eq!(text, "Stop.");
    assert_eq!(b.snap(at + 3600).notice, None);
    assert_eq!(b.snap(at + 3600).cut_in, CutIn::On(Way::Isolated), "words came, so it was a person");
    assert_eq!(b.log.iter().filter(|effect| matches!(effect, Effect::Speak { .. })).count(), 1, "the voice that was cut is not said again");
}

#[test]
fn a_sound_too_short_to_be_a_person_leaves_the_voice_on_and_the_button_cuts_it_and_nothing_else() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headphones));
    let watch = watch_in(&fx).expect("a watch");
    let (_, at) = feed(&mut b, watch, 5000, &quiet(1000));
    let (fx, at) = feed(&mut b, watch, at, &SPEECH[..2]);
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!((b.phase(), b.m.watching()), (Phase::Speaking, Some(watch)), "the voice goes on");
    // The button is the way, and it stops the voice and nothing else: the watch is shut with it, and nothing is sent or disarmed.
    assert_eq!(b.at(at + 500, Input::Interrupt), vec![Effect::Silence(voice), Effect::Unwatch(watch)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.submitted().len(), 1);
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Disarm)));
    assert_eq!(b.m.onsets(), 0);
}

#[test]
fn the_button_cuts_the_voice_through_the_devices_where_no_route_can_be_read() {
    // The route is not known: the watch is never opened, and the button still stops the voice.
    let mut s = stage(asked(), Route::Unknown);
    s.speaking();
    assert!(s.watches.borrow().opened.is_empty());
    let voice = s.rig.voice.borrow().last();
    s.rig.turns.interrupt(s.rig.at(5200));
    assert_eq!(s.rig.voice.borrow().stopped, vec![voice]);
    assert_eq!(s.rig.snap(5200).phase, Phase::Idle);
}
