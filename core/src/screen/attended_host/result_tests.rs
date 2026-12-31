//! What the agent's own tool is told of a step, end to end: the real adapter of the agent, the controller that looks at the window again once a step was done, and a stand-in for
//! the Mac's adapter that shows another window once Save was pressed. No window of the system, no agent and no display.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, OUTLINE, the_mac};
use crate::screen::attended::{Adapter, Authority, Consent, Live, Response, uninstall};
use crate::screen::attended_host::tests::{THREAD, assert_unverified_dispatch, initialize, said};
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

/// An assembly that is open over the real adapter of the agent and a platform of the test's own, with the controller told to look at the window after a step as the window's
/// own process has it. The one controller of the process is this one until it is dropped.
struct Window {
    live: Arc<Live>,
    machine: Arc<Machine>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Window {
    fn drop(&mut self) {
        uninstall();
    }
}

fn opened_over(machine: Machine) -> Window {
    let alone = ALONE.locked();
    uninstall();
    let machine = Arc::new(machine);
    let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), agent).expect("it opens");
    live.look_after_steps();
    Window { live, machine, _alone: alone }
}

/// The same dispatch can be followed by a changed label or a change to the actual button.
fn showing_after_a_press(outline: String, elements: usize) -> Machine {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let base = the_mac(asked.clone());
    let pressed = Arc::new(AtomicBool::new(false));
    Machine::over(asked, move |request: &Value| {
        let mut answer = base(request);
        match request["op"].as_str() {
            Some("act") if answer["ok"] == true => pressed.store(true, Ordering::SeqCst),
            Some("preview") if pressed.load(Ordering::SeqCst) => {
                answer["tree"] = json!(outline);
                answer["evidence"]["frame"] = json!("f2.0");
                answer["evidence"]["elements"] = json!(elements);
            }
            _ => {}
        }
        answer
    })
}

/// The Thread has a window lent for work, and what the agent has seen of it: the frame and the call that presses Save in it.
fn looked_at(open: &Window) -> Value {
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    let (looked, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{looked}");
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
    json!({ "op": "act", "frame": looked["tree"]["frame"].clone(), "selector": { "id": save["id"] }, "action": { "kind": "press" } })
}

fn asked_ops(open: &Window) -> Vec<String> {
    open.machine.asked.locked().iter().filter_map(|request| request["op"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_press_is_answered_with_what_the_window_showed_after_it_and_never_with_a_tree_to_act_on() {
    let open = opened_over(showing_after_a_press(format!("{OUTLINE}  [5] AXStaticText \"Saved\" enabled\n"), 5));
    let press = looked_at(&open);
    let (pressed, was_error) = said(&open.live.call(THREAD, &press));
    // The new static label changes the tree without confirming any effect on Save.
    assert_unverified_dispatch(&pressed, was_error);
    let result = &pressed["evidence"]["result"];
    assert_eq!(result["effect"], "unverified", "{pressed}");
    assert_eq!(result["status"], "changed", "{pressed}");
    assert_eq!((result["target"]["found"].clone(), result["target"]["name"].clone()), (json!(true), json!("Save")), "{pressed}");
    assert_eq!(result["appeared"], json!([{ "role": "AXStaticText", "name": "Saved" }]), "{pressed}");
    assert!(pressed.get("tree").is_none(), "the agent looks again before it acts again: {pressed}");
    assert!(!pressed.to_string().contains("hunter2"), "what is protected is in no answer: {pressed}");
    let ops = asked_ops(&open);
    assert_eq!(&ops[ops.len() - 5..], ["preview", "act", "preview", "preview", "preview"], "the element is found, pressed, and only reads follow the press while the buttons stay the same: {ops:?}");

    // A step that was carried out leaves the lease with no frame that the agent holds (the Mac's answer to a press names none), so the same press is not made twice on the frame it had.
    let (again, _) = said(&open.live.call(THREAD, &press));
    assert_eq!(again["ok"], false, "{again}");
    assert_eq!(asked_ops(&open).iter().filter(|op| op.as_str() == "act").count(), 1, "nothing was pressed the second time");
}

#[test]
fn a_press_that_disables_the_same_button_has_a_verified_effect() {
    let open = opened_over(showing_after_a_press(OUTLINE.replace("\"Save\" enabled", "\"Save\" disabled"), 4));
    let press = looked_at(&open);
    let (pressed, was_error) = said(&open.live.call(THREAD, &press));
    // A transition of the unique target itself is evidence for checking the goal.
    assert!(!was_error && pressed["ok"] == true, "{pressed}");
    assert_eq!(pressed["evidence"]["result"]["effect"], "disabled", "{pressed}");
    assert_eq!(pressed["effect"], "changed", "{pressed}");
    assert_eq!(pressed["evidence"]["next"], "check_goal", "{pressed}");
    assert_eq!(asked_ops(&open).iter().filter(|op| op.as_str() == "act").count(), 1);
}

#[test]
fn a_show_with_coordinates_alone_cannot_confirm_the_element() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let base = the_mac(asked.clone());
    let open = opened_over(Machine::over(asked, move |request| {
        let mut answer = base(request);
        if request["op"] == "show" {
            answer["evidence"]["highlight"] = json!({ "x": 1.0, "y": 2.0 });
        }
        answer
    }));
    let press = looked_at(&open);
    let show = json!({ "op": "show", "frame": press["frame"], "selector": press["selector"] });
    let (shown, was_error) = said(&open.live.call(THREAD, &show));
    // Coordinates alone establish neither the element identity nor the lifetime of a mark.
    assert!(was_error && shown["ok"] == false, "{shown}");
    assert_eq!(shown["evidence"]["code"], "stale", "{shown}");
    assert_eq!(asked_ops(&open).iter().filter(|op| op.as_str() == "show").count(), 1);
}

#[test]
fn a_press_that_changed_nothing_the_agent_can_see_is_told_as_unchanged_and_that_is_no_failure() {
    let open = opened_over(Machine::new());
    let press = looked_at(&open);
    let (pressed, was_error) = said(&open.live.call(THREAD, &press));
    assert!(!was_error, "{pressed}");
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["evidence"]["result"]["status"], "unchanged", "{pressed}");
    assert_eq!(pressed["evidence"]["result"]["target"]["name"], "Save", "{pressed}");
    assert!(pressed["evidence"]["result"].get("appeared").is_none() && pressed["evidence"]["result"].get("gone").is_none(), "{pressed}");
}

#[test]
fn a_window_that_went_while_the_press_was_made_is_told_as_gone_and_the_lease_went_with_it() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let base = the_mac(asked.clone());
    let pressed = Arc::new(AtomicBool::new(false));
    let machine = Machine::over(asked, move |request: &Value| match request["op"].as_str() {
        Some("act") => {
            pressed.store(true, Ordering::SeqCst);
            base(request)
        }
        Some("preview") if pressed.load(Ordering::SeqCst) => json!({ "ok": false, "reason": "the window is closed", "evidence": { "code": "window_gone", "state": "running" } }),
        _ => base(request),
    });
    let open = opened_over(machine);
    let press = looked_at(&open);
    let (pressed, _) = said(&open.live.call(THREAD, &press));
    assert_eq!(pressed["ok"], true, "the press was made: {pressed}");
    assert_eq!(pressed["evidence"]["result"]["status"], "gone", "{pressed}");
    let (after, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(was_error, "no look is made under a lease that went with its window: {after}");
}
