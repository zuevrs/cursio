//! A press that the window refused, as the agent's own tool tells it and holds it, end to end: the real adapter of the agent, the controller, and a stand-in for the Mac's adapter that says
//! `occluded`, as the Mac does when another window is over the button. The person asks again the way the composer sends words. No window of the system, no agent and no display.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, the_mac};
use crate::screen::attended::{Adapter, Authority, Consent, Ears, Hearing, Live, Response, uninstall};
use crate::screen::attended_host::tests::{THREAD, initialize, said};
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// An assembly over the real adapter of the agent and a Mac that says another window is over every press, until `covered` is turned off. The Thread has the window lent for work.
struct Window {
    live: Arc<Live>,
    machine: Arc<Machine>,
    covered: Arc<AtomicBool>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Window {
    fn drop(&mut self) {
        uninstall();
    }
}

fn covered_window() -> Window {
    let alone = ALONE.locked();
    uninstall();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let base = the_mac(asked.clone());
    let covered = Arc::new(AtomicBool::new(true));
    let machine = Arc::new(Machine::over(asked, {
        let covered = covered.clone();
        move |request: &Value| {
            let answer = base(request);
            if request["op"] == "act" && covered.load(Ordering::SeqCst) {
                let reason = "the element is covered by another window, or has no place that could be seen: nothing is pressed under it";
                return json!({ "ok": false, "reason": reason, "evidence": { "code": "occluded", "state": "running" } });
            }
            answer
        }
    }));
    let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), agent).expect("it opens");
    // Observe the eventual authorized press just as the station does.
    live.look_after_steps();
    live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    Window { live, machine, covered, _alone: alone }
}

fn call(open: &Window, arguments: Value) -> (Value, bool) {
    said(&open.live.call(THREAD, &arguments))
}

/// How many times the Mac was asked to press.
fn presses(open: &Window) -> usize {
    open.machine.asked.locked().iter().filter(|request| request["op"] == "act").count()
}

#[test]
fn after_a_refused_named_press_a_look_and_a_press_by_selector_are_held_until_the_person_asks_again() {
    let open = covered_window();
    // The person asked for one press, by the two fields that the tool has for it, and the Mac says that another window is over the button.
    let (first, was_error) = call(&open, json!({ "op": "act", "button": "Save" }));
    assert!(was_error && first["ok"] == false, "{first}");
    assert_eq!(presses(&open), 1, "the Mac was asked to press: {first}");

    // The agent looks, which is allowed, and then presses by a selector of what it saw, which the person did not ask for.
    let (looked, was_error) = call(&open, json!({ "op": "preview" }));
    assert!(!was_error, "{looked}");
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
    let by_selector = json!({ "op": "act", "frame": looked["tree"]["frame"].clone(), "selector": { "id": save["id"] }, "action": { "kind": "press" } });
    let (held, was_error) = call(&open, by_selector.clone());
    assert!(was_error && held["ok"] == false, "{held}");
    assert_eq!(presses(&open), 1, "the Mac was not asked to press again");
    let (again, was_error) = call(&open, json!({ "op": "act", "button": "Save" }));
    assert!(was_error && again["ok"] == false, "{again}");
    assert_eq!(presses(&open), 1, "the named press is held as the press by selector is");

    // The window is free and the person asks again, the way the composer sends their words: the press goes through, once.
    open.covered.store(false, Ordering::SeqCst);
    let ears = Ears::shared(THREAD).expect("the controller of the window is installed");
    ears.agent_works(false);
    assert_eq!(ears.typed("I want you to save the file"), Hearing::Go);
    let (pressed, was_error) = call(&open, by_selector);
    // The newly requested press has a complete readback even though Save stays enabled.
    assert!(!was_error && pressed["ok"] == true, "{pressed}");
    assert_eq!(pressed["evidence"]["next"], "check_goal", "{pressed}");
    assert_eq!(pressed["effect"], "unchanged", "{pressed}");
    assert_eq!(presses(&open), 2);
}
