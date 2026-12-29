//! The strip of a Thread as one value: what the host holds now and what the events say after it are the same.

use super::rig::Rig;
use super::{Asking, Authority, Doing, Ended, Event, Lent, Pause, Scope, State};
use serde_json::json;

const THREAD: &str = "thread-1";

/// What a view that was there from the start knows: every event so far, in order.
fn folded(rig: &Rig) -> State {
    let mut state = State::new(THREAD);
    for event in rig.told() {
        state.apply(&event);
    }
    state
}

/// What a view that is built now is given. It is asked first, since asking may be what ends a lease that ran out.
fn now(rig: &Rig) -> State {
    rig.controller.state(THREAD)
}

#[track_caller]
fn same(rig: &Rig, step: &str) {
    let built_late = now(rig);
    let mut from_the_start = folded(rig);
    from_the_start.last = None;
    assert_eq!(built_late, from_the_start, "{step}");
}

#[test]
fn a_view_built_late_draws_what_one_that_was_there_from_the_start_draws() {
    let rig = Rig::new();
    same(&rig, "nothing is lent");
    assert_eq!(now(&rig), State::new(THREAD));

    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    same(&rig, "lent");
    let lent: Lent = now(&rig).lent.expect("lent");
    assert_eq!((lent.app.as_str(), lent.scope, lent.authority, lent.held), ("Fixture", Scope::Window, Authority::Do, None));

    rig.needs_approval_for(&["Delete"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    same(&rig, "looked");
    rig.click(THREAD, &grant, &frame, "Delete");
    same(&rig, "asked");
    let asking: Asking = now(&rig).asking.expect("the person is asked");
    assert_eq!((asking.target.name.as_str(), asking.kind), ("Delete", "click"));
    rig.controller.approve(THREAD, &asking.id).unwrap();
    same(&rig, "answered");
    assert!(now(&rig).asking.is_none());
    assert_eq!(rig.click(THREAD, &grant, &frame, "Delete")["ok"], true);
    same(&rig, "done");

    rig.click(THREAD, &grant, &frame, "Save");
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    rig.click(THREAD, &grant, &frame, "Delete");
    assert!(now(&rig).asking.is_some());
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "pause" }));
    same(&rig, "held");
    let held = now(&rig);
    assert_eq!(held.lent.as_ref().and_then(|lent| lent.held), Some(Pause::Person), "the person's own Pause is not their hands on the mouse");
    assert!(held.asking.is_none(), "a question is taken back when the lease is held");
    rig.controller.resume(THREAD).unwrap();
    same(&rig, "gone on");
    assert_eq!(now(&rig).lent.and_then(|lent| lent.held), None);

    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    same(&rig, "stopped");
    let stopped = now(&rig);
    assert_eq!((stopped.lent, stopped.ended), (None, Some(Ended::Stopped)));

    let _again = rig.grant_for(THREAD, Authority::View, 1_000);
    same(&rig, "lent again");
    assert_eq!(now(&rig).ended, None, "a new lease clears what the last one ended in");
    rig.wait(1_000);
    same(&rig, "ran out");
    assert_eq!(now(&rig).ended, Some(Ended::Expired));

    rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.controller.thread_ended(THREAD);
    same(&rig, "the Thread ended");
    assert_eq!(now(&rig).ended, Some(Ended::ThreadEnded));
}

#[test]
fn what_the_agent_did_last_is_for_the_events_to_say() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(folded(&rig).last, Some(Doing::Looked));
    rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "show", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" } }),
    );
    assert!(matches!(folded(&rig).last, Some(Doing::Pointed(target)) if target.name == "Save"));
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert!(matches!(folded(&rig).last, Some(Doing::Worked { kind: "click", target }) if target.name == "Save"));
    let stale = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(stale["code"], "stale");
    assert!(matches!(folded(&rig).last, Some(Doing::Refused { code: super::Code::Stale, .. })));
    assert_eq!(done["ok"], true);
    assert_eq!(now(&rig).last, None, "the host does not keep it");
}

#[test]
fn what_is_of_another_thread_changes_nothing() {
    let mut state = State::new(THREAD);
    state.apply(&Event::Looked { thread: "thread-2".to_string() });
    state.apply(&Event::Ended { thread: "thread-2".to_string(), why: Ended::Stopped });
    assert_eq!(state, State::new(THREAD));
}
