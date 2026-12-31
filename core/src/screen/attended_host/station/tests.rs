//! The station over stand-ins for the platform and the agent: nothing is open until the person's Go, the Go opens for the one Thread that is in front, and the end of the lease closes it.

use super::*;
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::{Machine, Port};
use crate::screen::attended::{self, PausedBy, Standing, uninstall};
use crate::screen::attended_host::tests::{THREAD, initialize, said};
use serde_json::json;
use std::sync::MutexGuard;

pub(in crate::screen::attended_host) const OTHER: &str = "thread-2";

/// The pane of the session server that each Thread of these tests runs in.
pub(in crate::screen::attended_host) fn pane_of(thread: &str) -> Option<u32> {
    match thread {
        THREAD => Some(11),
        OTHER => Some(12),
        _ => None,
    }
}

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// What the window says of a Thread of these tests when it began.
fn facts_of(thread: &str) -> ThreadFacts {
    ThreadFacts { agent: "claude".to_string(), initialize: initialize(), a_person_is_at_it: true, pane: pane_of(thread) }
}

pub(in crate::screen::attended_host) struct Scene {
    pub(in crate::screen::attended_host) station: Arc<Station>,
    strip: Arc<Own>,
    pub(in crate::screen::attended_host) machine: Arc<Machine>,
    pub(in crate::screen::attended_host) port: Arc<Port>,
    queue: Queue,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        uninstall();
    }
}

pub(in crate::screen::attended_host) fn scene() -> Scene {
    let alone = ALONE.locked();
    uninstall();
    let (machine, port) = (Arc::new(Machine::new()), Arc::new(Port::new()));
    let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
    let queue: Queue = Arc::new(Mutex::new(Vec::new()));
    let run: Runner = {
        let queue = queue.clone();
        Arc::new(move |job| queue.locked().push(job))
    };
    let station = Station::new(machine.clone(), port.clone(), strip.clone(), run);
    Scene { station, strip, machine, port, queue, _alone: alone }
}

pub(in crate::screen::attended_host) fn window() -> ui::Scope {
    ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() }
}

impl Scene {
    /// The jobs that the station gave to the platform's side, run in the order they were given until none is left.
    pub(in crate::screen::attended_host) fn settle(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }

    /// The window says the Thread has an agent and a person.
    pub(in crate::screen::attended_host) fn thread(&self, thread: &str) {
        self.station.thread_began(thread, facts_of(thread));
    }

    /// The person chooses a window in the Thread's strip, the card says that `agent` gets it, and they press Share: the request that asks is made and not yet sent.
    pub(in crate::screen::attended_host) fn card(&self, thread: &str, agent: &str) -> ui::Request {
        self.card_of(thread, agent, window())
    }

    /// The same for whatever the person chose: a window, or a whole screen.
    pub(in crate::screen::attended_host) fn card_of(&self, thread: &str, agent: &str, scope: ui::Scope) -> ui::Request {
        let mut strip = self.strip.0.locked();
        let recipient = ui::Recipient { agent: agent.to_string(), computer: None };
        strip.choose(thread, recipient, scope, ui::Asked::Person).expect("something may be chosen");
        strip.intend(ui::Intent::Share).expect("the share asks")
    }

    /// The person chooses a window in the Thread's strip and presses Share.
    pub(in crate::screen::attended_host) fn go(&self, thread: &str) {
        let request = self.card(thread, "Claude");
        self.station.request(request);
        self.settle();
    }

    pub(super) fn take_press(&self, intent: ui::Intent) -> Option<ui::Request> {
        self.strip.0.locked().intend(intent)
    }

    pub(in crate::screen::attended_host) fn press(&self, intent: ui::Intent) {
        let request = self.take_press(intent).expect("the press asks");
        self.station.request(request);
        self.settle();
    }

    pub(in crate::screen::attended_host) fn step(&self) -> ui::Step {
        self.strip.0.locked().step().clone()
    }

    pub(in crate::screen::attended_host) fn is_open(&self) -> bool {
        attended::live().is_some()
    }

    pub(in crate::screen::attended_host) fn asked_of_the_platform(&self) -> usize {
        self.machine.said().len() + self.port.said().len()
    }
}

