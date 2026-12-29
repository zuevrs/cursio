//! A person who may cut in by speaking also types, presses the button, mutes, pauses, changes the Thread and is asked a question by the agent. Each of those is run here against a
//! conversation that has a watch open or a talk that a cut began, with stand-ins for the devices: what it takes from the person, what it leaves alone, and that nothing is said again, sent
//! by mistake or answered on the person's behalf. A stand-in is no person and no keyboard: this says what the conversation does, not how it feels to use.

use super::barge::{asked, on, speaking, watch_in};
use super::cut_in::{SPEECH, adopt_in, feed, quiet, spoken_over, watching};
use super::fixtures::*;
use super::super::*;
use crate::speech::Heard;

/// How many times the reply was said over the whole run.
fn said_times(b: &Bench) -> usize {
    b.log.iter().filter(|effect| matches!(effect, Effect::Speak { .. })).count()
}

#[test]
fn a_person_who_cuts_in_and_goes_to_the_keyboard_ends_the_talk_with_nothing_sent_and_nothing_left_listening() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait"));
    assert_eq!(b.at(at + 200, Input::Cancel), vec![Effect::Cancel(talk)]);
    assert_eq!(b.phase(), Phase::Idle);
    let shown = b.snap(at + 200);
    assert!(!shown.armed && !shown.listening, "hands-free is off until it is asked for again");
    assert!(b.at(at + 5000, Input::Tick).is_empty(), "nothing opens by itself: not a talk, not a watch");
    assert_eq!(b.m.watching(), None);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn dictation_taking_the_microphone_from_a_talk_that_a_cut_began_drops_it_and_sends_nothing() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the"));
    assert_eq!(b.at(at + 200, Input::MicTaken(true)), vec![Effect::Cancel(talk)]);
    assert_eq!(b.snap(at + 200).notice, Some(Notice::MicTaken));
    assert!(b.at(at + 300, said(talk, "Wait, run the tests.")).is_empty(), "what the recognizer says late is let go of");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn the_button_and_a_voice_at_the_same_moment_cut_the_voice_once_and_the_late_one_is_let_go_of() {
    // The button first: the voice stops, the microphone is shut in the same step, and what the person says on top of it comes to a watch that is gone.
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headset));
    let watch = watch_in(&fx).expect("a watch");
    let (_, at) = feed(&mut b, watch, 5000, &quiet(1000));
    // A rising third frame can confirm speech, so press just before it arrives.
    let (start, late) = SPEECH.split_at(2);
    let (_, at) = feed(&mut b, watch, at, start);
    let fx = b.at(at + 10, Input::Interrupt);
    assert_eq!(fx, vec![Effect::Silence(voice), Effect::Unwatch(watch)]);
    let before = b.m.ignored();
    let (fx, _) = feed(&mut b, watch, at + 10, late);
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.m.ignored(), before + late.len() as u32);
    assert_eq!((b.m.onsets(), b.phase()), (0, Phase::Idle));

    // The voice first: the button that comes after finds a talk and no voice, and touches nothing.
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    assert!(b.at(at + 10, Input::Interrupt).is_empty());
    assert_eq!((b.phase(), b.m.open_capture()), (Phase::Listening, Some(talk)));
}

#[test]
fn a_headset_that_is_plugged_and_unplugged_again_and_again_leaves_one_microphone_open_and_the_voice_alone() {
    let mut b = Bench::new(asked());
    let (_, fx) = speaking(&mut b, on(Route::Headset));
    let mut open = watch_in(&fx);
    for flap in 0..10u64 {
        let out = b.at(5100 + flap * 100, Input::Sound(on(Route::Speakers)));
        assert_eq!(out, vec![Effect::Unwatch(open.take().expect("it was open"))]);
        open = watch_in(&b.at(5150 + flap * 100, Input::Sound(on(Route::Headset))));
        assert!(open.is_some());
    }
    assert_eq!(b.m.watching(), open);
    let count = |wanted: fn(&Effect) -> bool| b.log.iter().filter(|effect| wanted(effect)).count();
    assert_eq!((count(|e| matches!(e, Effect::Watch { .. })), count(|e| matches!(e, Effect::Unwatch(_)))), (11, 10));
    assert_eq!((count(|e| matches!(e, Effect::Silence(_))), said_times(&b), b.phase()), (0, 1, Phase::Speaking));
}

#[test]
fn muting_or_pausing_during_a_talk_that_a_cut_began_drops_it_and_the_cut_reply_is_not_said_again() {
    for (name, input) in [("mute", Input::Mute(true)), ("pause", Input::Pause)] {
        let mut b = Bench::new(asked());
        let (_, _, fx, at) = spoken_over(&mut b);
        let (talk, _) = adopt_in(&fx).expect("a talk");
        b.at(at + 100, words(talk, "wait"));
        assert_eq!(b.at(at + 200, input), vec![Effect::Cancel(talk)], "{name}");
        assert!(b.at(at + 300, said(talk, "Wait.")).is_empty(), "{name}");
        b.at(at + 400, Input::Mute(false));
        b.at(at + 500, Input::Resume);
        b.at(at + 30_000, Input::Tick);
        assert_eq!(said_times(&b), 1, "{name}: the reply that was cut short is never said again");
        assert_eq!(b.submitted().len(), 1, "{name}");
    }
}

