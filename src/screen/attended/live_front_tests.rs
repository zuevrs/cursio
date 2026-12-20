//! The person's press of "Switch to" at the line between the controller and the platform: the app of the lent window is asked to come in front, and only for the Thread that holds the lease of a
//! window. The press is that and nothing else: the lease is not gone on with, held back, armed again or widened by it, and a screen, a Thread that has nothing lent, an assembly that was
//! switched off and a platform that cannot bring the app are turned away in words, without the platform being asked or with its own words told. The platform is a stand-in: no window, screen, key
//! or permission of a computer is touched.

use super::rig::ALONE;
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Code, Consent, Live, Pause, Platform, Response, Signal, uninstall};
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
    machine.lends(&[(1, "Main, 1440 x 900")]);
    let live = Live::open(Consent::when(true), Some(policy), machine.clone(), Arc::new(Port::new())).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    Opened { live, machine, _alone: alone }
}

/// How often the platform was asked to bring the app in front.
fn asked(open: &Opened) -> usize {
    open.machine.said().iter().filter(|line| line.as_str() == "bring_forward").count()
}

/// What the platform was told that is not the person's yes to a window or its being taken back, in order: nothing of a go on, a pause or a look came of the press.
fn told_after_the_yes(open: &Opened) -> Vec<String> {
    let said = open.machine.said();
    let from = said.iter().position(|line| line.starts_with("arm ")).map_or(0, |at| at + 1);
    said[from..].to_vec()
}

#[test]
fn only_the_thread_that_holds_the_lease_of_a_window_asks_for_its_app_to_come_in_front() {
    let open = opened();
    let refused = open.live.hand_over(THREAD).expect_err("nothing is lent yet");
    assert_eq!(refused.code, Code::NoLease, "{}", refused.reason);
    assert_eq!(asked(&open), 0, "the platform is asked for nothing where nothing is lent");

    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken");
    open.live.hand_over(THREAD).expect("the lease is of a window");
    assert_eq!(asked(&open), 1);
    let refused = open.live.hand_over("thread-9").expect_err("a Thread that holds no lease has nothing to bring");
    assert_eq!(refused.code, Code::NoLease, "{}", refused.reason);
    assert_eq!(asked(&open), 1, "the lease is the Thread's that holds it");
}

#[test]
fn the_press_leaves_the_lease_as_it_was_and_goes_on_for_nothing() {
    let open = opened();
    open.live.share(THREAD, 7, Authority::Do, 60_000).expect("the person's yes is taken");
    let (before, told) = (open.live.controller().state(THREAD), told_after_the_yes(&open));

    open.live.hand_over(THREAD).expect("the app is asked to come");
    assert_eq!(open.live.controller().state(THREAD), before, "the lease stands as it did: not held back, not gone on with, no more allowed than it was");
    assert_eq!(told_after_the_yes(&open), [told, vec!["bring_forward".to_string()]].concat(), "and the platform was asked for that and for nothing else");

    // A lease that the person held back stays held back: only the person's go on lets it go, and the platform lets that through only for a window that has the keyboard.
    open.live.hold(THREAD);
    assert_eq!(open.live.controller().state(THREAD).lent.and_then(|lent| lent.held), Some(Pause::Person));
    let held = open.live.controller().state(THREAD);
    open.live.hand_over(THREAD).expect("a pause does not stop the person from handing the screen over");
    assert_eq!(open.live.controller().state(THREAD), held, "it was not gone on with by the press");
    assert!(open.machine.said().iter().all(|line| line != "allow_resume"), "{:?}", open.machine.said());
    assert_eq!(asked(&open), 2);
}

#[test]
fn a_screen_and_an_assembly_that_was_switched_off_ask_nothing_of_the_platform() {
    let open = opened();
    let picture = open.machine.peek_display(1, true).expect("the person was warned and the screen is there").id;
    open.live.share_display(THREAD, 1, &picture, 60_000).expect("the screen is lent for a look");
    let refused = open.live.hand_over(THREAD).expect_err("a screen has no app to bring");
    assert_eq!(refused.code, Code::WrongWindow, "{}", refused.reason);
    assert_eq!(asked(&open), 0);

    open.live.close();
    let refused = open.live.hand_over(THREAD).expect_err("an assembly that was switched off has nothing to ask");
    assert_eq!(refused.code, Code::NotConnected, "{}", refused.reason);
    assert_eq!(asked(&open), 0, "the doors of window control are closed once the switch is off");
}