#[test]
fn nothing_is_open_until_the_person_presses_go_and_a_thread_that_is_known_is_not_a_yes() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open());
    assert_eq!(scene.asked_of_the_platform(), 0, "no agent was bound and no window was touched");
}

#[test]
fn a_go_opens_for_the_one_thread_in_front_and_the_end_of_the_lease_closes_it_again() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);

    assert!(scene.is_open(), "{:?}", scene.step());
    assert!(matches!(scene.step(), ui::Step::Live(_)), "{:?}", scene.step());
    let bound: Vec<String> = scene.port.said().into_iter().filter(|line| line.starts_with("bind ")).collect();
    assert_eq!(bound, vec![format!("bind {THREAD} claude person")], "only the Thread that was asked is bound");
    assert!(scene.machine.said().iter().any(|line| line.starts_with(&format!("arm {THREAD} "))), "{:?}", scene.machine.said());

    scene.press(ui::Intent::Stop);
    assert!(!scene.is_open() && !scene.station.is_open(), "the lease is over and so is the assembly");
    assert!(scene.port.said().contains(&format!("unbind {THREAD}")), "{:?}", scene.port.said());
    assert!(scene.machine.said().contains(&"disarm".to_string()), "{:?}", scene.machine.said());
}

#[test]
fn closing_the_previous_share_does_not_dismiss_the_new_display_preview() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.machine.lends(&[(1, "Main")]);
    scene.go(THREAD);
    assert!(matches!(scene.step(), ui::Step::Live(_)));

    // A replacement strip can ask for a screen while the station still holds the previous window.
    *scene.strip.0.locked() = ui::Ui::new();
    let display = ui::Scope::Display { id: 1, name: "Main".to_string() };
    scene.station.request(scene.card_of(THREAD, "Claude", display.clone()));
    scene.settle();
    assert!(scene.machine.said().contains(&"disarm".to_string()));
    assert!(!scene.station.is_open(), "a preview is not permission to share");
    assert!(matches!(scene.step(), ui::Step::Preview(card) if card.scope == display && card.picture.is_some()));
    scene.press(ui::Intent::Share);
    assert!(matches!(scene.step(), ui::Step::Live(live) if live.scope == display));
}

#[test]
fn a_yes_is_not_kept_the_next_share_opens_a_new_assembly_and_a_press_with_nothing_open_is_nothing() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.press(ui::Intent::Stop);
    assert!(!scene.is_open());

    // The right to work is asked of a share that is open: with none, it is not a yes to anything.
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    assert!(!scene.is_open());

    scene.go(THREAD);
    assert!(scene.is_open());
    let opened = scene.port.said().iter().filter(|line| line.as_str() == "connect").count();
    assert_eq!(opened, 2, "each Go opened its own: {:?}", scene.port.said());
}

#[test]
fn a_go_for_a_thread_that_is_not_the_one_in_front_or_has_no_agent_here_is_refused_and_opens_nothing() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(OTHER);
    assert!(!scene.is_open());
    assert!(matches!(scene.step(), ui::Step::Ended(_)), "the strip is told it did not begin: {:?}", scene.step());
    assert_eq!(scene.asked_of_the_platform(), 0);
    drop(scene);

    let scene = self::scene();
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(!scene.is_open(), "a Thread that the window did not say has an agent is not lent a window");
    assert!(matches!(scene.step(), ui::Step::Ended(_)), "{:?}", scene.step());
    assert_eq!(scene.asked_of_the_platform(), 0);
}

#[test]
fn an_agent_that_cannot_be_bound_is_refused_and_nothing_is_left_open() {
    let scene = scene();
    *scene.port.binds.locked() = Err("that agent is not offered the tool".to_string());
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(!scene.is_open() && !scene.station.is_open());
    assert!(matches!(scene.step(), ui::Step::Ended(ref ended) if matches!(ended.why, ui::EndWhy::Refused(_))), "{:?}", scene.step());
    assert!(scene.machine.said().iter().all(|line| !line.starts_with("arm ")), "no window was armed");
}