#[test]
fn a_thread_that_is_replaced_during_a_talk_that_a_cut_began_drops_it_and_nothing_goes_to_the_new_one() {
    let mut b = Bench::new(asked());
    let (_, _, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests"));
    let other = Look { binding: Some(Binding { generation: 2, ..binding(Agent::Claude) }), facts: Facts::open() };
    let fx = b.at(at + 200, Input::Look(other));
    assert!(fx.contains(&Effect::Cancel(talk)), "{fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert!(b.at(at + 300, said(talk, "Wait, run the tests.")).is_empty());
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(b.m.watching(), None);
}

#[test]
fn while_the_agent_asks_for_approval_no_voice_cuts_in_and_the_button_stops_the_voice_alone() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headset));
    let watch = watch_in(&fx).expect("a watch");
    let waits = look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() });
    assert_eq!(b.at(5100, Input::Look(waits)), vec![Effect::Unwatch(watch)]);
    // A person says yes over the voice. The watch is gone: nothing hears it, nothing is cut and nothing answers the question.
    let (fx, at) = feed(&mut b, watch, 5100, &[quiet(1000), SPEECH.to_vec()].concat());
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!((b.m.onsets(), b.phase()), (0, Phase::Speaking));
    // The button stops the voice and nothing but the voice.
    assert_eq!(b.at(at + 100, Input::Interrupt), vec![Effect::Silence(voice)]);
    assert!(b.snap(at + 100).ask_waits, "the question is still on the screen, and nobody answered it");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_working_agent_keeps_the_watch_until_the_person_stops_playback() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headset));
    let watch = watch_in(&fx).expect("a watch");
    let working = look_with(Agent::Claude, Facts { working: true, ..Facts::open() });
    // An active turn can now be steered. An approval still blocks listening.
    assert!(b.at(5100, Input::Look(working)).is_empty());
    assert_eq!(b.m.watching(), Some(watch));
    assert_eq!(b.phase(), Phase::Speaking, "the voice goes on");
    assert_eq!(b.at(5200, Input::Interrupt), vec![Effect::Silence(voice), Effect::Unwatch(watch)]);
    assert_eq!(b.m.watching(), None);
}

#[test]
fn when_the_guard_shuts_cutting_in_the_button_is_the_way_and_it_stops_the_voice_and_never_the_agent() {
    let mut b = Bench::new(asked());
    let (voice, fx) = speaking(&mut b, on(Route::Headset));
    let watch = watch_in(&fx).expect("a watch");
    // The voice is in the microphone: the watch is shut for the route, and the person is told to use the button.
    let (_, at) = feed(&mut b, watch, 5000, &SPEECH.repeat(2));
    assert_eq!(b.snap(at).cut_in, CutIn::Held(Limit::Leaks));
    assert_eq!(b.phase(), Phase::Speaking);
    // The button stops the voice and only the voice: nothing is disarmed, nothing is sent, and the agent's turn is nobody's business here.
    assert_eq!(b.at(at + 100, Input::Interrupt), vec![Effect::Silence(voice)]);
    assert_eq!(b.phase(), Phase::Idle);
    assert_eq!(b.submitted().len(), 1);
    assert!(!b.log.iter().any(|effect| matches!(effect, Effect::Disarm)));
    assert_eq!(b.snap(at + 100).cut_in, CutIn::Held(Limit::Leaks), "and the button goes on being the way");
}

#[test]
fn a_phrase_that_a_cut_began_is_sent_once_and_the_next_reply_opens_a_watch_of_its_own() {
    let mut b = Bench::new(asked());
    let (_, first, fx, at) = spoken_over(&mut b);
    let (talk, _) = adopt_in(&fx).expect("a talk");
    b.at(at + 100, words(talk, "wait run the tests first"));
    b.at(at + 1400, Input::Tick);
    b.at(at + 3500, Input::Tick);
    let fx = b.at(at + 3600, said(talk, "Wait, run the tests first."));
    let [Effect::Submit { turn, .. }] = &fx[..] else { panic!("{fx:?}") };
    let turn = *turn;
    b.at(at + 3700, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(at + 3800, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(at + 9000, Input::Saw(Seen::Replied { turn, text: "Running them now. All green.".into() }));
    let again = watch_in(&fx).expect("a watch for the next reply");
    assert_ne!(again, first, "a number of its own");
    assert_eq!(b.snap(at + 9000).cut_in, CutIn::On(Way::Isolated));
    assert_eq!(said_times(&b), 2);
}

#[test]
fn a_conversation_that_is_watched_through_a_whole_reply_and_not_cut_leaves_the_voice_and_the_microphone_as_they_were() {
    let mut b = Bench::new(asked());
    let (id, opened) = watching(&mut b);
    let (_, at) = feed(&mut b, id, opened, &quiet(3000));
    let speech = b.log.iter().rev().find_map(|effect| match effect {
        Effect::Speak { id, .. } => Some(*id),
        _ => None,
    });
    let fx = b.at(at + 100, Input::Spoke { speech: speech.expect("it was said"), how: Spoke::Finished });
    assert_eq!(fx, vec![Effect::Unwatch(id)], "the microphone is shut when the voice is done, and nothing else happens");
    assert_eq!((b.m.onsets(), b.m.ignored()), (0, 0));
}