#[test]
fn a_platform_that_cannot_bring_the_app_says_so_in_its_own_words_and_the_lease_stands() {
    let open = opened();
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken");
    *open.machine.forwards.locked() = Err("Notes would not come to the front".to_string());
    let before = open.live.controller().state(THREAD);
    let refused = open.live.hand_over(THREAD).expect_err("the platform said no");
    assert_eq!(refused.code, Code::Failed);
    assert_eq!(refused.reason, "Notes would not come to the front", "the person is told what the platform said, and no more");
    assert_eq!(open.live.controller().state(THREAD), before, "a press that did not come to anything changes nothing");
    assert_eq!(asked(&open), 1, "and the platform was asked once for it, and is not asked again by itself");
}

/// Whoever is told that the screen was handed back, by the Thread that it was handed over for.
fn told_of_hand_backs(open: &Opened) -> Arc<Mutex<Vec<String>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    open.live.on_handed_back(move |thread| kept.locked().push(thread.to_string()));
    told
}

#[test]
fn a_screen_is_handed_over_once_the_app_has_the_keyboard_and_is_handed_back_when_it_has_not() {
    let open = opened();
    let told = told_of_hand_backs(&open);
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken");
    assert!(!open.live.is_handed(THREAD), "nothing is handed over by a yes");
    open.live.hand_over(THREAD).expect("the app is brought");
    assert!(open.live.is_handed(THREAD));

    // The app has the keyboard, or the system cannot say which app has it: nothing is handed back for that.
    open.live.poll();
    *open.machine.in_front.locked() = None;
    open.live.poll();
    assert!(open.live.is_handed(THREAD), "an answer that is no answer is no no");
    assert!(told.locked().is_empty());

    // A third app, or Cursio, is in front: it is handed back at the tick, once, and the lease is not touched by it.
    let before = open.live.controller().state(THREAD);
    *open.machine.in_front.locked() = Some(false);
    open.live.poll();
    assert!(!open.live.is_handed(THREAD));
    assert_eq!(*told.locked(), vec![THREAD.to_string()]);
    open.live.poll();
    assert_eq!(told.locked().len(), 1, "told once for a hand-over");
    assert_eq!(open.live.controller().state(THREAD), before, "a hand-back holds nothing back and lets nothing go: the platform and the controller do that themselves");

    // The app comes back to the front by itself: that is no hand-over. Only the person's next press is.
    *open.machine.in_front.locked() = Some(true);
    open.live.poll();
    assert!(!open.live.is_handed(THREAD));
    open.live.hand_over(THREAD).expect("a press of its own");
    assert!(open.live.is_handed(THREAD));
}

#[test]
fn a_hand_over_that_was_refused_is_none_and_hand_back_by_name_says_whether_there_was_one() {
    let open = opened();
    let told = told_of_hand_backs(&open);
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken");
    *open.machine.forwards.locked() = Err("Notes would not come to the front".to_string());
    open.live.hand_over(THREAD).expect_err("the platform said no");
    assert!(!open.live.is_handed(THREAD), "a press that came to nothing hands nothing over");
    assert!(!open.live.hand_back(THREAD), "and there is nothing to hand back");
    assert!(told.locked().is_empty());

    *open.machine.forwards.locked() = Ok(());
    open.live.hand_over(THREAD).expect("the app is brought");
    assert!(!open.live.hand_back("thread-9"), "the hand-over is the Thread's that holds it");
    assert!(open.live.is_handed(THREAD));
    assert!(open.live.hand_back(THREAD), "the person's hands, the strip or the end of the share hand it back");
    assert!(!open.live.hand_back(THREAD), "once");
    assert_eq!(told.locked().len(), 1);
}

#[test]
fn a_hand_over_goes_with_its_lease_without_a_word_and_with_a_stop() {
    let open = opened();
    let told = told_of_hand_backs(&open);
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken");
    open.live.hand_over(THREAD).expect("the app is brought");

    // The lease is over (the window was closed): the tick finds no lease to be handed back for, and the end is the share's own to tell.
    open.live.controller().signal(Signal::WindowGone);
    open.live.poll();
    assert!(!open.live.is_handed(THREAD));
    assert!(told.locked().is_empty(), "nobody is told of a hand-back for a share that is over: its end says so");

    // The person's stop takes it too, whenever the tick comes.
    open.live.share(THREAD, 7, Authority::View, 60_000).expect("the person's yes is taken again");
    open.live.hand_over(THREAD).expect("the app is brought again");
    assert!(open.live.is_handed(THREAD));
    open.live.take_back();
    assert!(!open.live.is_handed(THREAD));
}
