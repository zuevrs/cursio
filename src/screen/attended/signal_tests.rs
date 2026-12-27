//! The person's hands and voice: what holds the lease back, what takes it away, and what only the person lets go on.

use super::rig::Rig;
use super::{Authority, DOUBLE_ESC_MS, Ended, Event, Pause, Signal};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn held_for(rig: &Rig) -> Vec<Pause> {
    rig.told()
        .into_iter()
        .filter_map(|event| match event {
            Event::Held { why, .. } => Some(why),
            _ => None,
        })
        .collect()
}

#[test]
fn an_interruption_reaches_the_window_before_writing_the_log_can_delay_it() {
    for signal in [Signal::Question { thread: THREAD.into() }, Signal::FocusLost, Signal::Stop, Signal::WindowGone, Signal::EscapeTwice] {
        let fake = Arc::new(super::fake::Fake::new("Fixture"));
        let observed = Arc::new(std::sync::Mutex::new(Vec::new()));
        let controller = super::Controller::new(fake.clone()).with_log({
            let observed = observed.clone();
            move |_| observed.locked().push((fake.pauses(), fake.stops()))
        });
        controller.thread_began(THREAD).unwrap();
        controller.grant(THREAD, "w1", super::Scope::Window, Authority::Do, 60_000).unwrap();
        observed.locked().clear();
        let expected = if matches!(signal, Signal::Question { .. } | Signal::FocusLost) { (1, 0) } else { (0, 1) };
        assert!(controller.signal(signal));
        assert_eq!(observed.locked().first().copied(), Some(expected));
    }
}

#[test]
fn a_hand_on_the_mouse_holds_the_lease_and_the_backend_drops_what_it_had_queued_once() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let seen = rig.look(THREAD, &grant);
    assert!(rig.controller.signal(Signal::ManualInput));
    for _ in 0..5 {
        assert!(!rig.controller.signal(Signal::ManualInput), "it is held already: nothing changes");
    }
    assert_eq!(rig.fake.pauses(), 1, "the backend was told once, not once for every move of the mouse");
    assert_eq!(held_for(&rig), [Pause::Manual]);
    let refused = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(code(&refused), "paused", "{refused}");
    assert!(rig.fake.clicks().is_empty());
    assert!(rig.logged().contains("attended: held back (manual input)"), "{}", rig.logged());
}

#[test]
fn with_nothing_lent_every_signal_changes_nothing_and_asks_nothing() {
    let rig = Rig::new();
    for signal in [
        Signal::ManualInput,
        Signal::FocusLost,
        Signal::Question { thread: THREAD.to_string() },
        Signal::Escape,
        Signal::Escape,
        Signal::Stop,
        Signal::Resume,
        Signal::WindowGone,
    ] {
        assert!(!rig.controller.signal(signal.clone()), "{signal:?}");
    }
    assert!(rig.fake.ops().is_empty(), "the window was not asked anything: {:?}", rig.fake.ops());
    assert!(rig.told().is_empty());
}

#[test]
fn a_lost_focus_and_a_question_hold_it_back_for_their_own_reasons() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    rig.look(THREAD, &grant);
    assert!(!rig.controller.signal(Signal::Question { thread: "thread-2".to_string() }), "a question to another Thread is not this one's");
    assert!(rig.controller.signal(Signal::Question { thread: THREAD.to_string() }));
    assert!(!rig.controller.signal(Signal::FocusLost), "the first reason stands: a second does not hide it");
    assert_eq!(held_for(&rig), [Pause::Question]);
    assert!(rig.controller.signal(Signal::Resume));

    let again = rig.look(THREAD, &grant);
    assert_eq!(again["ok"], true, "{again}");
    assert!(rig.controller.signal(Signal::FocusLost));
    assert_eq!(held_for(&rig), [Pause::Question, Pause::Focus]);
    let refused = rig.look(THREAD, &grant);
    assert_eq!(code(&refused), "paused");
    assert!(refused["reason"].as_str().is_some_and(|reason| reason.contains("not in front")), "{refused}");
}

