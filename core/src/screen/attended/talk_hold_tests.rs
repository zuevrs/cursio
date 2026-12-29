//! When the person's talk holds a lease back and when it does not: an order to an agent that is at rest, and the rest of a talk that the person's own go on was said over.
//!
//! A person who speaks over an agent in motion holds it back, so that nobody is worked over. A person who gives an agent at rest its order is not speaking over anything: the lease that
//! they lent a moment before must still be there for the agent to do it with, and a go on must not be undone by the very sentence that held the lease back. The host says whether the
//! agent is at work (`Ears::agent_works`); what it does not say is taken as at work, which is the careful way. Everything that only takes power away or only hands it back to a person
//! stays as it was. All of it is the controller over the stand-in window of `rig`, with a clock that moves only when it is told to: no microphone, no recognizer, no window of the system and
//! no agent.

use super::lease::AT_REST_FRESH_MS;
use super::rig::Rig;
use super::{Authority, Ears, Event, Grant, Hearing, Signal};
use crate::screen::attended_voice;
use std::sync::Arc;
use std::time::Duration;

const THREAD: &str = "thread-1";

/// Words that are talk to the agent and never a command, however far they have come.
const ORDER: &str = "I want you to save the file";

fn ears_of(rig: &Rig, thread: &str) -> Ears {
    Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), thread)
}

fn ears(rig: &Rig) -> Ears {
    ears_of(rig, THREAD)
}

/// Whether the lease is held back, as the agent that holds it finds out when it looks.
fn held(rig: &Rig, grant: &Grant) -> bool {
    rig.look(THREAD, grant)["code"] == "paused"
}

fn holds(rig: &Rig) -> usize {
    rig.told().iter().filter(|event| matches!(event, Event::Held { .. })).count()
}

fn done(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

#[test]
fn the_words_of_an_order_to_an_agent_at_rest_hold_nothing_back_from_the_first_to_the_last() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    ears.agent_works(false);
    ears.opened("c1", Duration::ZERO);
    rig.wait(300);
    for words in ["I want", "I want you to save", ORDER] {
        ears.partial("c1", words);
        rig.wait(200);
        assert!(!held(&rig, &grant), "{words}");
    }
    assert_eq!(ears.said("c1", ORDER), Hearing::Go, "the words go on to the agent: they are what sets it to work");
    assert!(!held(&rig, &grant), "the lease that was lent a moment before is still the agent's to work with");
    assert_eq!((holds(&rig), rig.fake.pauses()), (0, 0));
}

#[test]
fn an_agent_that_may_be_in_motion_is_spoken_over_as_it_always_was() {
    // What the host did not say, what it said of an agent at work, what it said of one at rest and then took back, and a word that is too old to be believed: the first talk holds the lease back.
    type Setup = fn(&Rig, &Ears);
    let cases: [(&str, Setup); 4] = [
        ("nothing said", |_, _| {}),
        ("at work", |_, ears| ears.agent_works(true)),
        ("at rest, then at work", |_, ears| {
            ears.agent_works(false);
            ears.agent_works(true);
        }),
        ("at rest a while ago", |rig, ears| {
            ears.agent_works(false);
            rig.wait(AT_REST_FRESH_MS + 1);
        }),
    ];
    for (name, setup) in cases {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let mut ears = ears(&rig);
        ears.opened("c1", Duration::ZERO);
        setup(&rig, &ears);
        ears.partial("c1", ORDER);
        assert!(held(&rig, &grant), "{name}: talk over an agent that may be in motion holds the lease back");
        assert_eq!(holds(&rig), 1, "{name}");
    }
}

#[test]
fn an_agent_that_has_begun_to_work_is_spoken_over_again() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    ears.agent_works(false);
    ears.opened("c1", Duration::ZERO);
    ears.partial("c1", "I want");
    assert!(!held(&rig, &grant));
    // The order is taken, and the window says at its next look that the agent is at work.
    rig.wait(500);
    ears.agent_works(true);
    ears.partial("c1", ORDER);
    assert!(held(&rig, &grant));
}

#[test]
fn the_word_that_one_agent_is_at_rest_is_no_rest_of_another() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.open("thread-2");
    ears_of(&rig, "thread-2").agent_works(false);
    let mut mine = ears(&rig);
    mine.opened("c1", Duration::ZERO);
    mine.partial("c1", ORDER);
    assert!(held(&rig, &grant), "the agent of the other Thread is at rest, and this one is not known to be");
}

