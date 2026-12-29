//! How a call ends, in every way that it can: the answer to a stop and the word that the call closed (either may come first, or never), audio that is still on its way, a call asked for again at
//! once, a microphone that is taken away, a close that the server makes. Whatever ends it, the audio is let go of once and at once, and what the person typed and has not sent is as it was.

use super::call::{Fail, Input, Loss, Media, Surface};
use super::stand_in::{Profile, StopMode};
use super::wire::{self, Reason};
use super::world::World;

/// A call that is up, on a server that ends a call in the way given.
fn live_with(stop: StopMode) -> World {
    let mut world = World::new(Profile { stop, ..Profile::good() });
    world.press_call().expect("a call that is allowed");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    world
}

#[test]
fn a_call_ends_at_whichever_comes_first_of_the_answer_to_the_stop_and_the_word_that_it_closed() {
    for stop in [StopMode::AnswerThenClosed, StopMode::ClosedThenAnswer, StopMode::AnswerOnly, StopMode::ClosedOnly] {
        let mut world = live_with(stop);
        world.press_stop();
        // The audio is let go of before the server has said a word, and the call is not over until it has.
        assert_eq!((world.open_audio(), world.last_surface()), (0, &Surface::Ending), "{stop:?}");
        assert!(!world.call.is_idle());
        world.deliver_one();
        assert!(world.call.is_idle(), "{stop:?}: the first word of the end did not end the call");
        assert_eq!(world.last_surface(), &Surface::Idle, "{stop:?}");
        // What comes after, if anything does, is late, and changes nothing.
        let (surfaces, media) = (world.surfaces.clone(), world.media.clone());
        world.deliver();
        assert_eq!((world.surfaces.clone(), world.media.clone()), (surfaces, media), "{stop:?}");
        assert_eq!(world.closed, 1, "{stop:?}");
        assert_eq!(world.methods_sent(), [wire::START, wire::STOP], "{stop:?}");
        world.check_always();
    }
}

#[test]
fn a_stop_that_nothing_answers_is_said_so_and_is_sent_again_only_when_the_person_asks_again() {
    let mut world = live_with(StopMode::Silent);
    world.press_stop();
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Ending);
    world.feed(Input::Grace);
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::StopUnconfirmed));
    assert_eq!(world.open_audio(), 0, "the audio waited for a server that does not answer");
    // Nothing goes again by itself, however long it is waited for.
    world.feed(Input::Grace);
    world.deliver();
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP]);
    // The person asks again, and this time it is answered; that was one more stop and no more.
    world.server.profile.stop = StopMode::AnswerThenClosed;
    world.press_stop();
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP, wire::STOP]);
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Idle);
    world.press_stop();
    assert_eq!(world.methods_sent().len(), 3, "a stop was sent with no call to stop");
    world.check_always();
}

#[test]
fn audio_that_arrives_after_the_stop_is_never_played_and_the_audio_is_closed_once() {
    let mut world = live_with(StopMode::AnswerThenClosed);
    world.server.say_audio("in flight 1");
    world.server.say_audio("in flight 2");
    world.press_stop();
    // Behind them in the line come the answer and the close.
    world.deliver();
    assert!(world.played().is_empty(), "audio was played after it was stopped: {:?}", world.played());
    world.server.say_audio("after the end");
    world.deliver();
    assert!(world.played().is_empty());
    assert_eq!(world.media.iter().filter(|media| **media == Media::Close).count(), 1);
    world.check_always();
}

#[test]
fn a_stop_before_the_server_has_answered_the_offer_gives_it_no_answer_to_closed_audio() {
    let mut world = World::good();
    world.press_call().unwrap();
    world.press_stop();
    world.deliver();
    assert!(world.media.iter().all(|media| !matches!(media, Media::Answer(_) | Media::Play(_))), "{:?}", world.media);
    assert_eq!(world.last_surface(), &Surface::Idle);
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP], "a start may have been taken, so the server is told to stop");
    world.check_always();
}

#[test]
fn a_call_asked_for_again_at_once_waits_for_the_end_of_the_one_before_and_is_not_ended_by_its_late_close() {
    let mut world = live_with(StopMode::AnswerThenClosed);
    world.press_stop();
    world.press_call().expect("the reads are free");
    // It waits: no start is sent while the call before it is not over, and its audio is open.
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP]);
    assert_eq!((world.opened, world.closed), (2, 1));
    // The answer to the stop ends the first and the second is started in its place; the close of the first, which comes behind the answer, is not the second's.
    world.deliver_one();
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP, wire::START]);
    assert_eq!(world.last_surface(), &Surface::Connecting);
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening, "the close of the call before ended this one");
    assert_eq!(world.server.starts, 2);
    // Two asks while one waits: the latest is started, and the audio of the one that it replaced is let go of.
    world.press_stop();
    let opened = world.opened;
    world.press_call().unwrap();
    world.press_call().unwrap();
    assert_eq!(world.opened, opened + 2);
    assert_eq!(world.open_audio(), 1, "the audio of a start that was replaced was kept");
    world.deliver();
    assert_eq!(world.last_surface(), &Surface::Listening);
    assert_eq!(world.server.starts, 3);
    world.press_stop();
    world.deliver();
    assert_eq!(world.open_audio(), 0);
    assert_eq!(world.opened, world.closed, "audio was opened that was never let go of");
    world.check_always();
}