#[test]
fn what_was_asked_of_the_person_is_taken_back_when_the_lease_is_held() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&["Delete"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval");
    let id = rig.question().expect("the person is asked");
    assert!(rig.controller.signal(Signal::ManualInput));
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id: gone, .. } if *gone == id)));
    assert!(rig.controller.approve(THREAD, &id).is_err(), "nobody is waiting for it");
}

#[test]
fn a_request_in_the_middle_of_things_is_not_carried_out_after_the_person_acted() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let controller = Arc::clone(&rig.controller);
    *rig.during.locked() = Some(Arc::new(move || {
        controller.signal(Signal::ManualInput);
    }));
    let reply = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(code(&reply), "paused", "{reply}");
    assert!(rig.fake.clicks().is_empty(), "nothing was clicked after the hand moved");
}

#[test]
fn two_escapes_the_platform_counted_take_the_lease_away_as_firmly_as_the_stop_button_and_are_told_as_what_they_were() {
    for (signal, ended_as, logged) in [(Signal::EscapeTwice, "Escape", "double Escape"), (Signal::Stop, "Stopped", "stop")] {
        let rig = Rig::new();
        let grant = rig.grant(THREAD, Authority::Do);
        let seen = rig.look(THREAD, &grant);
        assert!(rig.controller.signal(signal.clone()), "{signal:?}");
        assert!(!rig.controller.signal(signal.clone()), "{signal:?}: a lease that is over is not taken away twice");
        assert_eq!(rig.fake.stops(), 1, "{signal:?}: the backend dropped what it had queued");
        let refused = rig.click(THREAD, &grant, &seen["frame"], "Save");
        assert_eq!(code(&refused), "revoked", "{signal:?}: {refused}");
        assert!(rig.fake.clicks().is_empty(), "{signal:?}: nothing was done after it");
        let ends: Vec<String> = rig.told().iter().filter_map(|event| if let Event::Ended { why, .. } = event { Some(format!("{why:?}")) } else { None }).collect();
        assert_eq!(ends, [ended_as], "{signal:?}: told once, as what it was");
        assert!(rig.logged().contains(&format!("lease taken away ({logged})")), "{signal:?}: {}", rig.logged());
    }
}

#[test]
fn two_escapes_in_quick_succession_take_the_lease_away_and_one_does_not() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let seen = rig.look(THREAD, &grant);
    assert!(!rig.controller.signal(Signal::Escape), "one Escape is the app's own");
    assert_eq!(rig.look(THREAD, &grant)["ok"], true);
    rig.wait(DOUBLE_ESC_MS + 1);
    assert!(!rig.controller.signal(Signal::Escape), "too late to be the second");
    rig.wait(DOUBLE_ESC_MS);
    assert!(rig.controller.signal(Signal::Escape), "the second soon after the first");
    assert_eq!(rig.fake.stops(), 1, "the backend dropped what it had queued");
    let refused = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(code(&refused), "revoked", "{refused}");
    assert!(rig.told().iter().any(|event| matches!(event, Event::Ended { why: Ended::Escape, .. })), "two Escapes are their own reason");
    assert!(rig.logged().contains("lease taken away (double Escape)"), "{}", rig.logged());
}

#[test]
fn an_escape_with_nothing_lent_is_forgotten() {
    let rig = Rig::new();
    assert!(!rig.controller.signal(Signal::Escape));
    let grant = rig.grant(THREAD, Authority::Do);
    assert!(!rig.controller.signal(Signal::Escape), "the first one before the lease was nobody's second");
    assert_eq!(rig.look(THREAD, &grant)["ok"], true);
}

#[test]
fn the_stop_word_and_a_window_that_is_gone_take_it_away() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    rig.look(THREAD, &grant);
    assert!(rig.controller.signal(Signal::Stop));
    assert!(!rig.controller.signal(Signal::Stop), "it is over");
    assert_eq!(code(&rig.look(THREAD, &grant)), "revoked");

    let grant = rig.grant(THREAD, Authority::Do);
    rig.look(THREAD, &grant);
    assert!(rig.controller.signal(Signal::WindowGone));
    let gone = rig.look(THREAD, &grant);
    assert_eq!(code(&gone), "window_gone", "{gone}");
    assert_eq!(rig.fake.stops(), 2);
}

