//! A short, complete order for a window that is lent to the Thread goes a beat sooner than any other phrase (`Timing::order_grace`, `Timing::order_sound_wait`), and nothing else does: a fragment, two orders
//! in one, a long request, what answers for the person, a phrase over a window that is not lent, and anything that is said or sounded in the shorter time keep the whole of the grace period or give it back.
//! Run with no devices and a clock that only moves when the test says. A level made by hand is no room and no voice: nothing here says that the numbers hold for a real one.

use super::super::*;
use super::cut_in::{FRAME, SPEECH, quiet};
use super::fixtures::*;
use std::time::Duration;

/// The Thread as the window tells it while the window is lent to it.
fn lent() -> Look {
    look_with(Agent::Claude, Facts { lent_under: Some("yes".into()), ..Facts::open() })
}

fn listening_over(look: Look) -> (Bench, CaptureId) {
    let mut b = Bench::new(long_grace_config());
    b.at(0, Input::Look(look));
    b.at(0, Input::Listen);
    let id = b.id();
    (b, id)
}

/// The time at which the recognizer is asked for its last words when `text` was last heard at 500 ms and nothing else is said or sounded, with a tick every 50 ms.
fn stops_at(look: Look, text: &str) -> u64 {
    let (mut b, id) = listening_over(look);
    b.at(500, words(id, text));
    (1700..=4000u64).step_by(50).find(|at| b.at(*at, Input::Tick).contains(&Effect::Stop(id))).expect("the phrase goes")
}

/// The same where a sound with no words in it goes on from the last words to the end of the test.
fn stops_under_a_noise(look: Look) -> u64 {
    let (mut b, id) = listening_over(look);
    b.at(500, words(id, "open the settings"));
    let levels = quiet(13 * FRAME).into_iter().chain(SPEECH.iter().copied().cycle().take(220));
    let mut at = 500;
    for each in levels {
        at += FRAME;
        for effect in b.at(at, level(id, each)).into_iter().chain(b.at(at, Input::Tick)) {
            if effect == Effect::Stop(id) {
                return at;
            }
        }
    }
    panic!("the phrase goes");
}

#[test]
fn a_short_order_over_a_lent_window_goes_sixteen_hundred_milliseconds_after_the_last_words_and_the_same_phrase_over_another_window_goes_at_two_seconds() {
    assert_eq!(stops_at(lent(), "open the settings"), 2100, "the quiet that ended the phrase is inside the shorter time, and no second wait follows it");
    assert_eq!(stops_at(open_look(Agent::Claude), "open the settings"), 2500, "no window is lent: the grace period is whole, as for any phrase");
}

#[test]
fn a_short_order_in_russian_goes_as_soon_as_one_in_english_does() {
    assert_eq!(stops_at(lent(), "открой настройки"), 2100);
    assert_eq!(stops_at(lent(), "нажми на кнопку сохранить"), 2100);
}

#[test]
fn what_is_not_wholly_a_short_order_keeps_the_whole_grace_period_over_a_lent_window() {
    // A trailing conjunction now takes precedence over a short window order.
    assert_eq!(stops_at(lent(), "open the settings and"), 2700);
    for text in [
        "click on the", "open the settings and click save", "click delete", "click yes", "go ahead", "can you open the settings", "open the settings page in the sidebar menu",
        "I think the settings page needs a new layout", "нажми разрешить", "открой почту и календарь",
    ] {
        assert_eq!(stops_at(lent(), text), 2500, "{text}");
    }
}

#[test]
fn more_words_in_the_shorter_wait_take_the_phrase_back_and_all_of_it_goes_once_after_the_whole_grace_period() {
    let (mut b, id) = listening_over(lent());
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    b.at(1800, Input::Tick);
    assert_eq!((b.phase(), b.snap(1800).grace_left), (Phase::Pending, Some(Duration::from_millis(300))), "what is left of the shorter time");
    b.at(1900, words(id, "open the settings and the theme"));
    assert_eq!((b.phase(), b.snap(1900).grace_left), (Phase::Listening, None), "the phrase is taken back, and nothing waits to go");
    assert!(b.at(2200, Input::Tick).is_empty(), "the time that the first words had is out, and they do not go");
    assert!(b.at(3100, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending);
    assert!(b.at(3899, Input::Tick).is_empty());
    assert_eq!(b.at(3900, Input::Tick), vec![Effect::Stop(id)], "two orders in one are no short order: the whole grace period, counted from the new last words");
    let fx = b.at(4000, said(id, "Open the settings and the theme."));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings and the theme."), "{fx:?}");
    assert_eq!(b.submitted().len(), 1, "once, and whole");
}

#[test]
fn a_cancel_in_the_shorter_wait_drops_the_order_up_to_the_moment_that_it_would_go() {
    let (mut b, id) = listening_over(lent());
    b.at(500, words(id, "open the settings"));
    b.at(1700, Input::Tick);
    b.at(1800, Input::Tick);
    assert_eq!(b.at(2099, Input::Cancel), vec![Effect::Cancel(id)], "a cancel a moment before the time that it goes is still a cancel");
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(2100, Input::Tick).is_empty());
    assert!(b.at(2200, said(id, "Open the settings.")).is_empty(), "what the recognizer says late is let go of");
    assert!(b.submitted().is_empty(), "nothing goes");
}

#[test]
fn a_recognizer_that_ends_by_itself_over_a_short_order_goes_on_with_the_shorter_wait_and_the_order_goes_once() {
    let (mut b, first) = listening_over(lent());
    b.at(500, words(first, "open the settings"));
    let fx = b.at(1500, said(first, "Open the settings."));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    assert_eq!(b.snap(1500).grace_left, Some(Duration::from_millis(600)), "1600 ms from the last words, and not the 1000 that two seconds would leave");
    assert!(b.at(2099, Input::Tick).is_empty(), "nothing goes before the shorter time is out");
    let fx = b.at(2100, Input::Tick);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { text, .. } if text == "Open the settings.")), "{fx:?}");
    assert_eq!(b.submitted().len(), 1, "once");
}

#[test]
fn a_sound_with_no_words_holds_a_short_order_for_less_time_than_it_holds_any_other_phrase() {
    let quick = stops_under_a_noise(lent());
    let other = stops_under_a_noise(open_look(Agent::Claude));
    assert!(quick <= 500 + 1200 + 1500 + 1600 + 4 * FRAME, "the sound is waited for 1500 ms after the quiet that ends a phrase, and the order goes 1600 ms after it: {quick}");
    assert!(quick + 2000 < other, "any other phrase waits for the sound four seconds: {quick} against {other}");
}

#[test]
fn the_shorter_wait_is_more_than_a_talk_must_stand_still_for_its_last_words_to_be_asked_at_once_and_less_than_the_grace_period() {
    // The order cap shortens the long continuation window used by these scenarios.
    // The live grace is already shorter and must never be extended by the cap.
    let t = long_grace_config().timing;
    let live = hands_free_config().for_system_call().timing;
    assert!(live.grace < live.order_grace);
    let settled = crate::speech::windows::Limits::default().settled;
    assert!(settled < t.order_grace && t.order_grace < t.grace, "{settled:?} {:?} {:?}", t.order_grace, t.grace);
    assert!(t.end_of_speech < t.order_grace, "the quiet that ends a phrase is inside it");
    assert!(t.order_sound_wait < Duration::from_secs(4), "and a sound is waited for less than it is for any other phrase");
}
