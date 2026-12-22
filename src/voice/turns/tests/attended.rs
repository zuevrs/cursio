//! What a hands-free call that stands still because the window was left (`Pause::Inactive`) does with the reply of the agent when the person is in the app that the screen was handed to (`Input::Attend`): it is
//! said to them, once, with nothing opened, and the call stands as still after it as before; it waits for them where they are not there, where the stop is their own pause or a sleep, and where the hand-over is
//! over before it comes; and where the hand-over ends while it is said the voice stops and the whole of it waits. The order of it is run on the machine alone (`Bench`).

use super::fixtures::*;
use super::super::*;

const REPLY: &str = "The click is made.";

/// A hands-free call whose order was taken by the Thread, with the agent at work on it, and the window left at 4200: the call stands still. Its turn.
fn left_with_the_agent_at_work() -> (Bench, TurnId) {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Listen);
    let capture = b.id();
    b.at(500, words(capture, "click Beta"));
    b.at(1700, Input::Tick);
    b.at(3700, Input::Tick);
    let fx = b.at(3800, said(capture, "Click Beta."));
    let [Effect::Submit { turn, .. }] = &fx[..] else { panic!("the order went: {fx:?}") };
    let turn = *turn;
    b.at(4000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(4100, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(4200, Input::Focus(false));
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    (b, turn)
}

fn replied(b: &mut Bench, ms: u64, turn: TurnId) -> Vec<Effect> {
    b.at(ms, Input::Saw(Seen::Replied { turn, text: REPLY.into() }))
}

/// The one speech that these effects ask for.
fn the_speech(fx: &[Effect]) -> SpeechId {
    match fx.iter().filter_map(|effect| if let Effect::Speak { id, .. } = effect { Some(*id) } else { None }).collect::<Vec<_>>()[..] {
        [id] => id,
        _ => panic!("one thing was to be said: {fx:?}"),
    }
}

fn opens_something(fx: &[Effect]) -> bool {
    fx.iter().any(|effect| matches!(effect, Effect::Open { .. } | Effect::Watch { .. } | Effect::Adopt { .. }))
}

#[test]
fn a_reply_that_comes_to_a_person_in_the_app_the_screen_was_handed_to_is_said_at_once_and_nothing_is_opened() {
    let (mut b, turn) = left_with_the_agent_at_work();
    b.at(4300, Input::Attend(true));
    let fx = replied(&mut b, 5000, turn);
    let id = the_speech(&fx);
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == REPLY), "{fx:?}");
    assert!(!opens_something(&fx));
    assert_eq!(b.phase(), Phase::Speaking);
    assert!(!b.snap(5000).reply_held, "it is not put aside");

    // When it is said the call stands as still as it was: nothing is opened by itself however long the person stays, and the call does not listen.
    let fx = b.at(7000, Input::Spoke { speech: id, how: Spoke::Finished });
    assert!(fx.is_empty(), "{fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    for ms in [7500, 9000, 40_000] {
        assert!(b.at(ms, Input::Tick).is_empty(), "nothing is opened behind the person's back");
    }
    assert!(!b.snap(40_000).armed);
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
}

#[test]
fn a_reply_that_waited_is_said_when_the_person_hands_the_screen_over_and_not_before() {
    let (mut b, turn) = left_with_the_agent_at_work();
    assert!(replied(&mut b, 5000, turn).is_empty(), "a person who is in an app that the screen was not handed to is told nothing");
    assert!(b.snap(5000).reply_held);
    for ms in [8000, 20_000] {
        assert!(b.at(ms, Input::Tick).is_empty());
    }
    let fx = b.at(21_000, Input::Attend(true));
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == REPLY), "{fx:?}");
    assert!(!b.snap(21_000).reply_held);
    assert_eq!(b.phase(), Phase::Speaking);
}

