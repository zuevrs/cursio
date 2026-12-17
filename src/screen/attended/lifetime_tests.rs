//! The lifetime of the lease: it is a Thread's, there is one, it runs out, and it ends with the Thread.

use super::control::MOST_LEASE_MS;
use super::rig::Rig;
use super::{Asker, Authority, Caller, Code, Controller, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

/// A `preview` of the lent window that carries the lease.
fn look_at(rig: &Rig, thread: &str, lease: &str) -> Value {
    rig.ask(&Rig::agent(thread), json!({ "v": 1, "op": "preview", "lease": lease }))
}

#[test]
fn a_thread_that_is_not_open_is_lent_nothing_and_heard_in_nothing() {
    let rig = Rig::new();
    let refusal = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::Do, 60_000).unwrap_err();
    assert_eq!(refusal.code, Code::WrongThread);
    let reply = rig.ask(&Rig::agent("thread-1"), json!({ "v": 1, "op": "preview" }));
    assert_eq!(code(&reply), "wrong_thread", "{reply}");
    assert!(rig.fake.seen().is_empty(), "nothing reached the backend");
    assert!(!rig.controller.is_open("thread-1"));
    rig.open("thread-1");
    assert!(rig.controller.is_open("thread-1"));
    rig.controller.grant("thread-1", "w1", Scope::Window, Authority::Do, 60_000).expect("an open Thread is lent the window");
    assert!(rig.controller.thread_began("").is_err() && rig.controller.thread_began(&"t".repeat(129)).is_err());
}

#[test]
fn the_lease_ends_with_its_thread_and_the_backend_is_told() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    assert_eq!(look_at(&rig, "thread-1", &grant.lease)["ok"], true);
    rig.controller.thread_ended("thread-1");
    assert_eq!(rig.controller.lease_of("thread-1"), None);
    assert_eq!(rig.fake.stops(), 1, "what the backend had queued is dropped");
    let reply = look_at(&rig, "thread-1", &grant.lease);
    assert_eq!(code(&reply), "wrong_thread", "{reply}");
    // The same word again changes nothing and tells nobody.
    rig.controller.thread_ended("thread-1");
    assert_eq!(rig.fake.stops(), 1);
    // The Thread is back (it is opened again): it has no lease from before.
    rig.open("thread-1");
    let reply = look_at(&rig, "thread-1", &grant.lease);
    assert_eq!(code(&reply), "revoked", "{reply}");
    assert!(reply["reason"].as_str().unwrap().contains("ended"), "{reply}");
}

#[test]
fn a_request_that_began_before_the_thread_ended_is_not_carried_out() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    // The person closes the Thread while the policy is still thinking about the click.
    let controller = rig.controller.clone();
    *rig.during.locked() = Some(Arc::new(move || controller.thread_ended("thread-1")));
    let reply = rig.click("thread-1", &grant, &frame, "Save");
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(rig.fake.clicks().is_empty(), "nothing was clicked for a Thread that is over");
}

#[test]
fn one_thread_holds_the_screen_and_the_other_is_told_it_is_busy() {
    let rig = Rig::new();
    let first = rig.grant("thread-1", Authority::Do);
    rig.open("thread-2");
    let refusal = rig.controller.grant("thread-2", "w1", Scope::Window, Authority::Do, 60_000).unwrap_err();
    assert_eq!(refusal.code, Code::Busy);
    let reply = rig.ask(&Rig::agent("thread-2"), json!({ "v": 1, "op": "preview" }));
    assert_eq!(code(&reply), "busy", "{reply}");
    assert_eq!(rig.controller.lease_of("thread-2"), None);
    assert_eq!(rig.controller.lease_of("thread-1"), Some(first.lease.clone()));
    // The first Thread ends: the screen is free, and the second is lent it with a lease of its own.
    rig.controller.thread_ended("thread-1");
    let second = rig.controller.grant("thread-2", "w1", Scope::Window, Authority::View, 60_000).expect("the screen is free");
    assert_ne!(second.lease, first.lease);
    // The first lease is nothing to the second Thread.
    let reply = rig.ask(&Rig::agent("thread-2"), json!({ "v": 1, "op": "preview", "lease": first.lease }));
    assert_eq!(code(&reply), "wrong_lease", "{reply}");
}

#[test]
fn a_thread_given_another_window_has_the_new_lease_and_not_the_old() {
    let rig = Rig::new();
    let first = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &first)["frame"].clone();
    let second = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::View, 60_000).unwrap();
    assert_ne!(second.lease, first.lease);
    assert_eq!(rig.controller.lease_of("thread-1"), Some(second.lease.clone()));
    let reply = rig.click("thread-1", &first, &frame, "Save");
    assert_eq!(code(&reply), "wrong_lease", "{reply}");
    assert!(rig.fake.clicks().is_empty());
    // The new lease is for looking: it does not inherit the working of the old one.
    let seen = rig.look("thread-1", &second);
    let reply = rig.click("thread-1", &second, &seen["frame"], "Save");
    assert_eq!(code(&reply), "view_only", "{reply}");
}

