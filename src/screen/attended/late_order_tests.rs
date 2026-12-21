//! Words that the recognizer gives after the person has moved on: the share was stopped, lent again or lent to another window between the first words of a talk and its last.
//!
//! A talk's first words come while one yes stands and its last words some time after, and in between the person may take the window back, lend it again, or lend another. What was said to what stood
//! before a yes is no word to the lease that it made (`Controller::hear`): it does not hold that lease back, stop it, look at its window or point in it, and it goes on to the agent as the message that it
//! is. The first order after a yes is another matter and works whenever the microphone was opened for it, because it is told by its first word and not by the opening. All of it is the controller over
//! the stand-in window of `rig`, with a clock that moves only when it is told to: no microphone, no recognizer, no window of the system and no agent.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Authority, Ears, Event, Grant, Hearing, Scope, Signal};
use crate::screen::attended_voice;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const THREAD: &str = "thread-1";

/// Words that are talk to the agent and never a command, however far they have come.
const ORDER: &str = "I want you to save the file";

fn ears(rig: &Rig) -> Ears {
    Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), THREAD)
}

/// A window with an error in it, so that "show me the error" has something to point at.
fn with_an_error() -> Rig {
    Rig::over(Fake::new("Fixture").with_element(Element::new("alert", "Build failed: 3 errors")))
}

/// The person's yes to the window `window` for the Thread, which is open.
fn lend(rig: &Rig, window: &str) -> Grant {
    rig.controller.grant(THREAD, window, Scope::Window, Authority::Do, 600_000).expect("the person's yes is taken")
}

/// Whether the lease is held back, as the agent that holds it finds out when it looks.
fn held(rig: &Rig, grant: &Grant) -> bool {
    rig.look(THREAD, grant)["code"] == "paused"
}

