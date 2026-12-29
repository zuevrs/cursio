//! The window that is lent, at the line between the person's yes, the controller and the platform: it is lent as it was chosen (its number and its app, and no other window in the place of the
//! one that was chosen), and a lease whose window was closed, or whose number is another process's now, is over at the next tick and not when its time is out, with nothing lent in its place.
//!
//! The platform is a stand-in: no window, screen, key or permission of a computer is touched.

use super::rig::ALONE;
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Code, Consent, Ended, Event, Live, Picked, Response, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

const THREAD: &str = "thread-1";

/// An assembly over the stand-ins, with a Thread that a person is at. The one controller of the process is this one until it is dropped.
struct Opened {
    live: Arc<Live>,
    machine: Arc<Machine>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        uninstall();
    }
}

fn opened() -> Opened {
    let alone = ALONE.locked();
    uninstall();
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let machine = Arc::new(Machine::new());
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), Arc::new(Port::new())).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    Opened { live, machine, _alone: alone }
}

fn lease_of(open: &Opened) -> Option<String> {
    open.live.controller().lease_of(THREAD)
}

/// What the controller tells from now on, in order.
fn heard(open: &Opened) -> Arc<Mutex<Vec<Event>>> {
    let told = Arc::new(Mutex::new(Vec::<Event>::new()));
    let into = told.clone();
    open.live.controller().subscribe(move |event| into.locked().push(event.clone()));
    told
}

/// How often the platform was asked for something, by the word that it was asked in.
fn times(open: &Opened, word: &str) -> usize {
    open.machine.said().iter().filter(|line| line.starts_with(word)).count()
}

/// How the leases that ended were ended, in order.
fn ends(told: &Mutex<Vec<Event>>) -> Vec<String> {
    told.locked().iter().filter_map(|event| if let Event::Ended { why, .. } = event { Some(format!("{why:?}")) } else { None }).collect()
}

/// The code that a call of the tool that was refused says.
fn refusal_code(reply: &Value) -> String {
    let said: Value = serde_json::from_str(reply["content"][0]["text"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
    said["evidence"]["code"].as_str().unwrap_or("").to_string()
}

#[test]
fn a_window_is_lent_only_if_the_app_that_has_its_number_is_the_one_that_was_chosen() {
    let open = opened();
    // The list showed a window of another app at that number; what has the number now is the stand-in's window, of Notes.
    let refused = open.live.share_chosen(THREAD, 7, "Safari", Authority::Do, 60_000).expect_err("a window of another app is not the one that was chosen");
    assert_eq!(refused.code, Code::WindowGone);
    assert!(lease_of(&open).is_none(), "nothing was lent");
    assert_eq!(times(&open, "arm"), 0, "and the platform was not armed on it: {:?}", open.machine.said());
    assert_eq!(times(&open, "pick"), 1, "the platform was asked which window has the number, once, and what it said was not taken");

    let lent = open.live.share_chosen(THREAD, 7, "Notes", Authority::Do, 60_000).expect("the window of the chosen app is lent");
    assert_eq!(lease_of(&open), Some(lent.lease));
    assert_eq!(times(&open, "arm"), 1);
}

#[test]
fn the_app_is_compared_as_a_person_reads_it_and_a_list_that_named_none_says_nothing_against_any() {
    for (chosen, lent) in [("Notes", true), ("  notes ", true), ("NOTES", true), ("", true), ("Note", false), ("Notes Pro", false), ("Safari", false)] {
        let open = opened();
        let said = open.live.share_chosen(THREAD, 7, chosen, Authority::View, 60_000);
        assert_eq!(said.is_ok(), lent, "{chosen:?}: {said:?}");
    }
}

#[test]
fn a_window_that_has_no_app_now_is_not_the_one_that_was_chosen_by_its_app() {
    let open = opened();
    *open.machine.picks.locked() = Ok(Picked { window: "w1".to_string(), generation: "g1".to_string(), app: String::new(), title: "Notes".to_string() });
    assert!(open.live.share_chosen(THREAD, 7, "Notes", Authority::View, 60_000).is_err(), "a window that names no app is not the one that was seen to have one");
    assert!(lease_of(&open).is_none());
    // Even when the list had no app to compare, the controller needs an app to rule out our own window.
    assert!(open.live.share_chosen(THREAD, 7, "", Authority::View, 60_000).is_err());
    assert!(lease_of(&open).is_none());
    *open.machine.picks.locked() = Ok(Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() });
    open.live.share_chosen(THREAD, 7, "Notes", Authority::View, 60_000).expect("a fresh named pick is allowed");
}

#[test]
fn a_yes_that_is_refused_for_its_app_leaves_nothing_lent_even_when_a_lease_was_being_replaced() {
    let open = opened();
    open.live.share_chosen(THREAD, 7, "Notes", Authority::View, 60_000).expect("lent to look");
    let refused = open.live.share_chosen(THREAD, 7, "Safari", Authority::Do, 60_000).expect_err("refused");
    assert_eq!(refused.code, Code::WindowGone);
    assert!(lease_of(&open).is_none(), "the look that was lent is not left lent for a yes that did not come to be");
}

#[test]
fn a_window_that_is_lost_ends_its_lease_at_the_next_tick_and_nothing_is_lent_in_its_place() {
    let open = opened();
    open.live.share_chosen(THREAD, 7, "Notes", Authority::Do, 600_000).expect("lent");
    let told = heard(&open);
    let (picks, arms) = (times(&open, "pick"), times(&open, "arm"));

    // Nothing is asked of the window: the platform says it is gone, and the lease is over at the tick, not when its ten minutes are out.
    *open.machine.window_lost.locked() = Some("closed".to_string());
    open.live.poll();
    open.live.poll();
    assert_eq!(ends(&told), [format!("{:?}", Ended::WindowGone)], "told once, as a window that went");
    assert!(lease_of(&open).is_none());
    assert!(open.machine.said().iter().any(|line| line == "call stop"), "the platform was told to drop what it had queued: {:?}", open.machine.said());
    assert_eq!((times(&open, "pick"), times(&open, "arm")), (picks, arms), "no other window was bound in its place");
    let late = open.live.call(THREAD, &json!({ "op": "preview" }));
    assert_eq!((late["isError"].clone(), refusal_code(&late)), (json!(true), Code::NoLease.word().to_string()), "a call that comes after is for no lease: {late}");

    // The person chooses again and says yes again: the platform is on the window that is there now, and that lease is not lost.
    *open.machine.window_lost.locked() = None;
    open.live.share_chosen(THREAD, 7, "Notes", Authority::Do, 600_000).expect("a fresh choice and a fresh yes lend");
    open.live.poll();
    assert!(lease_of(&open).is_some(), "a window that is not lost keeps its lease");
    assert_eq!(ends(&told), [format!("{:?}", Ended::WindowGone)], "and the new lease was not ended");
}

#[test]
fn a_loss_that_the_platform_names_when_nothing_is_lent_ends_nothing() {
    let open = opened();
    let told = heard(&open);
    *open.machine.window_lost.locked() = Some("closed".to_string());
    open.live.poll();
    assert!(told.locked().is_empty(), "{:?}", told.locked());
    assert!(lease_of(&open).is_none());
}