#[test]
fn a_reply_is_not_said_by_the_hand_over_where_the_stop_is_the_persons_own_pause_or_a_sleep() {
    for stop in [Input::Pause, Input::Sleep] {
        let (mut b, turn) = left_with_the_agent_at_work();
        b.at(4300, Input::Attend(true));
        b.at(4400, stop.clone());
        assert!(matches!(b.phase(), Phase::Paused(why) if why != Pause::Inactive), "{stop:?}: {:?}", b.phase());
        assert!(replied(&mut b, 5000, turn).is_empty(), "{stop:?}: they asked for the stop, or the Mac slept: nothing is said");
        assert!(b.snap(5000).reply_held, "{stop:?}");
        // Turning the hand-over off and on again does not make it a reply to say.
        b.at(6000, Input::Attend(false));
        assert!(b.at(6100, Input::Attend(true)).is_empty(), "{stop:?}");
        assert!(b.snap(6100).reply_held, "{stop:?}");
    }
}

#[test]
fn a_hand_over_that_is_over_before_the_reply_comes_says_nothing_and_the_reply_waits_for_the_resume() {
    let (mut b, turn) = left_with_the_agent_at_work();
    b.at(4300, Input::Attend(true));
    b.at(4400, Input::Attend(false));
    assert!(replied(&mut b, 5000, turn).is_empty());
    assert!(b.snap(5000).reply_held);
    b.at(6000, Input::Focus(true));
    let fx = b.at(6100, Input::Resume);
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == REPLY), "the person's own resume reads it, once: {fx:?}");
}

#[test]
fn a_hand_over_that_ends_while_the_reply_is_said_stops_the_voice_and_the_whole_reply_waits_for_the_resume() {
    let (mut b, turn) = left_with_the_agent_at_work();
    b.at(4300, Input::Attend(true));
    let id = the_speech(&replied(&mut b, 5000, turn));
    let fx = b.at(5500, Input::Attend(false));
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(speech) if *speech == id)), "the voice stops with the hand-over: {fx:?}");
    assert!(!opens_something(&fx));
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    assert!(b.snap(5500).reply_held, "none of it is lost");
    // The voice's own late end is nothing, and nothing is said by itself.
    assert!(b.at(5600, Input::Spoke { speech: id, how: Spoke::Finished }).is_empty());
    assert!(b.at(40_000, Input::Tick).is_empty());
    // The person's resume reads all of it, once.
    b.at(41_000, Input::Focus(true));
    let fx = b.at(41_100, Input::Resume);
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == REPLY), "{fx:?}");
    assert!(!b.snap(41_100).reply_held);
}

#[test]
fn the_persons_stop_of_the_voice_while_the_reply_is_said_in_the_other_app_is_for_good_and_the_call_stands_still() {
    let (mut b, turn) = left_with_the_agent_at_work();
    b.at(4300, Input::Attend(true));
    let id = the_speech(&replied(&mut b, 5000, turn));
    let fx = b.at(5500, Input::Interrupt);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Silence(speech) if *speech == id)), "{fx:?}");
    assert_eq!(b.phase(), Phase::Paused(Pause::Inactive));
    assert!(!b.snap(5500).reply_held, "they stopped it: it is in the Thread to be read");
    assert!(!b.snap(5500).armed);
    b.at(6000, Input::Focus(true));
    let fx = b.at(6100, Input::Resume);
    assert!(fx.iter().all(|effect| !matches!(effect, Effect::Speak { .. })), "nothing is said again: {fx:?}");
}

#[test]
fn a_resume_while_the_reply_is_said_in_the_other_app_lets_it_be_said_to_its_end_and_the_call_listens_after_it() {
    let (mut b, turn) = left_with_the_agent_at_work();
    b.at(4300, Input::Attend(true));
    let id = the_speech(&replied(&mut b, 5000, turn));
    b.at(5200, Input::Focus(true));
    let fx = b.at(5300, Input::Resume);
    assert!(!opens_something(&fx), "no microphone over the voice: {fx:?}");
    assert_eq!(b.phase(), Phase::Speaking);
    assert!(b.snap(5300).armed, "the person asked the call to listen");
    b.at(7000, Input::Spoke { speech: id, how: Spoke::Finished });
    assert_eq!(b.phase(), Phase::Idle, "it goes on as a call does after a reply, and listens");
}