#[test]
fn a_start_that_waited_for_a_stop_that_was_never_confirmed_is_dropped_with_its_audio() {
    let mut world = live_with(StopMode::Silent);
    world.press_stop();
    world.press_call().unwrap();
    assert_eq!(world.open_audio(), 1);
    world.feed(Input::Grace);
    assert_eq!(world.last_surface(), &Surface::Failed(Fail::StopUnconfirmed));
    assert_eq!(world.open_audio(), 0);
    assert_eq!(world.methods_sent(), [wire::START, wire::STOP], "a call was started on one that may still be open");
    world.check_always();
}

#[test]
fn losing_the_microphone_or_the_audio_ends_the_call_and_lets_go_of_everything() {
    let losses = [(Loss::Permission, Fail::PermissionLost), (Loss::Failed("the device went away".into()), Fail::MediaFailed("the device went away".into()))];
    for (loss, fail) in losses {
        for live in [false, true] {
            let mut world = World::good();
            world.press_call().unwrap();
            if live {
                world.deliver();
            }
            let before = world.composer.clone();
            world.feed(Input::MediaLost(loss.clone()));
            assert_eq!(world.open_audio(), 0, "live: {live}");
            assert_eq!(world.methods_sent(), [wire::START, wire::STOP], "live: {live}: the server must be told, whether or not it had taken the start");
            world.deliver();
            assert_eq!(world.last_surface(), &Surface::Failed(fail.clone()), "live: {live}");
            assert_eq!(world.composer, before);
            // A loss that is told again after the end is no new end.
            world.feed(Input::MediaLost(loss.clone()));
            assert_eq!((world.closed, world.methods_sent().len()), (1, 2), "live: {live}");
            world.check_always();
        }
    }
}

#[test]
fn a_call_that_the_server_closes_says_why_and_lets_go_of_the_audio_without_a_stop() {
    let closes = [
        (Some("transport_closed"), Reason::TransportClosed),
        (Some("error"), Reason::Error),
        (Some("history_recovery_required"), Reason::HistoryRecoveryRequired),
        (Some("from-a-later-version"), Reason::Other("from-a-later-version".into())),
        (None, Reason::Absent),
    ];
    for (said, reason) in closes {
        let mut world = live_with(StopMode::AnswerThenClosed);
        world.server.say_closed(said);
        world.deliver();
        assert_eq!(world.last_surface(), &Surface::Failed(Fail::Closed(reason)), "{said:?}");
        assert_eq!(world.open_audio(), 0, "{said:?}");
        assert_eq!(world.methods_sent(), [wire::START], "{said:?}: a stop was sent to a call that was already closed");
        // And the next call is made on what is there, with nothing carried over.
        world.press_call().expect("a call may be asked for again");
        world.deliver();
        assert_eq!(world.last_surface(), &Surface::Listening, "{said:?}");
        world.check_always();
    }
}

#[test]
fn the_draft_and_the_composer_are_what_they_were_after_every_way_a_call_can_end() {
    type Ending = fn(&mut World);
    let endings: [(&str, Ending); 8] = [
        ("the person asked", |world| world.press_stop()),
        ("the server closed it", |world| world.server.say_closed(Some("transport_closed"))),
        ("an error", |world| world.server.say_error("it broke")),
        ("the account changed", |world| world.server.say_account_updated(Some("chatgpt"), Some("pro"))),
        ("the line dropped", |world| world.disconnect()),
        ("the microphone was taken", |world| world.feed(Input::MediaLost(Loss::Permission))),
        ("the audio failed", |world| world.feed(Input::MediaLost(Loss::Failed("it failed".into())))),
        ("a stop that nobody answered", |world| {
            world.server.profile.stop = StopMode::Silent;
            world.press_stop();
            world.feed(Input::Grace);
        }),
    ];
    for (what, end) in endings {
        let mut world = live_with(StopMode::AnswerThenClosed);
        let before = world.composer.clone();
        end(&mut world);
        world.deliver();
        assert_eq!(world.composer, before, "{what}");
        assert!(world.server.received.iter().all(|line| !line.to_string().contains(&before.draft)), "{what}: what was typed was sent to the server");
        assert!(world.call.is_idle(), "{what}");
        assert_eq!(world.open_audio(), 0, "{what}");
        assert_eq!(world.closed, 1, "{what}: the audio was let go of {} times", world.closed);
        world.check_always();
    }
}
