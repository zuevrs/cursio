//! The relay over stand-ins for how programs came to run, the window's Threads and the platform: who sends a call is read from the connection, and a call with no sender reaches no window.

use super::*;
use crate::screen::attended_host::station::tests::{OTHER, Scene, scene, window};
use crate::screen::attended_host::tests::{THREAD, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::collections::HashMap;

/// How programs came to run: a table of each program and the one that started it.
struct Tree(HashMap<u32, u32>);

impl Kin for Tree {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.0.get(&pid).copied()
    }
}

/// The program of each pane, as the session says it: the shell of pane 11 is 4001, and that of pane 12 is 4002.
fn shells(pane: u32) -> Option<u32> {
    match pane {
        11 => Some(4001),
        12 => Some(4002),
        _ => None,
    }
}

/// A tool's program (5003) was started by an agent (5002) that the program of a Thread (5001) started under the shell of pane 11 (4001); the same under pane 12 is 6003; 7001 was
/// started by nobody's pane.
fn tree() -> Tree {
    Tree(HashMap::from([(5003, 5002), (5002, 5001), (5001, 4001), (4001, 1), (6003, 6002), (6002, 6001), (6001, 4002), (4002, 1), (7001, 7000), (7000, 1)]))
}

fn relay_of(scene: &Scene) -> Arc<Relay> {
    Relay::new(scene.station.clone(), Arc::new(tree()), Arc::new(Panes::new(scene.station.clone(), Arc::new(shells))))
}

fn preview() -> String {
    json!({ "op": "preview" }).to_string()
}

fn told(answer: &str) -> (Value, bool) {
    said(&serde_json::from_str(answer).expect("an answer is one JSON line"))
}

#[test]
fn a_program_is_of_the_thread_of_the_nearest_pane_above_it() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    let seats = Panes::new(scene.station.clone(), Arc::new(shells));
    assert_eq!(sender_of(Some(5003), &tree(), &seats), Ok(THREAD.to_string()));
    assert_eq!(sender_of(Some(6003), &tree(), &seats), Ok(OTHER.to_string()));
    assert_eq!(sender_of(Some(4001), &tree(), &seats), Ok(THREAD.to_string()), "the program of the pane itself");
    // A pane inside another's: the nearest one is the sender, and the one further up is not.
    let nested = Tree(HashMap::from([(5003, 5002), (5002, 4002), (4002, 4001), (4001, 1)]));
    assert_eq!(sender_of(Some(5003), &nested, &seats), Ok(OTHER.to_string()));
}

#[test]
fn no_sender_is_told_where_no_pane_of_a_thread_started_the_program_or_the_system_names_nobody() {
    let scene = scene();
    scene.thread(THREAD);
    let seats = Panes::new(scene.station.clone(), Arc::new(shells));
    assert!(sender_of(Some(7001), &tree(), &seats).is_err(), "started by no pane of a Thread");
    assert!(sender_of(None, &tree(), &seats).is_err(), "the system names nobody");
    assert!(sender_of(Some(0), &tree(), &seats).is_err() && sender_of(Some(1), &tree(), &seats).is_err(), "no program is the first one");
    assert!(sender_of(Some(9), &Tree(HashMap::from([(9, 9)])), &seats).is_err(), "a program that is its own parent");
    assert!(sender_of(Some(9), &Tree(HashMap::from([(9, 8), (8, 9)])), &seats).is_err(), "a ring of programs ends");
    // A pane that the session does not say the program of, and a Thread that has no pane, are no seat.
    assert!(sender_of(Some(5003), &tree(), &Panes::new(scene.station.clone(), Arc::new(|_| None))).is_err());
    scene.thread("thread-9");
    assert!(sender_of(Some(5003), &Tree(HashMap::from([(5003, 4009), (4009, 1)])), &seats).is_err());
}

#[test]
fn a_call_with_no_sender_is_refused_before_its_words_are_read_and_reaches_no_window() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let relay = relay_of(&scene);
    let asked = scene.machine.asked.locked().len();
    for peer in [Some(7001), None, Some(1)] {
        for line in [preview(), "this is not a call".to_string()] {
            let (answer, was_error) = told(&relay.answer(peer, &line));
            assert!(was_error && answer["evidence"]["code"] == "not_connected", "{peer:?}: {answer}");
        }
    }
    assert_eq!(scene.machine.asked.locked().len(), asked, "nothing of it reached the window");
}

#[test]
fn a_call_is_answered_for_the_thread_the_connection_belongs_to_and_never_for_one_that_it_says() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let relay = relay_of(&scene);

    let (looked, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{looked}");
    // The same call from the program of another Thread: that Thread holds no task, whatever the call says.
    let asked = scene.machine.asked.locked().len();
    let (refused, was_error) = told(&relay.answer(Some(6003), &preview()));
    assert!(was_error && refused["evidence"]["code"] == "not_connected", "{refused}");
    for line in [json!({ "op": "preview", "thread": OTHER }), json!({ "op": "preview", "thread": THREAD })] {
        relay.answer(Some(6003), &line.to_string());
    }
    assert_eq!(scene.machine.asked.locked().len(), asked, "a program of another Thread reached no window by naming one");
    let handed = scene.port.handed.locked().clone();
    assert!(!handed.is_empty() && handed.iter().all(|call| call.thread == THREAD), "{handed:?}");
}

#[test]
fn a_call_that_is_not_one_object_is_refused_for_a_sender_that_is_known() {
    let scene = scene();
    scene.thread(THREAD);
    let relay = relay_of(&scene);
    for line in ["not json", "[1, 2]", "\"preview\"", ""] {
        let (answer, was_error) = told(&relay.answer(Some(5003), line));
        assert!(was_error && answer["evidence"]["code"] == "bad_request", "{line:?}: {answer}");
    }
}

#[test]
fn from_the_go_to_the_stop_the_agent_works_through_the_relay_and_after_the_stop_it_reaches_nothing() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    let relay = relay_of(&scene);

    // Before the person's Go nothing is open and the same call is refused.
    let (before, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(was_error && before["evidence"]["code"] == "not_connected", "{before}");

    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let (looked, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{looked}");
    let frame = looked["tree"]["frame"].clone();
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save").clone();
    let press = json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } }).to_string();
    let (acted, was_error) = told(&relay.answer(Some(5003), &press));
    assert!(!was_error, "{acted}");
    assert!(scene.machine.asked.locked().iter().any(|request| request["op"] == "act"));

    scene.press(ui::Intent::Stop);
    assert!(!scene.is_open(), "the person's Stop closed it");
    let acts = scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    let (after, was_error) = told(&relay.answer(Some(5003), &press));
    assert!(was_error && after["evidence"]["code"] == "not_connected", "{after}");
    assert_eq!(scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count(), acts, "no step was taken after the stop");
}
