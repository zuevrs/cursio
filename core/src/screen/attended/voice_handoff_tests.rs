//! A conversation with a Thread that is lent a window, from what the person says to the controller of the share and the platform under it: the ears of the conversation hear the share that
//! stands when a word is said, and none that came before or went; a word that lets a held window go on lets it go on in the platform as the button on the strip does, and nothing else does; and
//! no word of it reaches the window of another Thread. Stand-ins only: no microphone, no window of the system and no agent. The controllers are the rig's or the assembly's own, one for the whole
//! process at a time (`rig::ALONE`).

use super::rig::{ALONE, Rig};
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Consent, Ears, Hearing, Live, Pause, Picked, Platform, Response, Standing, install, shared, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

const THREAD: &str = "thread-1";

/// The process's controller is whatever the test made of it until this is dropped, however the test ended.
struct Alone {
    _alone: MutexGuard<'static, ()>,
}

impl Alone {
    fn begin() -> Alone {
        let alone = ALONE.locked();
        uninstall();
        Alone { _alone: alone }
    }
}

impl Drop for Alone {
    fn drop(&mut self) {
        uninstall();
    }
}

fn held_by(rig: &Rig) -> Option<Pause> {
    rig.controller.state(THREAD).lent.and_then(|lent| lent.held)
}

fn is_taken(hearing: &Hearing) -> bool {
    matches!(hearing, Hearing::Taken(told) if told.reply["ok"] == true)
}

#[test]
fn ears_that_follow_hear_each_word_by_the_share_that_stands_then_and_by_none_that_came_before_or_went() {
    let _alone = Alone::begin();
    let mut ears = Ears::following(THREAD);

    // The conversation began before any window was given: nothing hears it, every word goes on, and nothing is held or kept.
    ears.opened("c1", Duration::ZERO);
    ears.partial("c1", "wait I want to ask");
    assert_eq!(ears.said("c1", "stop"), Hearing::Go);
    assert_eq!(ears.typed("stop"), Hearing::Go);
    ears.talked();

    // The person gives a window to the Thread: the next word of the same conversation is heard by that share, and what it holds back is held back.
    let first = Rig::new();
    let grant = first.grant_for(THREAD, Authority::Do, 600_000);
    assert!(install(first.controller.clone()).is_ok(), "the first share is the process's");
    ears.opened("c2", Duration::ZERO);
    ears.partial("c2", "wait I want to ask");
    assert_eq!(held_by(&first), Some(Pause::Question), "talk over the agent holds the window back");
    assert_eq!(first.look(THREAD, &grant)["code"], "paused");
    assert!(is_taken(&ears.said("c2", "stop")), "a stop still takes it back, held or not");
    assert_eq!(first.controller.lease_of(THREAD), None);

    // That share is over and its controller goes. Nothing of what is said after it is heard by it, whatever it has become: here it is lent a window once more, and it is not asked.
    uninstall();
    first.grant_for(THREAD, Authority::Do, 600_000);
    ears.opened("c3", Duration::ZERO);
    ears.partial("c3", "wait I want to ask");
    assert_eq!(ears.said("c3", "stop"), Hearing::Go, "no share stands, so the word is the agent's");
    assert!(first.controller.lease_of(THREAD).is_some(), "the share that was over was not asked to stop");
    assert_eq!(held_by(&first), None, "and was not held back by talk that was not said to it");

    // Another share begins, and the same conversation is heard by it alone.
    let second = Rig::new();
    second.grant_for(THREAD, Authority::Do, 600_000);
    assert!(install(second.controller.clone()).is_ok(), "the second share is the process's");
    ears.opened("c4", Duration::ZERO);
    assert!(is_taken(&ears.said("c4", "stop")));
    assert_eq!(second.controller.lease_of(THREAD), None);
    assert!(first.controller.lease_of(THREAD).is_some(), "the first, which is over, was not asked either");
}

#[test]
fn ears_that_were_given_a_controller_keep_it_whatever_the_host_installs() {
    let _alone = Alone::begin();
    let mine = Rig::new();
    let theirs = Rig::new();
    mine.grant_for(THREAD, Authority::Do, 600_000);
    theirs.grant_for(THREAD, Authority::Do, 600_000);
    assert!(install(theirs.controller.clone()).is_ok(), "installed");
    let mut ears = Ears::new(mine.controller.clone(), Arc::new(crate::screen::attended_voice::handle), THREAD);
    assert!(is_taken(&ears.said("c1", "stop")));
    assert_eq!(mine.controller.lease_of(THREAD), None, "the controller that they were given heard it");
    assert!(theirs.controller.lease_of(THREAD).is_some(), "and the one that is installed did not");
}

