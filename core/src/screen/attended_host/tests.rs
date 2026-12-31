//! The real adapter of the agent, joined to the controller and to a stand-in platform: what the agent's own tool does end to end, with no window, no agent and no display.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::Machine;
use crate::screen::attended::{Adapter, Authority, Code, Consent, Live, Platform, Response, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::sync::MutexGuard;

pub(super) const THREAD: &str = "thread-1";

/// What an agent that takes a tool server at an address says at its start.
pub(super) fn initialize() -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": { "promptCapabilities": { "image": false }, "mcpCapabilities": { "http": true, "sse": false } },
        "_meta": { "steering": { "supported": true } },
    })
}

/// An assembly that is open over the real adapter of the agent and a stand-in platform. The one controller of the process is this one until it is dropped.
pub(super) struct Opened {
    pub(super) live: Arc<Live>,
    pub(super) machine: Arc<Machine>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        uninstall();
    }
}

pub(super) fn opened() -> Opened {
    opened_with(Arc::new(|_: &Value| Response::yes("allowed").to_value()))
}

/// The same, with a policy of the test's own.
pub(super) fn opened_with(policy: Arc<dyn Adapter>) -> Opened {
    let alone = ALONE.locked();
    uninstall();
    let machine = Arc::new(Machine::new());
    let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), agent).expect("it opens");
    Opened { live, machine, _alone: alone }
}

/// An assembly over a platform of the test's own, in place of the stand-in, with the lock that keeps the one controller of the process for the test. The test calls `uninstall` when it is done.
#[cfg(target_os = "macos")]
pub(super) fn opened_over(platform: Arc<dyn Platform>, policy: Arc<dyn Adapter>) -> (Arc<Live>, MutexGuard<'static, ()>) {
    let alone = ALONE.locked();
    uninstall();
    let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
    let live = Live::open(Consent::when(true), Some(policy), platform, agent).expect("it opens");
    (live, alone)
}

/// The answer of boundary v1 that a call of the tool carries, and whether the call was an error.
pub(super) fn said(result: &Value) -> (Value, bool) {
    let text = result["content"][0]["text"].as_str().expect("the answer is text");
    (serde_json::from_str(text).expect("the text is JSON"), result["isError"] == true)
}

pub(super) fn assert_unverified_dispatch(pressed: &Value, was_error: bool) {
    // The boundary acknowledges one delivery. MCP must stop on an unverified effect and prohibit a retry.
    assert!(was_error, "{pressed}");
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["dispatched"], true, "{pressed}");
    assert_eq!(pressed["completed_steps"], 1, "{pressed}");
    assert_eq!(pressed["effect"], "unverified", "{pressed}");
    assert_eq!(pressed["evidence"]["next"], "stop_unverified", "{pressed}");
    assert_eq!(pressed["retryable"], false, "{pressed}");
}

#[test]
fn the_agent_looks_and_presses_the_window_the_person_lent_through_its_own_adapter() {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    assert_eq!(open.live.tool(THREAD).expect("offered")["name"], mcp::TOOL);

    let (nothing, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(was_error, "{nothing}");

    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    let (looked, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{looked}");
    let frame = looked["tree"]["frame"].clone();
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
    assert!(!looked.to_string().contains("hunter2"), "a password never reaches the agent: {looked}");

    let (pressed, was_error) = said(&open.live.call(THREAD, &json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } })));
    // The native target identifies the dispatch but supplies neither readback nor a legacy done receipt.
    assert_unverified_dispatch(&pressed, was_error);
    assert_eq!(pressed["evidence"]["result"]["status"], "unverified", "{pressed}");
    let asked = open.machine.asked.locked().clone();
    let mut acts = asked.iter().filter(|request| request["op"] == "act");
    let act = acts.next().expect("the platform was asked to press");
    assert!(acts.next().is_none(), "an uncertain press must never be repeated");
    assert_eq!((act["selector"].clone(), act["action"].clone()), (json!({ "ref": 2 }), json!("press")));
}

#[test]
fn what_the_agent_says_of_the_lease_is_not_believed_and_a_window_taken_back_is_not_looked_at() {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), true).expect("the Thread is bound");
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("lent");

    let (said_too_much, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview", "lease": "mine", "thread": "another" })));
    assert!(was_error, "an agent that names its own lease is refused whole: {said_too_much}");
    assert!(open.machine.asked.locked().is_empty(), "nothing of it reached the platform");

    open.live.take_back();
    let (after, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(was_error, "{after}");
}

#[test]
fn a_thread_that_nobody_is_at_is_not_shown_a_window_and_an_agent_without_a_card_is_not_bound() {
    let open = opened();
    open.live.thread_began(THREAD, "claude", &initialize(), false).expect("a Thread of a bot is bound");
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("lent");
    let (looked, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(was_error, "{looked}");
    assert!(open.machine.asked.locked().iter().all(|request| request["op"] != "preview"), "the platform was not asked to look for a bot");

    let refusal = open.live.thread_began("thread-2", "nobody", &initialize(), true).expect_err("an agent without a card is refused");
    assert_eq!(refusal.code, Code::Failed);
    assert!(!open.live.offers("thread-2"));
}