#[test]
fn a_clock_turned_back_does_not_make_a_lease_last_longer() {
    let rig = Rig::new();
    let grant = rig.grant_for("thread-1", Authority::Do, 10_000);
    rig.now.fetch_sub(60_000, Ordering::SeqCst);
    let reply = look_at(&rig, "thread-1", &grant.lease);
    assert_eq!(code(&reply), "expired", "{reply}");
}

#[test]
fn no_yes_is_for_longer_than_half_an_hour_or_for_no_time() {
    let rig = Rig::new();
    rig.open("thread-1");
    let long = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::View, u64::MAX).unwrap();
    assert_eq!(long.expires_ms - rig.now.load(Ordering::SeqCst), MOST_LEASE_MS);
    let none = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::View, 0).unwrap();
    assert_eq!(none.expires_ms - rig.now.load(Ordering::SeqCst), 1);
}

#[test]
fn only_the_person_lets_a_held_lease_go_on() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let agent = Rig::agent("thread-1");
    // The agent may hold itself back, and it stays held back until a person says so.
    let held = rig.ask(&agent, json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    assert_eq!(held["ok"], true, "{held}");
    assert_eq!(code(&look_at(&rig, "thread-1", &grant.lease)), "paused");
    let resume = json!({ "v": 1, "op": "resume", "lease": grant.lease });
    assert_eq!(code(&rig.ask(&agent, resume.clone())), "needs_person");
    assert_eq!(code(&rig.ask(&Asker::new("thread-1", Caller::Bot), resume)), "needs_person");
    assert_eq!(code(&look_at(&rig, "thread-1", &grant.lease)), "paused");
    assert_eq!(rig.fake.resumes(), 0, "the backend was never asked to go on");
    // The person does, and the agent has to look again before anything is done.
    rig.controller.resume("thread-1").expect("the person lets it go on");
    assert_eq!(rig.fake.resumes(), 1);
    let seen = look_at(&rig, "thread-1", &grant.lease);
    assert_eq!(seen["ok"], true, "{seen}");
    let reply = rig.click("thread-1", &grant, &seen["frame"], "Save");
    assert_eq!(reply["ok"], true, "{reply}");
}

#[test]
fn what_was_seen_before_a_pause_is_not_acted_on_after_it() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let before = rig.look("thread-1", &grant)["frame"].clone();
    rig.controller.handle(&Rig::person(), &json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    assert_eq!(rig.fake.pauses(), 1);
    rig.controller.resume("thread-1").unwrap();
    let reply = rig.click("thread-1", &grant, &before, "Save");
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(rig.fake.clicks().is_empty(), "the person had the screen meanwhile: nothing is clicked on an old sight of it");
}

#[test]
fn a_window_that_is_not_the_one_lent_ends_the_lease_when_it_would_go_on() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    rig.controller.handle(&Rig::person(), &json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    rig.fake.recreate();
    let refusal = rig.controller.resume("thread-1").unwrap_err();
    assert_eq!(refusal.code, Code::WindowGone);
    assert_eq!(rig.controller.lease_of("thread-1"), None, "the lease was for the window that was there");

    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    rig.controller.handle(&Rig::person(), &json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    rig.fake.close();
    assert_eq!(rig.controller.resume("thread-1").unwrap_err().code, Code::WindowGone);
    assert_eq!(rig.controller.lease_of("thread-1"), None);
}

#[test]
fn resume_with_nothing_held_is_nothing_and_with_nothing_lent_is_a_no() {
    let rig = Rig::new();
    rig.open("thread-1");
    assert_eq!(rig.controller.resume("thread-1").unwrap_err().code, Code::NoLease);
    let grant = rig.grant("thread-1", Authority::Do);
    rig.controller.resume("thread-1").expect("a lease that is not held back is already going on");
    assert_eq!(rig.fake.resumes(), 0);
    let wrong = rig.ask(&Rig::person(), json!({ "v": 1, "op": "resume", "lease": "lease-99" }));
    assert_eq!(code(&wrong), "wrong_lease", "{wrong}");
    assert_eq!(look_at(&rig, "thread-1", &grant.lease)["ok"], true);
}

#[test]
fn the_person_stops_whichever_thread_holds_the_screen_and_an_agent_only_its_own() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    rig.open("thread-2");
    let other = rig.ask(&Rig::agent("thread-2"), json!({ "v": 1, "op": "stop", "lease": grant.lease }));
    assert_eq!(code(&other), "wrong_thread", "{other}");
    assert_eq!(rig.controller.lease_of("thread-1"), Some(grant.lease.clone()));
    let own = rig.ask(&Rig::agent("thread-1"), json!({ "v": 1, "op": "stop", "lease": grant.lease }));
    assert_eq!(own["ok"], true, "{own}");
    assert_eq!(rig.controller.lease_of("thread-1"), None);
    let grant = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::Do, 60_000).unwrap();
    let person = rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    assert_eq!(person["ok"], true, "{person}");
    assert_eq!(look_at(&rig, "thread-1", &grant.lease)["code"], "revoked");
}

#[test]
fn a_backend_that_is_not_there_lends_nothing() {
    let bare = Controller::unwired();
    bare.thread_began("thread-1").unwrap();
    assert_eq!(bare.grant("thread-1", "w1", Scope::Window, Authority::Do, 1_000).unwrap_err().code, Code::NotConnected);
    assert_eq!(bare.resume("thread-1").unwrap_err().code, Code::NoLease);
}
