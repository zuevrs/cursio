//! The controller of attended window control over the fixture: the one `Controller` of the boundary, a clock that stands still until it is told to move, a policy
//! that says what it is told to, a log that is kept, and the events it tells. Nothing here decides anything of its own; it only wires what the proof is made on.

use super::fixture::{Build, Fixture};
use crate::screen::attended::{Asker, Authority, Caller, Controller, Event, Grant, Response, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What the policy does as it is asked, before it answers: the person's hand, a Thread that closes, a window that changes.
pub type Hook = Arc<dyn Fn() + Send + Sync>;

pub struct Bench {
    pub controller: Arc<Controller>,
    pub fixture: Arc<Fixture>,
    pub now: Arc<AtomicU64>,
    /// What the controller wrote to the log, line by line.
    pub log: Arc<Mutex<Vec<String>>>,
    /// What the policy was asked, in order.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// What the policy answers.
    pub verdict: Arc<Mutex<Response>>,
    /// What happens while the policy thinks.
    pub during: Arc<Mutex<Option<Hook>>>,
    /// What the controller told, in order.
    pub events: Arc<Mutex<Vec<Event>>>,
}

/// A selector of what an element is and what it is in, never where it is.
pub fn by(role: &str, name: &str, within: &[(&str, &str)]) -> Value {
    let mut selector = json!({ "role": role, "name": name });
    if !within.is_empty() {
        selector["within"] = Value::Array(within.iter().map(|(role, name)| json!({ "role": role, "name": name })).collect());
    }
    selector
}

impl Bench {
    /// The fixture app started in `build`, and the controller over it.
    pub fn new(build: Build) -> Bench {
        let fixture = Arc::new(Fixture::new(build));
        let now = Arc::new(AtomicU64::new(1_000_000));
        let log = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let verdict = Arc::new(Mutex::new(Response::yes("allowed")));
        let during: Arc<Mutex<Option<Hook>>> = Arc::new(Mutex::new(None));
        let counter = Arc::new(AtomicU32::new(0));
        let policy = {
            let (asked, verdict, during) = (asked.clone(), verdict.clone(), during.clone());
            move |request: &Value| -> Value {
                asked.locked().push(request.clone());
                let hook = during.locked().clone();
                if let Some(hook) = hook {
                    hook();
                }
                verdict.locked().to_value()
            }
        };
        let controller = Controller::new(fixture.clone())
            .with_guard(Arc::new(policy))
            .with_clock({
                let now = now.clone();
                move || now.load(Ordering::SeqCst)
            })
            .with_ids(move |word| format!("{word}-{}", counter.fetch_add(1, Ordering::SeqCst) + 1))
            .with_log({
                let log = log.clone();
                move |what| log.locked().push(what.to_string())
            });
        let events = Arc::new(Mutex::new(Vec::new()));
        controller.subscribe({
            let events = events.clone();
            move |event| events.locked().push(event.clone())
        });
        Bench { controller: Arc::new(controller), fixture, now, log, asked, verdict, during, events }
    }

    /// Moves the clock.
    pub fn wait(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn agent(thread: &str) -> Asker {
        Asker::new(thread, Caller::Agent)
    }

    pub fn person() -> Asker {
        Asker::new("", Caller::Person)
    }

    /// The host's word that a Thread is open.
    pub fn open(&self, thread: &str) {
        self.controller.thread_began(thread).expect("a Thread of the tests has a name");
    }

    /// The person's yes for the window the app has now, to a Thread that is open from now on.
    pub fn grant(&self, thread: &str, authority: Authority) -> Grant {
        self.grant_for(thread, authority, 60_000)
    }

    pub fn grant_for(&self, thread: &str, authority: Authority, ttl_ms: u64) -> Grant {
        self.open(thread);
        self.controller
            .grant(thread, &self.fixture.window(), Scope::Window, authority, ttl_ms)
            .expect("the person's yes is taken")
    }

    pub fn ask(&self, asker: &Asker, request: Value) -> Value {
        self.controller.handle(asker, &request)
    }

    /// The agent looks at the lent window: what it is given back is the tree and the frame to act on.
    pub fn look(&self, thread: &str, grant: &Grant) -> Value {
        self.ask(
            &Bench::agent(thread),
            json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }),
        )
    }

    /// One action on one element, on `frame`: what the agent asks when it has looked.
    pub fn work(&self, thread: &str, grant: &Grant, frame: &Value, selector: Value, action: Value) -> Value {
        self.ask(
            &Bench::agent(thread),
            json!({
                "v": 1, "op": "act", "thread": thread, "lease": grant.lease, "window": grant.window,
                "generation": grant.generation, "frame": frame, "selector": selector, "action": action,
            }),
        )
    }

    /// The agent points at an element, on `frame`.
    pub fn show(&self, thread: &str, grant: &Grant, frame: &Value, selector: Value) -> Value {
        self.ask(
            &Bench::agent(thread),
            json!({
                "v": 1, "op": "show", "thread": thread, "lease": grant.lease, "window": grant.window,
                "generation": grant.generation, "frame": frame, "selector": selector,
            }),
        )
    }

    /// What the controller has told so far.
    pub fn told(&self) -> Vec<Event> {
        self.events.locked().clone()
    }

    /// The lines the log has, as one text.
    pub fn logged(&self) -> String {
        self.log.locked().join("\n")
    }
}

/// The value of the element called `name` in a tree, as the agent reads it: what the window says, without a picture.
pub fn value_of(tree: &Value, name: &str) -> Option<String> {
    if tree["name"].as_str() == Some(name) {
        if let Some(value) = tree["value"].as_str() {
            return Some(value.to_string());
        }
    }
    tree["children"].as_array()?.iter().find_map(|child| value_of(child, name))
}

/// The `ref` that the tree gave the element called `name`: good for the frame of that tree and for no other.
pub fn ref_of(tree: &Value, name: &str) -> Option<String> {
    if tree["name"].as_str() == Some(name) {
        if let Some(reference) = tree["ref"].as_str() {
            return Some(reference.to_string());
        }
    }
    tree["children"].as_array()?.iter().find_map(|child| ref_of(child, name))
}