#[test]
fn going_on_is_the_persons_and_the_agent_has_to_look_again() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let seen = rig.look(THREAD, &grant);
    assert!(!rig.controller.signal(Signal::Resume), "it was not held");
    rig.controller.signal(Signal::FocusLost);
    assert!(rig.controller.signal(Signal::Resume));
    assert_eq!(rig.fake.resumes(), 1, "the window was looked at again first");
    assert!(rig.told().iter().any(|event| matches!(event, Event::Resumed { .. })));
    let stale = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(code(&stale), "stale", "{stale}");
    let fresh = rig.look(THREAD, &grant);
    assert_eq!(rig.click(THREAD, &grant, &fresh["frame"], "Save")["ok"], true);

    // A window that went while it was held is not gone on from.
    rig.controller.signal(Signal::ManualInput);
    rig.fake.close();
    assert!(!rig.controller.signal(Signal::Resume));
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone");
}

#[test]
fn no_word_of_an_agent_is_a_signal() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let agent = Rig::agent(THREAD);
    for op in ["signal", "manual_input", "focus_lost", "escape", "go_on"] {
        let reply = rig.ask(&agent, json!({ "v": 1, "op": op, "lease": grant.lease }));
        assert_eq!(code(&reply), "bad_request", "{op}: {reply}");
    }
    assert_eq!(code(&rig.ask(&agent, json!({ "v": 1, "op": "resume", "lease": grant.lease }))), "needs_person");
    assert_eq!(rig.fake.pauses(), 0);
}

#[test]
fn a_pause_and_an_end_say_who_it_was_that_asked() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let held = |rig: &Rig, who: &super::Asker| rig.ask(who, json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    held(&rig, &Rig::person());
    rig.controller.resume(THREAD).unwrap();
    held(&rig, &Rig::agent(THREAD));
    rig.controller.resume(THREAD).unwrap();
    rig.controller.signal(Signal::ManualInput);
    assert_eq!(held_for(&rig), [Pause::Person, Pause::Agent, Pause::Manual]);

    // The agent that says it is done is not the person who stops it, and neither is two Escapes.
    let ended = |rig: &Rig| -> Vec<Ended> {
        rig.told()
            .into_iter()
            .filter_map(|event| match event {
                Event::Ended { why, .. } => Some(why),
                _ => None,
            })
            .collect()
    };
    rig.ask(&Rig::agent(THREAD), json!({ "v": 1, "op": "stop", "lease": grant.lease }));
    let told = rig.look(THREAD, &grant);
    assert_eq!((code(&told), ended(&rig)), ("revoked", vec![Ended::Agent]), "{told}");
    assert!(told["reason"].as_str().is_some_and(|reason| reason.contains("agent")), "{told}");
    let grant = rig.grant(THREAD, Authority::Do);
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop", "lease": grant.lease }));
    assert_eq!(ended(&rig), [Ended::Agent, Ended::Stopped]);
}

#[test]
fn the_platform_cannot_finish_resuming_after_the_lease_deadline() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 500);
    assert!(rig.controller.signal(Signal::FocusLost));
    let now = rig.now.clone();
    rig.fake.after("resume", move || {
        now.store(grant.expires_ms, std::sync::atomic::Ordering::SeqCst);
    });
    assert!(!rig.controller.signal(Signal::Resume));
    assert_eq!(rig.controller.lease_of(THREAD), None);
    assert_eq!(rig.fake.stops(), 1);
    assert!(!rig.told().iter().any(|event| matches!(event, Event::Resumed { .. })));
    let next = rig.grant(THREAD, Authority::Do);
    assert_eq!(rig.look(THREAD, &next)["ok"], true);
}
