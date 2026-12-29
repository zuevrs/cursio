//! Words that come late, to a Thread whose lease was held back or taken away after the talk that they are of was opened.
//!
//! The recognizer gives the last words of a talk some time after they were said, and a hand on the mouse or a question can hold the lease back in between. The ears are told when each
//! opening of the microphone began (`Ears::opened`), the controller knows when each hold did, and words let go of a hold only if they began after it. Old words are the agent's, as every
//! word that is no word for the screen is, and they never lend, work or let go. All of it is the controller over the stand-in window of `rig`, with a clock that moves only when it is
//! told to: no microphone, no recognizer, no window of the system and no agent.

use super::rig::Rig;
use super::{Adapter, Authority, Ears, Event, Grant, Heard, Hearing, Mic, Scope, Signal};
use crate::screen::attended_voice;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const THREAD: &str = "thread-1";

fn ears_of(rig: &Rig, thread: &str) -> Ears {
    Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), thread)
}

fn ears(rig: &Rig) -> Ears {
    ears_of(rig, THREAD)
}

/// Whether the lease is held back, as the agent that holds it finds out when it looks.
fn held(rig: &Rig, thread: &str, grant: &Grant) -> bool {
    rig.look(thread, grant)["code"] == "paused"
}

fn done(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

fn told_of(rig: &Rig, wanted: fn(&Event) -> bool) -> usize {
    rig.told().iter().filter(|event| wanted(event)).count()
}

fn resumed(rig: &Rig) -> usize {
    told_of(rig, |event| matches!(event, Event::Resumed { .. }))
}

/// Every kind of word a person has for the screen, and some that are not.
const EVERY_WORD: [&str; 6] = ["continue", "stop", "show me the error", "do it", "replay on the new build", "what is that button for"];

/// A talk opens, the person speaks into it, and while the recognizer is still at work their hand is on the mouse: the lease is held back, a second and a half before the words arrive.
fn a_talk_and_then_the_hand(rig: &Rig, ears: &mut Ears, capture: &str) {
    ears.opened(capture, Duration::ZERO);
    rig.wait(1_000);
    assert!(rig.controller.signal(Signal::ManualInput));
    rig.wait(1_500);
}

#[test]
fn the_late_words_of_a_talk_that_was_open_before_the_hand_came_do_not_let_the_newer_hold_go() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    assert!(held(&rig, THREAD, &grant));
    assert_eq!(ears.said("c1", "continue"), Hearing::Go, "no word for the screen: it goes on as a message");
    assert!(held(&rig, THREAD, &grant), "the newer hold stands");
    assert_eq!((rig.fake.resumes(), resumed(&rig)), (0, 0));
    // The reply to the hold is a talk that was opened after it: that one lets it go.
    ears.opened("c2", Duration::ZERO);
    rig.wait(900);
    let heard = ears.said("c2", "continue");
    assert!(done(&heard), "{heard:?}");
    assert!(!held(&rig, THREAD, &grant));
    assert_eq!((rig.fake.resumes(), resumed(&rig)), (1, 1));
}

#[test]
fn a_talk_is_newer_than_a_hold_by_when_its_sound_began_and_not_by_when_its_words_came() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    assert!(rig.controller.signal(Signal::ManualInput));
    // Opened in the very millisecond of the hold: the order is not known, and it is taken as the hold being the newer.
    ears.opened("c1", Duration::ZERO);
    rig.wait(2_000);
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    // Opened after the hold, with the sound from before it (a talk that began by speaking over the voice): as old as that sound.
    ears.opened("c2", Duration::from_millis(2_500));
    assert_eq!(ears.said("c2", "continue"), Hearing::Go);
    assert!(held(&rig, THREAD, &grant));
    // Opened after it with the sound from after it, and the words that come a long time later are as new as the talk.
    ears.opened("c3", Duration::from_millis(1_500));
    rig.wait(30_000);
    assert!(done(&ears.said("c3", "continue")));
    assert!(!held(&rig, THREAD, &grant));
}

#[test]
fn a_second_hold_after_going_on_is_a_newer_fact_again() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    assert!(rig.controller.signal(Signal::ManualInput));
    rig.wait(500);
    ears.opened("c1", Duration::ZERO);
    rig.wait(500);
    assert!(done(&ears.said("c1", "continue")));
    // The talk that let it go is open no more, and its name is no use for the next hold.
    rig.wait(500);
    assert!(rig.controller.signal(Signal::FocusLost));
    rig.wait(500);
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    assert!(held(&rig, THREAD, &grant));
    ears.opened("c2", Duration::ZERO);
    rig.wait(500);
    assert!(done(&ears.said("c2", "continue")));
    assert_eq!(rig.fake.resumes(), 2);
}

