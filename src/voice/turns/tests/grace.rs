//! The grace period of a hands-free phrase (`Timing::grace`) is counted from the last words, and the quiet that ends the phrase is inside it (`Cap::goes_at`): no second wait follows that quiet, a person
//! who goes on in it has it counted again from what they say, a pause in the middle of speech sends nothing, a cancel drops the phrase, and the phrase goes once. Run with no devices and a clock that only
//! moves when the test says. A level made by hand is no room and no voice: nothing here says that the numbers hold for a real one.

use super::super::*;
use super::cut_in::{FRAME, SPEECH, quiet};
use super::fixtures::*;
use super::next_phrase::listening;
use std::time::Duration;

fn left(b: &Bench, ms: u64) -> Option<Duration> {
    b.snap(ms).grace_left
}

// The live endpoint and the grace deadline now share a single beat. An early final has
// its own shorter continuation window, counted from the last words.
#[test]
fn live_calls_finish_quickly_and_keep_listening_outside_the_window() {
    let mut b = Bench::new(hands_free_config().for_system_call());
    b.m.conversation(0, "");
    b.at(0, Input::Listen);
    let id = b.id();
    b.at(500, words(id, "why did the build fail"));
    assert!(b.at(600, Input::Focus(false)).is_empty());
    b.at(849, Input::Tick);
    assert_eq!(b.phase(), Phase::Listening);
    assert_eq!(b.at(850, Input::Tick), vec![Effect::Stop(id)]);
    assert_eq!(b.phase(), Phase::Finalizing);
    assert!(matches!(b.at(1060, said(id, "Why did the build fail?")).as_slice(), [Effect::Submit { .. }]));
    assert!(b.snap(1060).armed);
}

#[test]
fn live_finals_drop_fillers_and_route_a_follow_up_to_the_running_thread() {
    for steers in [true, false] {
        let mut b = Bench::new(hands_free_config());
        b.m.conversation(0, "");
        let facts = Facts { working: true, at_work: AtWork { queues: false, steers }, ..Facts::open() };
        b.at(0, Input::Look(look_with(Agent::Claude, facts.clone())));
        b.at(0, Input::Listen);
        let id = b.id();
        b.at(300, said(id, "Um, hmm…"));
        assert!(b.submitted().is_empty());
        b.at(400, Input::Tick);
        let id = b.id();
        b.at(900, words(id, "check the logs"));
        b.at(950, said(id, "Check the logs."));
        assert_eq!(left(&b, 950), Some(Duration::from_millis(300)));
        let fx = b.at(1250, Input::Tick);
        let Some(Effect::HandOver { turn, text, delivery, tracked: true }) = fx.last() else { panic!("{fx:?}") };
        let submission = Submission { turn: *turn, text: text.clone(), delivery: *delivery, press: None };
        assert_eq!(*delivery, Delivery::Steer);
        assert_eq!(submission.should_interrupt_agent(&facts), !steers);
        assert!(b.snap(1250).armed);
    }
}

#[test]
fn the_phrase_goes_two_seconds_after_the_last_words_with_the_quiet_that_ended_it_inside_that_time() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    assert!(b.at(1699, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening, "the quiet has not lasted long enough to end the phrase");
    assert!(b.at(1700, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending, "the phrase is shown when the quiet has lasted 1200 ms");
    assert_eq!(left(&b, 1700), Some(Duration::from_millis(800)), "with what is left of the two seconds, and not the whole of them again");
    assert!(b.at(2499, Input::Tick).is_empty(), "nothing goes before the two seconds are out");
    assert_eq!(b.at(2500, Input::Tick), vec![Effect::Stop(id)], "and it goes when they are, with no second wait behind the quiet");
    let fx = b.at(2600, said(id, "Open the settings."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn new_words_in_the_grace_period_have_it_counted_again_from_the_new_last_words_and_all_of_it_goes_once() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    b.at(2200, words(id, "open the settings and the theme"));
    assert_eq!((b.phase(), left(&b, 2200)), (Phase::Listening, None), "the phrase is taken back, and nothing waits to go");
    assert!(b.at(2600, Input::Tick).is_empty(), "the time that the first words had is out, and they do not go");
    assert!(b.at(3300, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening);
    assert!(b.at(3400, Input::Tick).is_empty());
    assert_eq!(left(&b, 3400), Some(Duration::from_millis(800)), "the new words have the same period, counted from themselves");
    assert!(b.at(4199, Input::Tick).is_empty());
    assert_eq!(b.at(4200, Input::Tick), vec![Effect::Stop(id)]);
    let fx = b.at(4300, said(id, "Open the settings and the theme."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and the theme."), "{fx:?}");
    assert!(b.at(4301, said(id, "Open the settings and the theme.")).is_empty(), "a repeat of the final is nothing");
    assert!(b.at(9000, Input::Tick).is_empty());
    assert_eq!(b.submitted().len(), 1, "one message with all of it");
}

#[test]
fn a_pause_in_the_middle_of_speech_sends_nothing_and_what_follows_it_goes_with_what_came_before() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    // A pause of a second and a tenth is under the quiet that ends a phrase: nothing is shown, and nothing goes.
    assert!(b.at(1600, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening);
    b.at(1700, words(id, "open the settings and then"));
    assert!(b.at(2800, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Listening, "the pause that followed it was of the same kind");
    b.at(2900, words(id, "open the settings and then the theme"));
    assert!(b.at(4000, Input::Tick).is_empty());
    assert_eq!((b.phase(), left(&b, 4000)), (Phase::Listening, None));
    assert!(b.at(4100, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(4900, Input::Tick), vec![Effect::Stop(id)]);
    let fx = b.at(5000, said(id, "Open the settings and then the theme."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and then the theme."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1, "once, and whole");
}

#[test]
fn a_cancel_in_the_grace_period_drops_the_phrase_up_to_the_moment_that_it_would_go() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(2499, Input::Cancel), vec![Effect::Cancel(id)], "a cancel a moment before the time that it goes is still a cancel");
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(2500, Input::Tick).is_empty());
    assert!(b.at(2600, said(id, "Open the settings.")).is_empty(), "what the recognizer says late is let go of");
    assert!(b.at(9000, Input::Tick).is_empty());
    assert!(b.submitted().is_empty(), "nothing goes");
}

#[test]
fn a_sound_after_the_last_words_has_the_period_counted_from_the_end_of_the_sound() {
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    // The person goes on after the words that the recognizer has shown, and it has no word of it yet: the period is counted from the end of that sound, and the quiet after it is inside the period.
    let (still, voiced) = (13, 20);
    let levels = quiet(still * FRAME).into_iter().chain(SPEECH.iter().copied().cycle().take(voiced as usize)).chain(quiet(5000));
    let (mut asked, mut at, mut ends) = (Vec::new(), 500, 0);
    for (frame, each) in levels.enumerate() {
        at += FRAME;
        for effect in b.at(at, level(id, each)).into_iter().chain(b.at(at, Input::Tick)) {
            asked.push((at, effect));
        }
        if frame as u64 == still + voiced - 1 {
            ends = at;
        }
    }
    let stop = asked.iter().find(|(_, effect)| *effect == Effect::Stop(id)).map(|(at, _)| *at).expect("the phrase goes");
    assert!(stop >= ends + 1700 && stop <= ends + 2000 + 400 + 3 * FRAME, "two seconds after the end of the sound, with the quiet inside them: {stop} after {ends}");
    let fx = b.at(stop + 100, said(id, "Open the settings and more."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and more."), "{fx:?}");
}