#[test]
fn a_stop_a_hand_a_lost_keyboard_and_two_escapes_still_take_power_from_an_agent_at_rest() {
    // The stop word, spoken or typed, takes the lease back.
    for typed in [false, true] {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let mut ears = ears(&rig);
        ears.agent_works(false);
        ears.opened("c1", Duration::ZERO);
        let heard = if typed { ears.typed("stop") } else { ears.said("c1", "stop") };
        assert!(done(&heard), "typed: {typed}: {heard:?}");
        assert_eq!(rig.controller.lease_of(THREAD), None, "typed: {typed}");
        assert_eq!(rig.look(THREAD, &grant)["code"], "revoked", "typed: {typed}");
    }
    // The person's hand on the mouse or keyboard, and a window that lost the keyboard, hold it back whatever the agent was doing.
    for (name, signal) in [("a hand", Signal::ManualInput), ("the keyboard lost", Signal::FocusLost)] {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        ears(&rig).agent_works(false);
        assert!(rig.controller.signal(signal), "{name}");
        assert!(held(&rig, &grant), "{name}");
    }
    // Two Escapes take it away.
    let rig = Rig::new();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    ears(&rig).agent_works(false);
    assert!(rig.controller.signal(Signal::EscapeTwice));
    assert_eq!(rig.controller.lease_of(THREAD), None);
}

#[test]
fn typed_words_and_files_hold_a_lease_back_only_from_an_agent_that_may_be_in_motion() {
    for (at_rest, held_back) in [(true, false), (false, true)] {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let ears = ears(&rig);
        ears.agent_works(!at_rest);
        assert_eq!(ears.typed("what is that button for"), Hearing::Go);
        assert_eq!(held(&rig, &grant), held_back, "typed, at rest: {at_rest}");

        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let ears = self::ears(&rig);
        ears.agent_works(!at_rest);
        ears.talked();
        assert_eq!(held(&rig, &grant), held_back, "a message with files, at rest: {at_rest}");
    }
}

#[test]
fn the_rest_of_a_talk_that_the_person_went_on_over_does_not_hold_the_lease_a_second_time() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    // The person speaks over an agent at work: the lease is held back.
    ears.opened("c1", Duration::ZERO);
    rig.wait(300);
    ears.partial("c1", "wait why did you click that");
    assert!(held(&rig, &grant));
    // They press go on while they are still speaking, and the rest of the sentence comes.
    rig.wait(500);
    rig.controller.resume(THREAD).expect("the person's go on is taken");
    assert!(!held(&rig, &grant), "the person's go on is the newest word");
    rig.wait(300);
    ears.partial("c1", "wait why did you click that button over there");
    assert!(!held(&rig, &grant), "the sentence that held it back does not hold it back again");
    assert_eq!(ears.said("c1", "wait why did you click that button over there"), Hearing::Go);
    assert!(!held(&rig, &grant));
    assert_eq!(holds(&rig), 1, "held back once, and let go on once");
    // A talk that begins after the go on is a new one, and so are the words that are typed.
    rig.wait(500);
    ears.opened("c2", Duration::ZERO);
    ears.partial("c2", "and also the other one");
    assert!(held(&rig, &grant), "a new talk over an agent that may be in motion holds as before");
    assert_eq!(holds(&rig), 2);
    rig.wait(500);
    rig.controller.resume(THREAD).expect("the person's go on is taken");
    assert_eq!(ears.typed("and why that one"), Hearing::Go);
    assert!(held(&rig, &grant), "words that are typed after the go on are new");
}

#[test]
fn a_go_on_said_aloud_is_gone_on_over_in_the_same_way_and_a_talk_of_the_same_moment_is_a_new_one() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    ears.opened("c1", Duration::ZERO);
    rig.wait(300);
    ears.partial("c1", "wait why did you click that");
    assert!(held(&rig, &grant));
    // The reply to the hold is a talk that began after it: that one lets it go, and its own last words hold nothing again.
    rig.wait(500);
    ears.opened("c2", Duration::ZERO);
    rig.wait(500);
    let heard = ears.said("c2", "continue");
    assert!(done(&heard), "{heard:?}");
    assert!(!held(&rig, &grant));
    ears.partial("c2", "and why was that");
    assert!(!held(&rig, &grant), "the talk that went on is not held against the lease that it let go");

    // A talk that was opened in the very millisecond of the go on is not known to be older, and holds.
    rig.wait(500);
    rig.controller.signal(Signal::ManualInput);
    assert!(held(&rig, &grant));
    rig.wait(500);
    rig.controller.resume(THREAD).expect("the person's go on is taken");
    ears.opened("c3", Duration::ZERO);
    ears.partial("c3", "and why was that");
    assert!(held(&rig, &grant));
}

#[test]
fn a_window_that_was_lent_before_the_order_works_for_it() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let mut ears = ears(&rig);
    // The person says what they want done, with the window lent and the agent at rest, as the window tells it at every look.
    ears.agent_works(false);
    ears.opened("c1", Duration::ZERO);
    rig.wait(400);
    ears.partial("c1", "I want you to save");
    rig.wait(400);
    ears.agent_works(false);
    ears.partial("c1", ORDER);
    assert_eq!(ears.said("c1", ORDER), Hearing::Go);
    // The order is taken by the agent, which is at work from the next look, and what it does with the window is not turned away.
    ears.agent_works(true);
    let clicked = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(clicked["ok"], true, "{clicked}");
    assert_eq!(rig.fake.clicks().len(), 1);
    assert_eq!(holds(&rig), 0, "{:?}", rig.told());
}
