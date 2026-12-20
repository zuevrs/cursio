//! A whole screen through the assembly, over stand-ins for the platform and the agent: it is lent for the picture that the person was shown of it and said yes to, the agent that is at the Thread is
//! seated at the Mac's link with the pick and is the one the yes is made for, and whatever takes the lease back takes the yes back with it. No screen, window or agent is touched.

use super::rig::ALONE;
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Code, Consent, Live, Platform, Response, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, MutexGuard};

const THREAD: &str = "thread-1";
const AGENT: &str = "claude-code";

fn policy() -> Arc<dyn Adapter> {
    Arc::new(|_: &Value| Response::yes("allowed").to_value())
}

/// An assembly over a platform that lends two screens, with a Thread that a person is at and an agent in it. The one controller of the process is this one until it is dropped.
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

fn lending() -> Opened {
    let alone = ALONE.locked();
    uninstall();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    machine.lends(&[(1, "Main, 1440 x 900"), (2, "Screen 2, 2560 x 1440")]);
    let live = Live::open(Consent::when(true), Some(policy()), machine.clone(), port).expect("it opens");
    live.thread_began(THREAD, AGENT, &json!({}), true).expect("the Thread is bound");
    Opened { live, machine, _alone: alone }
}

/// The person is warned and shown the picture of the screen `display`, as the station does it before anything is lent: the word that names the picture.
fn shown(open: &Opened, display: u32) -> String {
    open.machine.peek_display(display, true).expect("the person was warned and the screen is there").id
}

fn lease_of(open: &Opened) -> Option<String> {
    open.live.controller().lease_of(THREAD)
}

/// What a call of the tool answered, and whether the call was an error.
fn said(result: &Value) -> (Value, bool) {
    let text = result["content"][0]["text"].as_str().expect("the answer is text");
    (serde_json::from_str(text).expect("the text is JSON"), result["isError"] == true)
}

/// What the Mac's adapter was asked last.
fn last_ask(open: &Opened) -> Value {
    open.machine.asked.locked().last().cloned().expect("the Mac was asked")
}

/// Where the platform was first told `start`, in what it was told, in order.
fn at(said: &[String], start: &str) -> usize {
    said.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("{start:?} was not said: {said:?}"))
}

#[test]
fn the_yes_to_a_screen_is_made_after_the_lease_is_armed_for_that_thread_that_lease_that_picture_and_the_agent_of_the_thread() {
    let open = lending();
    let picture = shown(&open, 1);
    let grant = open.live.share_display(THREAD, 1, &picture, 60_000).expect("the yes to the picture that was shown is taken");

    let said = open.machine.said();
    let (peek, pick, arm, confirm) = (at(&said, "peek_display"), at(&said, "pick_display"), at(&said, "arm "), at(&said, "confirm_screen"));
    assert!(peek < pick && pick < arm && arm < confirm, "the picture, then the pick, then the lease armed, then the yes: {said:?}");
    assert_eq!(said[confirm], format!("confirm_screen {picture} {THREAD} {} {AGENT}", grant.lease), "{said:?}");
    assert_eq!(*open.machine.yes.locked(), Some((picture, THREAD.to_string(), grant.lease, AGENT.to_string())), "and the platform keeps it for that and for no other");
}