#[test]
fn a_late_stop_still_takes_the_lease_back_and_after_it_nothing_late_gives_anything() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    let heard = ears.said("c1", "stop");
    assert!(done(&heard), "{heard:?}");
    assert_eq!(rig.controller.lease_of(THREAD), None);
    assert_eq!(rig.look(THREAD, &grant)["code"], "revoked");
    let lent = told_of(&rig, |event| matches!(event, Event::Lent { .. }));
    for words in EVERY_WORD {
        assert_eq!(ears.said("c1", words), Hearing::Go, "{words}");
    }
    assert_eq!(rig.controller.lease_of(THREAD), None, "a late word lends nothing");
    assert_eq!((told_of(&rig, |event| matches!(event, Event::Lent { .. })), resumed(&rig)), (lent, 0));
    assert!(rig.fake.clicks().is_empty(), "and works nothing");
}

#[test]
fn late_words_find_nothing_to_let_go_of_where_the_lease_was_revoked_or_ran_out_or_its_thread_is_over() {
    let ends: [(&str, fn(&Rig)); 3] = [
        ("the window is gone", |rig| {
            rig.controller.signal(Signal::WindowGone);
        }),
        ("the time is out", |rig| rig.wait(700_000)),
        ("the Thread is over", |rig| rig.controller.thread_ended(THREAD)),
    ];
    for (end, make) in ends {
        let rig = Rig::new();
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let mut ears = ears(&rig);
        a_talk_and_then_the_hand(&rig, &mut ears, "c1");
        make(&rig);
        rig.wait(1_000);
        for words in EVERY_WORD {
            assert_eq!(ears.said("c1", words), Hearing::Go, "{end}: {words}");
        }
        assert_eq!(rig.controller.lease_of(THREAD), None, "{end}: a late word lends nothing");
        assert_eq!((resumed(&rig), told_of(&rig, |event| matches!(event, Event::Lent { .. }))), (0, 1), "{end}");
        assert!(rig.fake.clicks().is_empty() && rig.fake.resumes() == 0, "{end}");
        assert_ne!(rig.look(THREAD, &grant)["ok"], true, "{end}: what the agent held is nothing");
    }
}

#[test]
fn a_hold_of_the_lease_that_came_after_is_not_let_go_by_a_talk_of_the_lease_before() {
    let rig = Rig::new();
    let first = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    ears.opened("c1", Duration::ZERO);
    rig.wait(1_000);
    // The person takes the window back and lends it again; the hand is then on it, and the talk is older than both.
    rig.controller.signal(Signal::Stop);
    let second = rig.controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 600_000).expect("the window is lent again");
    assert_ne!(first.lease, second.lease);
    rig.wait(500);
    assert!(rig.controller.signal(Signal::ManualInput));
    rig.wait(500);
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    assert!(held(&rig, THREAD, &second));
    assert_eq!(rig.look(THREAD, &first)["ok"], false, "and the lease before is nothing to anyone");
    ears.opened("c2", Duration::ZERO);
    rig.wait(500);
    assert!(done(&ears.said("c2", "continue")));
    assert!(!held(&rig, THREAD, &second));
}

#[test]
fn what_one_thread_heard_is_no_age_for_another_and_its_words_let_go_of_nothing_that_is_not_its_own() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.open("thread-2");
    let (mut one, mut two) = (ears(&rig), ears_of(&rig, "thread-2"));
    one.opened("c1", Duration::ZERO);
    two.opened("c2", Duration::ZERO);
    rig.wait(1_000);
    assert!(rig.controller.signal(Signal::ManualInput));
    // The other Thread's talk that opened after the hold has nothing of the first Thread's to let go of.
    two.opened("c3", Duration::ZERO);
    rig.wait(500);
    assert_eq!(two.said("c3", "continue"), Hearing::Go);
    assert!(held(&rig, THREAD, &grant));
    // The first Thread's own old talk has not either, and its own new one has.
    assert_eq!(one.said("c1", "continue"), Hearing::Go);
    assert!(held(&rig, THREAD, &grant));
    one.opened("c4", Duration::ZERO);
    rig.wait(500);
    assert!(done(&one.said("c4", "continue")));
    assert!(!held(&rig, THREAD, &grant));
}

#[test]
fn words_that_come_out_of_order_are_no_newer_than_the_talk_that_they_are_of() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    // The person began another talk after their hand was on it, and the last words of the one before come while it is going on.
    ears.opened("c2", Duration::ZERO);
    rig.wait(300);
    assert_eq!(ears.said("c1", "continue"), Hearing::Go, "of the talk before");
    assert!(held(&rig, THREAD, &grant));
    // Words that may still change let go of nothing, whichever talk they are of; only the last words of the newer one do.
    ears.partial("c2", "continue");
    ears.partial("c1", "continue");
    assert!(held(&rig, THREAD, &grant));
    assert!(done(&ears.said("c2", "continue")));
    assert!(!held(&rig, THREAD, &grant));
    // And the last words of the older one, said again after, are no more than words to the agent: nothing is held, so nothing is let go of.
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    assert_eq!(rig.fake.resumes(), 1);
}