/// The platform as the Mac's adapter keeps it: a lease that was held back is let go on by one resume that the host allowed first, and by nothing that a request says.
struct Interlocked {
    machine: Arc<Machine>,
    held: AtomicBool,
    allowed: AtomicBool,
}

impl Interlocked {
    fn over(machine: Arc<Machine>) -> Interlocked {
        Interlocked { machine, held: AtomicBool::new(false), allowed: AtomicBool::new(false) }
    }

    fn is_held(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }
}

impl Platform for Interlocked {
    fn call(&self, request: &Value) -> Value {
        match request["op"].as_str() {
            Some("pause") => {
                self.held.store(true, Ordering::SeqCst);
                self.allowed.store(false, Ordering::SeqCst);
            }
            Some("resume") if self.is_held() => {
                if !self.allowed.swap(false, Ordering::SeqCst) {
                    self.machine.log.locked().push("refused resume".to_string());
                    return json!({ "ok": false, "reason": "the person has not said go on", "evidence": { "code": "paused", "state": "paused" } });
                }
                self.held.store(false, Ordering::SeqCst);
            }
            _ => {}
        }
        self.machine.call(request)
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        self.machine.pick(window)
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.machine.arm(thread, lease, picked, acts, seconds)
    }

    fn disarm(&self) {
        self.machine.disarm();
    }

    fn revoke(&self) {
        self.machine.revoke();
    }

    fn allow_resume(&self) {
        if self.is_held() {
            self.allowed.store(true, Ordering::SeqCst);
        }
        self.machine.allow_resume();
    }

    fn standing(&self) -> Standing {
        self.machine.standing()
    }
}

/// An assembly that is open over the interlocked platform and has lent a window for ten minutes to the Thread, which a conversation has ears at.
struct Granted {
    live: Arc<Live>,
    machine: Arc<Machine>,
    platform: Arc<Interlocked>,
    _alone: Alone,
}

fn policy() -> Arc<dyn Adapter> {
    Arc::new(|_: &Value| Response::yes("allowed").to_value())
}

fn granted() -> Granted {
    let alone = Alone::begin();
    let machine = Arc::new(Machine::new());
    let platform = Arc::new(Interlocked::over(machine.clone()));
    let live = Live::open(Consent::when(true), Some(policy()), platform.clone(), Arc::new(Port::new())).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    live.share(THREAD, 7, Authority::Do, 600_000).expect("the person's yes is taken");
    Granted { live, machine, platform, _alone: alone }
}

fn held_in(granted: &Granted) -> Option<Pause> {
    granted.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
}

/// The controller's clock is the system's here, and a talk is newer than a hold by a millisecond at least: this lets it be.
fn a_moment_passes() {
    std::thread::sleep(Duration::from_millis(5));
}

#[test]
fn a_word_that_lets_a_held_window_go_on_is_let_through_the_platform_as_the_buttons_go_on_is() {
    let granted = granted();
    let mut ears = Ears::following(THREAD);
    ears.opened("c1", Duration::ZERO);
    assert_eq!(ears.said("c1", "what is that button for"), Hearing::Go);
    assert_eq!(held_in(&granted), Some(Pause::Question), "the person talks to the agent, so the window waits");
    assert!(granted.platform.is_held(), "and the platform holds it back with the controller");

    // A talk that began after the hold: the person says go on. The platform is let through for it, and the window goes on in both.
    a_moment_passes();
    ears.opened("c2", Duration::ZERO);
    let heard = ears.said("c2", "continue");
    let Hearing::Taken(told) = &heard else { panic!("the words were for the screen: {heard:?}") };
    assert_eq!(told.reply["ok"], true, "{:?}", told.reply);
    assert_eq!(held_in(&granted), None);
    assert!(!granted.platform.is_held(), "the platform went on with the controller");
    let said = granted.machine.said();
    let allowed = said.iter().position(|line| line == "allow_resume").expect("the platform was let go on");
    let resumed = said.iter().position(|line| line == "call resume").expect("the platform was asked to resume");
    assert!(allowed < resumed, "{said:?}");
    assert!(said.iter().all(|line| line != "refused resume"), "{said:?}");
}