#[test]
fn the_agent_of_the_thread_is_seated_with_the_pick_and_a_screen_is_looked_at_and_pictured_for_that_agent() {
    let open = lending();
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");

    let (seen, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview", "scope": "display" })));
    assert!(!was_error, "{seen}");
    let look = last_ask(&open);
    assert_eq!((look["scope"].as_str(), look["recipient"].as_str()), (Some("display"), Some(AGENT)), "a look at a screen names the agent that the host seated, whatever the agent said: {look}");

    let frame = seen["tree"]["frame"].clone();
    let (pictured, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview", "scope": "display", "frame": frame, "image": { "max_side": 768, "max_bytes": 262_144 } })));
    assert!(!was_error, "{pictured}");
    let asked = last_ask(&open);
    assert!(asked.get("image").is_some() && asked["recipient"] == AGENT, "the Mac is asked for the picture for the agent that the host seated: {asked}");
}

#[test]
fn a_window_is_pictured_for_the_agent_that_the_host_seated_with_its_pick() {
    let open = lending();
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("lent");
    let (seen, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{seen}");

    let frame = seen["tree"]["frame"].clone();
    open.live.call(THREAD, &json!({ "op": "preview", "frame": frame, "image": { "max_side": 768, "max_bytes": 262_144 } }));
    let asked = last_ask(&open);
    assert!(asked.get("image").is_some(), "a picture is asked of the Mac only for an agent that the host seated, and this one was: {asked}");
}

#[test]
fn a_yes_after_the_agent_of_the_thread_was_switched_seats_the_new_agent_and_makes_the_yes_for_it() {
    let open = lending();
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");
    open.live.thread_ended(THREAD);
    open.live.thread_began(THREAD, "codex", &json!({}), true).expect("the new agent is bound");

    let picture = shown(&open, 1);
    let grant = open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent again");
    let (seen, was_error) = said(&open.live.call(THREAD, &json!({ "op": "preview", "scope": "display" })));
    assert!(!was_error, "{seen}");
    assert_eq!(last_ask(&open)["recipient"], "codex", "the agent that is at the Thread now");
    assert_eq!(open.machine.yes.locked().as_ref().map(|yes| (yes.2.clone(), yes.3.clone())), Some((grant.lease, "codex".to_string())));
}

#[test]
fn a_screen_is_lent_to_no_thread_that_has_no_agent_bound_and_nothing_is_asked_of_the_platform() {
    let open = lending();
    let refusal = open.live.share_display("thread-9", 1, "p1.0000", 60_000).expect_err("no agent is at that Thread");
    assert_eq!(refusal.code, Code::NotConnected);
    let said = open.machine.said();
    assert!(said.iter().all(|line| line == "withdraw_screen"), "nothing was picked, armed or said yes to, and only what was shown is taken back: {said:?}");
}

#[test]
fn a_picture_that_was_not_shown_or_was_used_already_is_no_yes_and_nothing_is_lent_or_left() {
    let open = lending();
    // None was shown.
    let refusal = open.live.share_display(THREAD, 1, "p1.0000", 60_000).expect_err("the person was shown nothing");
    assert_eq!(refusal.code, Code::Failed);
    assert!(lease_of(&open).is_none(), "nothing is lent");
    let said = open.machine.said();
    assert!(at(&said, "confirm_screen") < at(&said, "disarm") && at(&said, "disarm") <= said.iter().rposition(|line| line == "withdraw_screen").expect("what was shown is taken back"), "the yes was refused, then the lease was let go of: {said:?}");

    // One picture is one yes: used by a yes that was taken back, it names nothing.
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");
    open.live.take_back();
    let refusal = open.live.share_display(THREAD, 1, &picture, 60_000).expect_err("the picture was used");
    assert_eq!(refusal.code, Code::Failed);
    assert!(lease_of(&open).is_none());
}

#[test]
fn a_yes_that_the_platform_does_not_take_leaves_nothing_lent_and_the_lease_let_go_of() {
    let open = lending();
    let picture = shown(&open, 1);
    *open.machine.confirms.locked() = Err("the screens are not as they were when you were shown it".to_string());
    let refusal = open.live.share_display(THREAD, 1, &picture, 60_000).expect_err("the platform said no");
    assert_eq!((refusal.code, refusal.reason.as_str()), (Code::Failed, "the screens are not as they were when you were shown it"), "in the platform's own words");
    assert_eq!(open.live.refused_yes().as_deref(), Some("the screens are not as they were when you were shown it"), "kept, so that the stop of the lease is told as a yes that was refused and not as the person's own");
    assert!(lease_of(&open).is_none(), "nothing is lent");
    let said = open.machine.said();
    assert!(at(&said, "confirm_screen") < at(&said, "disarm"), "{said:?}");
    assert_eq!(*open.machine.yes.locked(), None);
    assert_eq!(*open.machine.shown.locked(), None, "what was shown is taken back");
}

#[test]
fn a_screen_that_the_platform_cannot_bind_is_refused_and_what_was_shown_of_it_is_taken_back() {
    let open = lending();
    let picture = shown(&open, 1);
    *open.machine.screen_picks.locked() = Err("the platform says that screen is not there".to_string());
    let refusal = open.live.share_display(THREAD, 1, &picture, 60_000).expect_err("the screen is not there");
    assert_eq!(refusal.code, Code::Failed);
    let said = open.machine.said();
    assert!(said.iter().all(|line| !line.starts_with("arm ") && !line.starts_with("confirm_screen")), "no lease was armed and no yes was made: {said:?}");
    assert_eq!(*open.machine.shown.locked(), None, "and the picture that was shown is not left for another yes");
}

#[test]
fn a_yes_to_a_picture_does_not_take_the_place_of_a_lease_that_the_thread_holds() {
    let open = lending();
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("a window is lent");
    let before = lease_of(&open);
    let picture = shown(&open, 1);
    let refusal = open.live.share_display(THREAD, 1, &picture, 60_000).expect_err("what is shown is stopped first");
    assert_eq!(refusal.code, Code::Busy);
    assert_eq!(lease_of(&open), before, "the lease that the Thread holds goes on, as it was");
    let said = open.machine.said();
    assert!(said.iter().all(|line| line != "disarm" && !line.starts_with("pick_display")), "nothing of it was let go of or bound in its place: {said:?}");
}

#[test]
fn whatever_takes_the_lease_back_takes_the_yes_to_the_screen_back_with_it() {
    // The person's stop.
    let open = lending();
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");
    assert!(open.machine.yes.locked().is_some());
    open.live.take_back();
    let said = open.machine.said();
    assert!(at(&said, "revoke") < said.iter().rposition(|line| line == "withdraw_screen").expect("the yes was taken back"), "the platform let go, then the yes went: {said:?}");
    assert_eq!(*open.machine.yes.locked(), None);
    assert!(lease_of(&open).is_none());
    drop(open);

    // The Thread's end, the agent being switched.
    let open = lending();
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");
    open.live.thread_ended(THREAD);
    assert_eq!(*open.machine.yes.locked(), None, "{:?}", open.machine.said());
    drop(open);

    // The person's switch turned off.
    let open = lending();
    let picture = shown(&open, 1);
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("lent");
    open.live.close();
    assert_eq!(*open.machine.yes.locked(), None, "{:?}", open.machine.said());
    assert_eq!(*open.machine.armed.locked(), None);
}

#[test]
fn a_screen_that_the_platform_found_lost_takes_the_yes_back_at_the_tick_as_a_stop_does() {
    let open = lending();
    let picture = shown(&open, 2);
    open.live.share_display(THREAD, 2, &picture, 60_000).expect("lent");
    assert!(open.machine.yes.locked().is_some());

    *open.machine.screen_lost.locked() = Some("the screen was unplugged".to_string());
    open.live.poll();

    assert!(lease_of(&open).is_none(), "the lease is over at the tick");
    assert_eq!(*open.machine.yes.locked(), None, "and the yes that was made for it went with it");
    assert_eq!(open.machine.said().iter().filter(|line| *line == "withdraw_screen").count(), 1, "the platform was told once to take back what was shown: {:?}", open.machine.said());
}

#[test]
fn a_window_that_the_platform_found_lost_takes_back_what_was_shown_with_its_lease_and_lends_nothing_in_its_place() {
    let open = lending();
    open.live.share_chosen(THREAD, 7, "Notes", Authority::View, 60_000).expect("lent");
    let (withdrawn, picks) = (open.machine.said().iter().filter(|line| *line == "withdraw_screen").count(), open.machine.said().iter().filter(|line| line.starts_with("pick")).count());

    *open.machine.window_lost.locked() = Some("the window was closed".to_string());
    open.live.poll();

    assert!(lease_of(&open).is_none(), "the lease is over at the tick");
    let said = open.machine.said();
    assert_eq!(said.iter().filter(|line| *line == "withdraw_screen").count(), withdrawn + 1, "what was shown went with it: {said:?}");
    assert_eq!(said.iter().filter(|line| line.starts_with("pick")).count(), picks, "and no window or screen was bound in its place: {said:?}");
}