#[test]
fn a_stop_that_comes_before_the_go_is_carried_out_takes_it_back() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    let request = {
        let mut strip = scene.strip.0.locked();
        strip.choose(THREAD, ui::Recipient { agent: "Claude".to_string(), computer: None }, window(), ui::Asked::Person).expect("chosen");
        strip.intend(ui::Intent::Share).expect("asks")
    };
    scene.station.request(request);
    // The person stops it before the platform's side has begun.
    let stop = scene.strip.0.locked().intend(ui::Intent::Stop).expect("a stop asks");
    scene.station.request(stop);
    scene.settle();
    assert!(!scene.is_open(), "what the person took back was not opened");
}

#[test]
fn closing_the_thread_ends_the_task_and_going_to_another_thread_holds_it_still() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    assert!(scene.is_open());

    scene.station.select(Some(OTHER));
    scene.settle();
    let live = attended::live().expect("still open");
    let facts = live.controller().lease_facts(THREAD).expect("the lease is held");
    assert!(facts.paused, "the person went to another Thread: the lease waits for them");

    scene.station.thread_ended(THREAD);
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open());
}

#[test]
fn the_agent_works_the_window_through_the_guard_once_the_person_says_yes_to_work_and_not_when_another_thread_is_in_front() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let live = attended::live().expect("open");

    let (looked, was_error) = said(&live.call(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{looked}");
    let frame = looked["tree"]["frame"].clone();
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save").clone();
    let press = json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } });
    let (pressed, was_error) = said(&live.call(THREAD, &press));
    assert!(!was_error, "the guard allowed a plain press for the Thread in front: {pressed}");
    assert!(scene.machine.asked.locked().iter().any(|request| request["op"] == "act"));

    // The guard's own word: a Thread that is not the one in front is not worked for, even under a lease that is not held still.
    let acts_before = scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    scene.station.seen.locked().selected = Some(OTHER.to_string());
    let (looked, _) = said(&live.call(THREAD, &json!({ "op": "preview" })));
    let frame = looked["tree"]["frame"].clone();
    let (refused, was_error) = said(&live.call(THREAD, &json!({ "op": "act", "frame": frame, "selector": { "id": save["id"] }, "action": { "kind": "press" } })));
    assert!(was_error, "{refused}");
    let acts_after = scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    assert_eq!(acts_before, acts_after, "nothing reached the window");
}

#[test]
fn a_call_from_a_thread_with_no_task_is_refused_and_reaches_no_window() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    let (told, was_error) = said(&scene.station.relay(THREAD, &json!({ "op": "preview" })));
    assert!(was_error && told["evidence"]["code"] == "not_connected", "{told}");
    assert_eq!(scene.asked_of_the_platform(), 0);
    assert!(scene.machine.asked.locked().is_empty());
}

#[test]
fn a_call_is_answered_for_the_sender_the_window_verified_and_never_for_a_thread_the_call_names() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();

    let (looked, was_error) = said(&scene.station.relay(THREAD, &json!({ "op": "preview" })));
    assert!(!was_error, "{looked}");
    let asked = scene.machine.asked.locked().len();

    // Another sender holds no task, whatever it asks, and nothing of it reaches the window.
    let (told, was_error) = said(&scene.station.relay(OTHER, &json!({ "op": "preview" })));
    assert!(was_error && told["evidence"]["code"] == "not_connected", "{told}");
    assert_eq!(scene.machine.asked.locked().len(), asked, "nothing of that reached the window");
    // A call that names another Thread is answered for the sender it came from: the host's words for the Thread are the sender's.
    for key in ["thread", "lease"] {
        scene.station.relay(THREAD, &json!({ "op": "preview", key: OTHER }));
    }
    let handed = scene.port.handed.locked().clone();
    assert!(!handed.is_empty() && handed.iter().all(|call| call.thread == THREAD), "{handed:?}");
}

#[test]
fn another_agent_another_pane_or_no_person_in_a_thread_ends_its_task_and_the_same_news_again_does_not() {
    let changes: [fn(&mut ThreadFacts); 3] =
        [|facts| facts.agent = "codex".to_string(), |facts| facts.pane = Some(99), |facts| facts.a_person_is_at_it = false];
    for change in changes {
        let scene = scene();
        scene.thread(THREAD);
        scene.station.select(Some(THREAD));
        scene.go(THREAD);
        assert!(scene.is_open());
        scene.thread(THREAD);
        scene.settle();
        assert!(scene.is_open(), "what is told again as it is is no news");
        let mut facts = facts_of(THREAD);
        change(&mut facts);
        scene.station.thread_began(THREAD, facts);
        scene.settle();
        assert!(!scene.is_open() && !scene.station.is_open(), "the task of a Thread that is not what it was is over");
    }
}