fn done(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

fn count(rig: &Rig, wanted: fn(&Event) -> bool) -> usize {
    rig.told().iter().filter(|event| wanted(event)).count()
}

fn is_a_hold(event: &Event) -> bool {
    matches!(event, Event::Held { .. })
}

fn is_a_resume(event: &Event) -> bool {
    matches!(event, Event::Resumed { .. })
}

/// The person speaks to the agent while a window is lent: the microphone opens, and the recognizer gives the first words a moment after. The last words are not given yet.
fn speaks(rig: &Rig, ears: &mut Ears, capture: &str) {
    ears.opened(capture, Duration::ZERO);
    rig.wait(300);
    ears.partial(capture, "I want you");
    rig.wait(700);
}

#[test]
fn replacing_a_window_in_the_same_tick_blocks_even_a_final_without_a_partial() {
    for partial in [true, false] {
        let rig = Rig::new();
        let _first = rig.grant_for(THREAD, Authority::Do, 600_000);
        let mut ears = ears(&rig);
        ears.opened("same", Duration::ZERO);
        if partial {
            ears.partial("same", "show");
        }
        rig.fake.move_to("w2");
        let next = lend(&rig, "w2");
        let before = rig.fake.ops();
        let _ = ears.said("same", "show me the error");
        assert_eq!(rig.fake.ops(), before);
        assert_eq!(rig.controller.lease_of(THREAD), Some(next.lease.clone()));
        ears.partial("same", "stop");
        let _ = ears.said("same", "stop");
        assert!(rig.controller.lease_of(THREAD).is_none());
    }
}

#[test]
fn the_last_words_of_a_talk_that_began_before_a_new_yes_do_nothing_to_the_lease_that_it_made() {
    type Switch = fn(&Rig) -> Grant;
    let switches: [(&str, Switch); 4] = [
        ("stopped, then the same window lent again", |rig| {
            assert!(rig.controller.signal(Signal::Stop));
            rig.wait(400);
            lend(rig, "w1")
        }),
        ("stopped, then another window lent", |rig| {
            assert!(rig.controller.signal(Signal::Stop));
            rig.fake.move_to("w2");
            rig.wait(400);
            lend(rig, "w2")
        }),
        ("another window lent over it", |rig| {
            rig.fake.move_to("w2");
            rig.wait(400);
            lend(rig, "w2")
        }),
        ("its window replaced, and the new one lent", |rig| {
            rig.fake.recreate();
            assert!(rig.controller.signal(Signal::WindowGone));
            rig.wait(400);
            lend(rig, "w1")
        }),
    ];
    for (name, switch) in switches {
        for words in [ORDER, "stop", "do it", "show me the error", "continue", "replay on the new build"] {
            let rig = with_an_error();
            let first = rig.grant_for(THREAD, Authority::Do, 600_000);
            let mut ears = ears(&rig);
            speaks(&rig, &mut ears, "c1");
            // The recognizer is slow: the person has lent the window again, or another, by the time the last words come.
            let second = switch(&rig);
            assert_ne!(first.lease, second.lease, "{name}");
            rig.wait(500);
            let (ops, stops, pauses, holds) = (rig.fake.ops(), rig.fake.stops(), rig.fake.pauses(), count(&rig, is_a_hold));
            let heard = ears.said("c1", words);
            assert_eq!(heard, Hearing::Go, "{name}: {words}: they go on to the agent and are no word for the screen");
            assert_eq!(rig.fake.ops(), ops, "{name}: {words}: nothing was asked of the window for them");
            assert_eq!((rig.fake.stops(), rig.fake.pauses(), rig.fake.resumes()), (stops, pauses, 0), "{name}: {words}");
            assert_eq!(count(&rig, is_a_hold), holds, "{name}: {words}: nothing was held back by them");
            assert_eq!(rig.controller.lease_of(THREAD), Some(second.lease.clone()), "{name}: {words}: the lease that the person gave stands as they gave it");
            assert!(
                rig.fake.shown().is_empty() && rig.fake.clicks().is_empty() && rig.fake.typed().is_empty() && rig.fake.keyed().is_empty(),
                "{name}: {words}: nothing was done in either window"
            );
            assert!(!held(&rig, &second), "{name}: {words}");
            assert_eq!(rig.look(THREAD, &first)["ok"], false, "{name}: {words}: what the agent held before is nothing");
        }
    }
}

#[test]
fn the_last_words_of_a_talk_that_came_before_a_pause_do_not_go_on_or_look_and_a_stop_still_stops() {
    type Hold = fn(&Rig);
    let ways: [(&str, Hold); 3] = [
        ("a hand", |rig| {
            assert!(rig.controller.signal(Signal::ManualInput));
        }),
        ("the keyboard lost", |rig| {
            assert!(rig.controller.signal(Signal::FocusLost));
        }),
        ("the Pause of the strip", |rig| {
            rig.controller.handle(&Rig::person(), &json!({ "v": 1, "op": "pause" }));
        }),
    ];
    for (name, hold) in ways {
        let rig = with_an_error();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let mut ears = ears(&rig);
        // The order is given to an agent at rest, so that nothing of it holds the lease back, and the person pauses before the recognizer gives the last words.
        ears.agent_works(false);
        speaks(&rig, &mut ears, "c1");
        assert!(!held(&rig, &grant), "{name}: the first words of an order to an agent at rest hold nothing");
        hold(&rig);
        rig.wait(500);
        assert!(held(&rig, &grant), "{name}");
        let holds = count(&rig, is_a_hold);
        for words in ["continue", "show me the error", ORDER] {
            let heard = ears.said("c1", words);
            assert!(!done(&heard), "{name}: {words}: {heard:?}");
            assert!(held(&rig, &grant), "{name}: {words}: the pause is the person's newest word, and these were said before it");
        }
        assert_eq!((rig.fake.resumes(), count(&rig, is_a_resume), count(&rig, is_a_hold)), (0, 0, holds), "{name}");
        assert!(rig.fake.shown().is_empty() && rig.fake.clicks().is_empty(), "{name}: nothing was pointed at or worked");
        // A stop is the person's own whenever it comes, held or not.
        let stopped = ears.said("c1", "stop");
        assert!(done(&stopped), "{name}: {stopped:?}");
        assert_eq!(rig.controller.lease_of(THREAD), None, "{name}");
    }
}

#[test]
fn the_first_order_after_the_yes_works_whenever_the_microphone_was_opened_for_it() {
    // A conversation that listens by itself opens the microphone long before the person says go: its talk was opened before the yes, and its words came after it.
    for (name, listened_ms) in [("opened with the yes", 0_u64), ("opened a moment before it", 2_000), ("opened long before it", 20_000)] {
        let rig = Rig::new();
        rig.open(THREAD);
        let mut ears = ears(&rig);
        ears.opened("c1", Duration::ZERO);
        rig.wait(listened_ms);
        let grant = lend(&rig, "w1");
        rig.wait(600);
        // The agent is at rest, as the window tells it at every look, and the person gives it its order.
        ears.agent_works(false);
        ears.partial("c1", "I want you");
        rig.wait(400);
        ears.partial("c1", ORDER);
        assert_eq!(ears.said("c1", ORDER), Hearing::Go, "{name}: the words go on to the agent, which is what sets it to work");
        assert!(!held(&rig, &grant), "{name}: the window that was lent a moment before is still the agent's to work with");
        let seen = rig.look(THREAD, &grant);
        let clicked = rig.click(THREAD, &grant, &seen["frame"], "Save");
        assert_eq!(clicked["ok"], true, "{name}: {clicked}");
        assert_eq!(rig.fake.clicks(), ["Save"], "{name}");
        assert_eq!((count(&rig, is_a_hold), rig.fake.pauses()), (0, 0), "{name}");
    }
}

#[test]
fn a_real_interruption_after_the_yes_still_holds_the_lease_back_and_a_stop_still_takes_it_away() {
    for (name, listened_ms) in [("opened with the yes", 0_u64), ("opened long before it", 20_000)] {
        let rig = Rig::new();
        rig.open(THREAD);
        let mut ears = ears(&rig);
        ears.opened("c1", Duration::ZERO);
        rig.wait(listened_ms);
        let grant = lend(&rig, "w1");
        rig.wait(600);
        // Nothing says that the agent is at rest, and the person speaks over it: the first words hold the lease back, as they always did.
        ears.partial("c1", "wait why did you click that");
        assert!(held(&rig, &grant), "{name}");
        rig.wait(400);
        // The last words of the same talk say stop: they came after the yes, and they take the lease away.
        let heard = ears.said("c1", "stop");
        assert!(done(&heard), "{name}: {heard:?}");
        assert_eq!(rig.controller.lease_of(THREAD), None, "{name}");
        assert_eq!(rig.look(THREAD, &grant)["code"], "revoked", "{name}");
    }
}

#[test]
fn what_was_said_before_the_window_was_picked_is_not_kept_for_the_yes_that_is_made() {
    for (name, words) in [("talk to the agent", ORDER), ("a stop", "stop")] {
        let rig = Rig::new();
        rig.open(THREAD);
        let mut ears = ears(&rig);
        speaks(&rig, &mut ears, "c1");
        // The person says go: the window is being picked, and the last words of what they said before come now.
        let beginning = rig.controller.yes_begins(THREAD);
        rig.wait(200);
        assert_eq!(ears.said("c1", words), Hearing::Go, "{name}");
        let grant = lend(&rig, "w1");
        drop(beginning);
        assert!(!held(&rig, &grant), "{name}: the lease begins as the person gave it, and what was said before it does not hold it back");
        assert_eq!(rig.controller.lease_of(THREAD), Some(grant.lease.clone()), "{name}");
        assert_eq!(count(&rig, is_a_hold), 0, "{name}");
    }
}

#[test]
fn words_that_begin_after_the_window_was_picked_belong_to_the_lease_that_it_makes() {
    let rig = Rig::new();
    rig.open(THREAD);
    let mut ears = ears(&rig);
    // The microphone listens already, and the person says go.
    ears.opened("c1", Duration::ZERO);
    rig.wait(3_000);
    let beginning = rig.controller.yes_begins(THREAD);
    rig.wait(100);
    // They begin to speak while the backend is still asked about the window: the first words come before the lease is made and the last ones after it.
    ears.partial("c1", "stop");
    rig.wait(150);
    let grant = lend(&rig, "w1");
    drop(beginning);
    rig.wait(100);
    let heard = ears.said("c1", "stop");
    assert!(done(&heard), "{heard:?}");
    assert_eq!(rig.controller.lease_of(THREAD), None, "they were said after the yes, and they take the lease that it made away");
    assert_eq!(rig.look(THREAD, &grant)["code"], "revoked");
}