#[test]
fn a_typed_go_on_is_let_through_the_platform_the_same_way() {
    let granted = granted();
    let ears = Ears::following(THREAD);
    ears.talked();
    assert_eq!(held_in(&granted), Some(Pause::Question));
    let heard = ears.typed("continue");
    assert!(is_taken(&heard), "{heard:?}");
    assert_eq!(held_in(&granted), None);
    assert!(!granted.platform.is_held());
}

#[test]
fn the_buttons_go_on_still_lets_the_platform_go_on_once() {
    let granted = granted();
    granted.live.hold(THREAD);
    assert!(granted.platform.is_held());
    granted.live.go_on(THREAD).expect("the person's go on");
    assert_eq!(held_in(&granted), None);
    assert!(!granted.platform.is_held());
    let said = granted.machine.said();
    assert_eq!(said.iter().filter(|line| *line == "allow_resume").count(), 1, "one go on lets one resume through: {said:?}");
}

#[test]
fn nothing_but_the_persons_own_go_on_lets_the_platform_go_on() {
    let granted = granted();
    let mut ears = Ears::following(THREAD);
    ears.opened("c1", Duration::ZERO);
    ears.partial("c1", "wait why did you click that");
    assert_eq!(held_in(&granted), Some(Pause::Question));

    // The agent asks to go on: only the person lets a held window go on.
    let answer = granted.live.call(THREAD, &json!({ "op": "resume" }));
    assert_eq!(answer["isError"], true, "{answer}");
    assert_eq!(held_in(&granted), Some(Pause::Question));
    // The last words of the very talk that held it are older than the hold, and they are no go on.
    assert_eq!(ears.said("c1", "continue"), Hearing::Go);
    assert_eq!(held_in(&granted), Some(Pause::Question));
    // Other words of the person's, typed, do nothing to the hold either: more talk to the agent is not a go on.
    assert_eq!(ears.typed("what do you see"), Hearing::Go);
    assert_eq!(held_in(&granted), Some(Pause::Question));
    let said = granted.machine.said();
    assert!(said.iter().all(|line| line != "allow_resume" && line != "call resume"), "the platform was never let go on: {said:?}");
    assert!(granted.platform.is_held());
}

#[test]
fn a_share_that_was_taken_back_hears_nothing_and_the_share_that_comes_after_it_is_heard_by_the_same_ears() {
    let alone = Alone::begin();
    let mut ears = Ears::following(THREAD);
    let open = |machine: &Arc<Machine>| {
        let live = Live::open(Consent::when(true), Some(policy()), machine.clone(), Arc::new(Port::new())).expect("it opens");
        live.thread_began(THREAD, "claude-code", &json!({}), true).expect("bound");
        live.share(THREAD, 7, Authority::Do, 600_000).expect("lent");
        live
    };
    let (first_machine, second_machine) = (Arc::new(Machine::new()), Arc::new(Machine::new()));

    let first = open(&first_machine);
    ears.opened("c1", Duration::ZERO);
    assert!(is_taken(&ears.said("c1", "stop")));
    assert!(first.controller().lease_of(THREAD).is_none());
    assert!(first_machine.said().contains(&"call stop".to_string()), "the platform was told: {:?}", first_machine.said());

    // The person's switch is turned off: the controller leaves the process and nothing that is said is heard by what was.
    first.close();
    assert!(shared().is_none());
    let before = first_machine.said().len();
    ears.opened("c2", Duration::ZERO);
    for words in ["stop", "continue", "what is that button for"] {
        assert_eq!(ears.said("c2", words), Hearing::Go, "{words}");
    }
    assert_eq!(first_machine.said().len(), before, "nothing was asked of what is over");

    // The person turns it on and gives a window again: the same conversation is heard by this one.
    let second = open(&second_machine);
    ears.opened("c3", Duration::ZERO);
    assert!(is_taken(&ears.said("c3", "stop")));
    assert!(second.controller().lease_of(THREAD).is_none());
    assert!(second_machine.said().contains(&"call stop".to_string()), "{:?}", second_machine.said());
    assert_eq!(first_machine.said().len(), before, "and the first still was not");
    second.close();
    drop(alone);
}