#[test]
fn a_thread_is_found_by_its_pane_only_while_the_window_says_it_has_one() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.thread("thread-9");
    let mut panes = scene.station.panes();
    panes.sort();
    assert_eq!(panes, vec![(THREAD.to_string(), 11), (OTHER.to_string(), 12)], "a Thread with no pane is found by none");
    scene.station.thread_ended(THREAD);
    assert_eq!(scene.station.panes(), vec![(OTHER.to_string(), 12)]);
}

#[test]
fn the_poll_takes_the_platforms_word_that_the_person_used_the_window_or_took_it_back() {
    let scene = scene();
    scene.thread(THREAD);
    scene.station.select(Some(THREAD));
    scene.station.poll();
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    assert!(matches!(scene.step(), ui::Step::Live(ref live) if live.paused.is_none()), "{:?}", scene.step());

    scene.machine.stands(Standing::Paused(PausedBy::Manual));
    scene.station.poll();
    scene.settle();
    assert!(matches!(scene.step(), ui::Step::Live(ref live) if live.paused.is_some()), "the person's own input pauses it: {:?}", scene.step());
    let acts = scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count();
    let (looked, _) = said(&scene.station.relay(THREAD, &json!({ "op": "preview" })));
    let frame = looked["tree"]["frame"].clone();
    let (refused, was_error) = said(&scene.station.relay(THREAD, &json!({ "op": "act", "frame": frame, "selector": { "id": "x" }, "action": { "kind": "press" } })));
    assert!(was_error, "{refused}");
    assert_eq!(scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count(), acts, "no step is taken while it is paused");

    scene.machine.stands(Standing::Revoked);
    scene.station.poll();
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open(), "a revoked lease is over: {:?}", scene.step());
}

#[test]
fn queued_holds_and_stop_protect_the_window_before_the_worker_runs() {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let live = attended::live().unwrap();
    let lease = live.controller().lease_facts(THREAD).unwrap().id;
    let preview = json!({ "op": "preview" });
    let refused = || {
        let count = scene.machine.asked.locked().len();
        assert!(said(&scene.station.relay(THREAD, &preview)).1);
        assert_eq!(count, scene.machine.asked.locked().len());
    };
    for _ in 0..2 {
        scene.thread(THREAD);
        scene.station.select(Some(THREAD));
        assert!(!said(&scene.station.relay(THREAD, &preview)).1);
        assert_eq!(live.controller().lease_facts(THREAD).unwrap().id, lease);
    }
    scene.station.select(Some(OTHER));
    scene.station.select(Some(THREAD));
    refused();
    scene.settle();
    assert!(live.controller().lease_facts(THREAD).unwrap().paused);
    // Only the strip's direct Resume press can release this hold on the same lease.
    scene.press(ui::Intent::Resume);
    let resumed = live.controller().lease_facts(THREAD).unwrap();
    assert_eq!(resumed.id, lease);
    assert!(!resumed.paused);
    let (looked, was_error) = said(&scene.station.relay(THREAD, &preview));
    assert!(!was_error, "{looked}");
    // A fresh preview must authorize one guarded action before the next queued hold.
    let save = looked["tree"]["root"]["children"].as_array().unwrap().iter().find(|node| node["name"] == "Save").expect("Save");
    let press = json!({ "op": "act", "frame": looked["tree"]["frame"], "selector": { "id": save["id"] }, "action": { "kind": "press" } });
    let (pressed, was_error) = said(&scene.station.relay(THREAD, &press));
    assert!(!was_error && pressed["ok"] == true, "{pressed}");
    assert_eq!(scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count(), 1);
    scene.station.request(ui::Request::Pause);
    refused();
    scene.station.request(ui::Request::Stop(ui::EndWhy::Person));
    let pause = scene.queue.locked().remove(0);
    pause();
    refused();
    scene.settle();
    assert!(!scene.is_open());
    scene.go(THREAD);
    assert_ne!(attended::live().unwrap().controller().lease_facts(THREAD).unwrap().id, lease);
}
