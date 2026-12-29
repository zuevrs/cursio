//! The platform's word that the mark of a point was left behind by its window moving (`Platform::mark_left_behind`), at the line between the platform and whoever asked to be told of it
//! (`Live::on_mark_left_behind`): it is told at the tick, once, to the Thread that holds the lease that it was found for and to no other, and a word of a lease that no Thread holds is
//! not told and is left as it was. The controller is told nothing of it. The platform is a stand-in: no window, screen, key or permission of a computer is touched.

use super::rig::ALONE;
use super::stand_in::{Machine, Port};
use super::{Adapter, Authority, Consent, Live, Rect, Response, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

// The place of the window itself at the tick, whoever moved it, and not a mark that the platform left.
mod place;

const THREAD: &str = "thread-1";

/// Where the platform says its mark was.
const SAVE: Rect = Rect { x: 120.0, y: 240.0, w: 80.0, h: 28.0 };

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

/// The window is lent to the Thread, and the lease that was made.
fn lend(open: &Opened) -> String {
    open.live.share_chosen(THREAD, 7, "Notes", Authority::Do, 600_000).expect("lent").lease
}

/// Who is told that a mark was left behind from now on, in order: the Thread and where the mark was.
fn told_of(open: &Opened) -> Arc<Mutex<Vec<(String, Rect)>>> {
    let told = Arc::new(Mutex::new(Vec::<(String, Rect)>::new()));
    let into = told.clone();
    open.live.on_mark_left_behind(move |thread, place| into.locked().push((thread.to_string(), place)));
    told
}

/// The platform finds the mark of a point left behind, for the lease.
fn found_for(open: &Opened, lease: &str) {
    *open.machine.mark_left.locked() = Some((lease.to_string(), SAVE));
}

/// How often the platform was told that the word was taken in.
fn taken_in(open: &Opened) -> usize {
    open.machine.said().iter().filter(|line| line.starts_with("mark_left_taken")).count()
}

#[test]
fn a_mark_left_behind_is_told_once_to_the_thread_that_holds_the_lease_it_was_found_for() {
    let open = opened();
    // A second Thread is bound and holds nothing: it is the first that is told.
    open.live.thread_began("thread-2", "claude-code", &json!({}), true).expect("a second Thread is bound");
    let lease = lend(&open);
    let told = told_of(&open);

    // Nothing is told while the platform has nothing to say.
    open.live.poll();
    assert!(told.locked().is_empty());
    assert_eq!(taken_in(&open), 0);

    found_for(&open, &lease);
    open.live.poll();
    assert_eq!(*told.locked(), [(THREAD.to_string(), SAVE)]);
    assert!(open.machine.mark_left.locked().is_none(), "it was taken in for the lease that it was found for");
    assert_eq!(open.machine.said().iter().filter(|line| **line == format!("mark_left_taken {lease}")).count(), 1, "{:?}", open.machine.said());

    // Once: the ticks after it say nothing more of it.
    open.live.poll();
    open.live.poll();
    assert_eq!(told.locked().len(), 1);
    assert_eq!(taken_in(&open), 1);
    assert!(open.live.controller().lease_of(THREAD).is_some(), "the lease goes on: a window that moved is the window that was lent");
}

#[test]
fn a_word_for_a_lease_that_no_thread_holds_is_not_told_and_is_left_as_it_was() {
    let open = opened();
    let told = told_of(&open);

    // Nothing is lent: a word of any lease is of none that is held.
    found_for(&open, "lease-that-ended");
    open.live.poll();
    assert!(told.locked().is_empty());
    assert_eq!(open.machine.mark_left.locked().clone(), Some(("lease-that-ended".to_string(), SAVE)), "left as it was");
    assert_eq!(taken_in(&open), 0);

    // A lease is held now, and the word is of the other: it is still not told for this one.
    let lease = lend(&open);
    open.live.poll();
    assert!(told.locked().is_empty());
    assert_eq!(open.machine.mark_left.locked().clone(), Some(("lease-that-ended".to_string(), SAVE)));
    assert_eq!(taken_in(&open), 0);

    // The word of the lease that is held is told, and it is the only one.
    found_for(&open, &lease);
    open.live.poll();
    assert_eq!(*told.locked(), [(THREAD.to_string(), SAVE)]);
}

#[test]
fn a_lease_that_ends_at_the_tick_that_found_its_mark_left_behind_is_not_told_of_it_and_nor_is_the_one_after() {
    let open = opened();
    let lease = lend(&open);
    let told = told_of(&open);

    // The window is gone as the mark is found left behind: the lease is over at the tick, and nothing is told for it.
    found_for(&open, &lease);
    *open.machine.window_lost.locked() = Some("closed".to_string());
    open.live.poll();
    assert!(open.live.controller().lease_of(THREAD).is_none(), "the window that went ended the lease");
    assert!(told.locked().is_empty());

    // The person chooses again and says yes again: what was found for the lease before is not told for the lease that is held now.
    *open.machine.window_lost.locked() = None;
    let next = lend(&open);
    assert_ne!(next, lease);
    open.live.poll();
    assert!(told.locked().is_empty());
    assert_eq!(taken_in(&open), 0);
}

#[test]
fn a_word_that_a_point_made_since_took_away_is_not_told_after_that_point() {
    let open = opened();
    let lease = lend(&open);
    let told = told_of(&open);

    // The platform was read, and a point that was made after it took the word away itself before the tick took it in: nobody took it in, so nothing is told.
    found_for(&open, &lease);
    *open.machine.mark_left_beaten.locked() = true;
    open.live.poll();
    assert!(told.locked().is_empty(), "{:?}", told.locked());
    assert!(open.machine.mark_left.locked().is_none());
    assert_eq!(taken_in(&open), 0);
    open.live.poll();
    assert!(told.locked().is_empty());
}

#[test]
fn every_one_that_asked_is_told_and_the_controller_is_told_nothing_of_a_place() {
    let open = opened();
    let lease = lend(&open);
    let (first, second) = (told_of(&open), told_of(&open));
    let controller = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = controller.clone();
    open.live.controller().subscribe(move |event| into.locked().push(format!("{event:?}")));

    found_for(&open, &lease);
    open.live.poll();
    assert_eq!((first.locked().len(), second.locked().len()), (1, 1));
    assert!(controller.locked().is_empty(), "the controller heard nothing for it: {:?}", controller.locked());
}