#[test]
fn what_has_no_age_or_comes_from_no_trusted_place_never_lets_a_hold_go() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    assert!(rig.controller.signal(Signal::ManualInput));
    rig.wait(2_000);
    let front: Arc<dyn Adapter> = Arc::new(attended_voice::handle);
    let hear = |said: Value, mic: Option<&Mic>| rig.controller.hear(&*front, THREAD, &said, mic);
    let mic = Mic { capture: "c1".to_string(), latest: 0 };
    let fresh = rig.now.load(std::sync::atomic::Ordering::SeqCst);
    let kept = |heard: Heard, what: &str| {
        assert!(!matches!(heard, Heard::Asked { .. }), "{what}: {heard:?}");
        assert!(held(&rig, THREAD, &grant), "{what}");
    };
    kept(hear(json!({ "kind": "final", "source": "voice", "text": "continue", "capture": "c1" }), None), "a voice with no microphone to say when");
    kept(hear(json!({ "kind": "final", "source": "voice", "text": "continue", "capture": "c1" }), Some(&mic)), "an opening that the host never told");
    kept(
        hear(json!({ "kind": "final", "source": "voice", "text": "continue", "capture": "c1", "at_ms": fresh }), Some(&mic)),
        "an age that the words say of themselves, and no opening",
    );
    kept(hear(json!({ "kind": "final", "text": "continue", "capture": "c1" }), Some(&mic)), "words with no origin are a voice's");
    kept(hear(json!({ "kind": "final", "source": "typed", "text": "continue" }), Some(&mic)), "typed words that say they have a microphone");
    kept(hear(json!({ "kind": "final", "source": "clipboard", "text": "continue" }), None), "an origin that is not known");
    // The keyboard is the person's, and the words that it makes are made now.
    let heard = hear(json!({ "kind": "final", "source": "typed", "text": "continue" }), None);
    assert!(matches!(heard, Heard::Asked { consume: true, .. }), "{heard:?}");
    assert!(!held(&rig, THREAD, &grant));
}

#[test]
fn the_persons_own_button_and_their_typed_words_let_a_hold_go_whatever_was_said_before() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    assert!(rig.controller.resume(THREAD).is_ok(), "the button is a hand on the screen, and now");
    assert!(!held(&rig, THREAD, &grant));
    assert!(rig.controller.signal(Signal::FocusLost));
    assert!(done(&ears.typed("continue")));
    assert!(!held(&rig, THREAD, &grant));
    assert_eq!(rig.fake.resumes(), 2);
}

#[test]
fn the_words_that_are_not_for_the_screen_go_on_to_their_thread_whatever_is_held_or_old() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    for words in ["what is that button for", "refactor the parser", "continue", "thank you"] {
        assert_eq!(ears.said("c1", words), Hearing::Go, "{words}");
    }
    assert!(held(&rig, THREAD, &grant));
    assert_eq!(told_of(&rig, |event| matches!(event, Event::Held { .. })), 1, "held back once, by the hand that was first");
    // With nothing held, going on is nothing to let go of, and the words are the agent's as they were.
    ears.opened("c2", Duration::ZERO);
    rig.wait(500);
    assert!(done(&ears.said("c2", "continue")));
    ears.opened("c3", Duration::ZERO);
    rig.wait(500);
    assert_eq!(ears.said("c3", "continue"), Hearing::Go);
    assert_eq!(rig.fake.resumes(), 1);
}

#[test]
fn no_word_that_comes_late_replays_after_the_window_was_replaced() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    let mut ears = ears(&rig);
    a_talk_and_then_the_hand(&rig, &mut ears, "c1");
    // The window is replaced: the lease goes with the old one, and the person lends the new one.
    rig.fake.recreate();
    assert!(rig.controller.signal(Signal::WindowGone));
    let second = rig.grant_for(THREAD, Authority::Do, 600_000);
    assert_ne!(second.generation, grant.generation);
    for words in ["replay on the new build", "do it", "continue"] {
        let heard = ears.said("c1", words);
        assert!(!done(&heard), "{words}: {heard:?}");
    }
    assert_eq!(rig.fake.clicks(), ["Save"], "nothing was done to the new build");
    assert_eq!(rig.fake.resumes(), 0);
    assert_eq!(rig.look(THREAD, &second)["ok"], true, "and the new lease is as the person lent it");
}
