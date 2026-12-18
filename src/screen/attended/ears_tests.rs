//! The window's ears over the controller and the spoken front: what each word of a person comes to for the Thread whose lease it is.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Authority, Code, Ears, Ended, Event, Hearing, Pause, Scope, Signal, Told, thread_name};
use crate::screen::attended_voice;
use std::sync::Arc;

const THREAD: &str = "thread-1";

fn ears(rig: &Rig) -> Ears {
    Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), THREAD)
}

fn done(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

fn held(rig: &Rig) -> usize {
    rig.told().iter().filter(|event| matches!(event, Event::Held { .. })).count()
}

#[test]
fn a_stop_is_taken_and_is_not_also_a_message_to_the_agent() {
    let rig = Rig::new();
    let mut ears = ears(&rig);
    for words in ["stop", "Стоп!"] {
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let heard = ears.said("c1", words);
        assert!(done(&heard), "{heard:?}");
        assert!(!heard.goes_on(), "the word was the request: no second send");
        assert_eq!(rig.controller.lease_of(THREAD), None);
        assert_eq!(rig.look(THREAD, &grant)["code"], "revoked");
    }
    assert_eq!(rig.told().iter().filter(|event| matches!(event, Event::Ended { why: Ended::Stopped, .. })).count(), 2);
}

#[test]
fn talk_to_the_agent_goes_on_and_holds_its_lease_back_once() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    for words in ["what is that button for", "and the other one"] {
        let heard = ears.said("c1", words);
        assert_eq!(heard, Hearing::Go, "{words}");
        assert!(heard.goes_on());
    }
    assert!(rig.told().iter().any(|event| matches!(event, Event::Held { why: Pause::Question, .. })));
    assert_eq!(held(&rig), 1);
    assert_eq!(rig.look(THREAD, &grant)["code"], "paused", "the person is talking to the agent, so it waits");
}

#[test]
fn with_nothing_lent_every_word_goes_on_and_nothing_is_held() {
    let rig = Rig::new();
    rig.open(THREAD);
    let mut ears = ears(&rig);
    for words in ["stop", "show me the error", "continue", "do it", "refactor the parser"] {
        assert_eq!(ears.said("c1", words), Hearing::Go, "{words}");
    }
    ears.partial("c1", "wait a second");
    assert!(rig.told().is_empty(), "{:?}", rig.told());
    assert_eq!(rig.fake.pauses(), 0);
}

#[test]
fn nothing_said_holds_nothing_back() {
    let rig = Rig::new();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    ears.partial("c1", "  ");
    for words in ["", " \n"] {
        assert_eq!(ears.said("c1", words), Hearing::Go);
        assert_eq!(ears.typed(words), Hearing::Go);
    }
    assert_eq!(held(&rig), 0);
    assert_eq!(rig.fake.pauses(), 0);
    assert!(rig.controller.lease_of(THREAD).is_some());
}

#[test]
fn a_person_who_speaks_over_the_agent_at_work_holds_it_back_before_the_sentence_ends() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    // What may still become a command holds nothing: the person may be about to stop it.
    ears.partial("c1", "stop");
    assert_eq!(held(&rig), 0);
    assert_eq!(rig.look(THREAD, &grant)["ok"], true);
    // Anything else is talk, and the window is not worked over it.
    ears.partial("c1", "wait I want to ask");
    assert_eq!(held(&rig), 1);
    assert_eq!(rig.look(THREAD, &grant)["code"], "paused");
    ears.partial("c1", "wait I want to ask you something");
    assert_eq!(held(&rig), 1, "held back once");
}

#[test]
fn typed_words_are_heard_as_spoken_ones_are() {
    let rig = Rig::new();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    let heard = ears(&rig).typed("stop");
    assert!(done(&heard), "{heard:?}");
    assert_eq!(rig.controller.lease_of(THREAD), None);
}

#[test]
fn words_that_cannot_be_done_go_on_and_say_why_and_a_stop_still_stops() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("alert", "Build failed: 3 errors")));
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.look(THREAD, &grant);
    rig.controller.signal(Signal::ManualInput);
    let mut ears = ears(&rig);
    let heard = ears.said("c1", "show me the error");
    assert!(matches!(&heard, Hearing::Refused { code, .. } if code == "paused"), "{heard:?}");
    assert!(heard.goes_on(), "the screen did nothing, and the words are still the person's to the agent");
    assert!(rig.fake.shown().is_empty());
    assert!(done(&ears.said("c1", "stop")));
    assert_eq!(rig.controller.lease_of(THREAD), None);
}

#[test]
fn words_that_wait_for_the_persons_hand_are_taken_and_say_what_is_waited_for() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    rig.controller.signal(Signal::Stop);
    rig.controller.grant(THREAD, "w1", Scope::Window, Authority::View, 600_000).expect("a lease only to look");
    let before = rig.controller.state(THREAD);
    let heard = ears(&rig).said("c1", "replay on the new build");
    let told: &Told = match &heard {
        Hearing::Taken(told) => told,
        other => panic!("{other:?}"),
    };
    let needs = told.needs().expect("what is waited for");
    assert_eq!(needs["authority"]["level"], "do");
    assert_eq!(needs["authority"]["given"], "on_screen");
    assert!(needs["within_ms"].is_number());
    assert!(!told.says().is_empty());
    assert_eq!(rig.controller.state(THREAD), before, "asking is not doing");
    assert_eq!(rig.fake.clicks(), ["Save"], "nothing was worked");
}

#[test]
fn a_thread_is_one_name_for_the_host_wherever_it_is_used() {
    assert_eq!(thread_name(7), "thread-7");
    assert_eq!(ears(&Rig::new()).thread(), THREAD);
}

/// The words go to the real guard, `crate::screen`'s: a window of Cursio's own, found by its name, its bundle or the process it belongs to, is never lent, so no word that is heard
/// for the screen can reach it, and each of them is what it always was, the agent's.
#[test]
fn nothing_that_is_heard_reaches_cursios_own_window_because_it_is_never_lent() {
    for fake in [Fake::new("Cursio"), Fake::new("Something").with_bundle("dev.cursio.terminal"), Fake::new("Something").with_pid(std::process::id() as i32)] {
        let rig = Rig::over(fake);
        rig.open(THREAD);
        for authority in [Authority::View, Authority::Do] {
            let refusal = rig.controller.grant(THREAD, "w1", Scope::Window, authority, 600_000).unwrap_err();
            assert_eq!(refusal.code, Code::OwnWindow);
            assert_eq!(refusal.reason, crate::screen::OWN_WINDOW_REFUSAL);
        }
        let mut ears = ears(&rig);
        for words in ["stop", "show me the error", "continue", "do it", "replay on the new build", "what is that button for"] {
            assert_eq!(ears.said("c1", words), Hearing::Go, "{words}");
        }
        ears.partial("c1", "wait I want to ask");
        assert_eq!(rig.controller.lease_of(THREAD), None);
        assert!(rig.fake.shown().is_empty() && rig.fake.clicks().is_empty());
        assert_eq!((rig.fake.pauses(), rig.fake.stops()), (0, 0), "the window was not so much as touched");
        assert!(rig.told().is_empty(), "{:?}", rig.told());
    }
}
