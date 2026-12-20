//! A yes that takes the place of a lease, at the line between the controller and the platform: the platform is let go of for the replacement in the way that lets it go on listening for the person's
//! hands (and an end is an end), and a lease that was over before the platform was armed for it is not left armed.
//!
//! The platform is a stand-in: no window, screen, key or permission of a computer is touched.

use super::rig::ALONE;
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Code, Consent, Live, Picked, Platform, Response, Signal, Standing, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

const THREAD: &str = "thread-1";

/// The stand-in platform, which says in which way the assembly let go of it.
struct Watching {
    machine: Arc<Machine>,
    ways: Mutex<Vec<&'static str>>,
}

impl Platform for Watching {
    fn call(&self, request: &Value) -> Value {
        self.machine.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        self.machine.pick(window)
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.machine.arm(thread, lease, picked, acts, seconds)
    }

    fn disarm(&self) {
        self.ways.locked().push("end");
        self.machine.disarm();
    }

    fn disarm_to_replace(&self) {
        self.ways.locked().push("replace");
        self.machine.disarm();
    }

    fn revoke(&self) {
        self.machine.revoke();
    }

    fn allow_resume(&self) {
        self.machine.allow_resume();
    }

    fn standing(&self) -> Standing {
        self.machine.standing()
    }

    fn withdraw_screen(&self) {
        self.machine.withdraw_screen();
    }
}

/// An assembly over the stand-ins, with a Thread that a person is at. The one controller of the process is this one until it is dropped.
struct Opened {
    live: Arc<Live>,
    machine: Arc<Machine>,
    watching: Arc<Watching>,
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
    let machine = Arc::new(Machine::new());
    let watching = Arc::new(Watching { machine: machine.clone(), ways: Mutex::new(Vec::new()) });
    let policy: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let live = Live::open(Consent::when(true), Some(policy), watching.clone(), Arc::new(Port::new())).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    Opened { live, machine, watching, _alone: alone }
}

fn lease_of(open: &Opened) -> Option<String> {
    open.live.controller().lease_of(THREAD)
}

/// In which ways the assembly let go of the platform, in order.
fn ways(open: &Opened) -> Vec<&'static str> {
    open.watching.ways.locked().clone()
}

#[test]
fn a_yes_that_takes_the_place_of_a_lease_lets_the_platform_go_for_a_replacement_and_a_plain_end_lets_it_go_outright() {
    let open = opened();
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the first yes is taken");
    assert!(ways(&open).is_empty(), "no lease stood, so there was nothing to let go of: {:?}", ways(&open));

    // The person says yes to a window again while the lease works: the lease that stood is let go of for the one that takes its place.
    open.live.share(THREAD, 9, Authority::Do, 60_000).expect("a yes that takes the place of the lease");
    assert_eq!(ways(&open), ["replace"]);
    assert!(lease_of(&open).is_some());

    // A Thread that ends is an end, and the platform lets go of what it listens for.
    open.live.thread_ended(THREAD);
    assert_eq!(ways(&open), ["replace", "end"]);
    assert_eq!(lease_of(&open), None);
}

#[test]
fn a_yes_that_is_not_taken_after_it_let_the_platform_go_for_a_replacement_leaves_no_lease_and_nothing_armed() {
    let open = opened();
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the first yes is taken");
    *open.machine.picks.locked() = Err("the window is not there".to_string());
    let refused = open.live.share(THREAD, 9, Authority::Do, 60_000).expect_err("the window cannot be picked");
    assert_eq!(refused.code, Code::Failed, "{}", refused.reason);
    assert_eq!(lease_of(&open), None, "the lease that stood went with the yes that was to take its place");
    assert_eq!(*open.machine.armed.locked(), None, "and nothing is left armed for it");
    assert_eq!(ways(&open), ["replace"]);
}

#[test]
fn a_stop_that_reaches_the_controller_while_the_platform_is_being_armed_leaves_nothing_armed_for_the_next_yes_to_find_busy() {
    let open = opened();
    let controller = Arc::downgrade(open.live.controller());
    *open.machine.during_arm.locked() = Some(Arc::new(move || {
        if let Some(controller) = controller.upgrade() {
            let _ = controller.signal(Signal::Stop);
        }
    }));
    let refused = open.live.share(THREAD, 7, Authority::Do, 60_000).expect_err("the lease was over before the platform was armed for it");
    assert_eq!(refused.code, Code::NoLease, "{}", refused.reason);
    assert_eq!(lease_of(&open), None);
    assert_eq!(*open.machine.armed.locked(), None, "the platform is let go of, and not left armed for a lease that is over");
    let said = open.machine.said();
    let armed = said.iter().position(|line| line.starts_with("arm ")).expect("the platform was armed");
    assert!(said[armed..].iter().any(|line| line == "disarm"), "and it was let go of after that: {said:?}");

    // The person says yes again, on purpose: nothing of the lease that was over is in the way, and the lease works.
    *open.machine.during_arm.locked() = None;
    let grant = open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the next yes is taken");
    assert_eq!(lease_of(&open), Some(grant.lease.clone()));
    assert_eq!(open.machine.armed.locked().as_ref().map(|(_, lease)| lease.clone()), Some(grant.lease));
}

#[test]
fn a_stop_that_comes_while_a_lease_is_being_replaced_ends_the_new_lease_and_not_the_one_that_was_let_go_of() {
    let open = opened();
    let first = open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the first yes is taken").lease;
    let controller = Arc::downgrade(open.live.controller());
    *open.machine.during_arm.locked() = Some(Arc::new(move || {
        if let Some(controller) = controller.upgrade() {
            let _ = controller.signal(Signal::Stop);
        }
    }));
    let refused = open.live.share(THREAD, 9, Authority::Do, 60_000).expect_err("the new lease was over before the platform was armed for it");
    assert_eq!(refused.code, Code::NoLease, "{}", refused.reason);
    assert_eq!(lease_of(&open), None, "no lease stands: neither the one that was let go of nor the one that was never armed");
    assert_eq!(*open.machine.armed.locked(), None);
    assert_eq!(ways(&open), ["replace", "end"]);

    *open.machine.during_arm.locked() = None;
    let grant = open.live.share(THREAD, 9, Authority::Do, 60_000).expect("a new yes, said on purpose, is taken");
    assert_ne!(grant.lease, first, "it is a lease of its own");
    assert_eq!(lease_of(&open), Some(grant.lease));
}
