//! The controller over a fake window, a clock that stands still until it is told to move, a guard that says what it is told to, and a log that is kept:
//! what the tests of the controller, and of whatever is wired to it, are made on.

use super::fake::Fake;
use super::{Asker, Authority, Caller, Controller, Grant, Response, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub struct Rig {
    pub controller: Controller,
    pub fake: Arc<Fake>,
    pub now: Arc<AtomicU64>,
    /// What the controller wrote to the log, line by line.
    pub log: Arc<Mutex<Vec<String>>>,
    /// What the guard was asked, in order.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// What the guard answers.
    pub verdict: Arc<Mutex<Response>>,
}

impl Rig {
    pub fn new() -> Rig {
        Rig::over(Fake::new("Fixture"))
    }

    pub fn over(fake: Fake) -> Rig {
        let fake = Arc::new(fake);
        let now = Arc::new(AtomicU64::new(1_000_000));
        let log = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let verdict = Arc::new(Mutex::new(Response::yes("allowed")));
        let counter = Arc::new(AtomicU32::new(0));
        let guard = {
            let (asked, verdict) = (asked.clone(), verdict.clone());
            move |request: &Value| -> Value {
                asked.locked().push(request.clone());
                let said = verdict.locked().to_value();
                said
            }
        };
        let controller = Controller::new(fake.clone())
            .with_guard(Arc::new(guard))
            .with_clock({
                let now = now.clone();
                move || now.load(Ordering::SeqCst)
            })
            .with_ids(move |word| format!("{word}-{}", counter.fetch_add(1, Ordering::SeqCst) + 1))
            .with_log({
                let log = log.clone();
                move |what| log.locked().push(what.to_string())
            });
        Rig { controller, fake, now, log, asked, verdict }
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

    /// The person's yes for the fake window `w1`.
    pub fn grant(&self, thread: &str, authority: Authority) -> Grant {
        self.controller.grant(thread, "w1", Scope::Window, authority, 60_000).expect("the person's yes is taken")
    }

    pub fn ask(&self, asker: &Asker, request: Value) -> Value {
        self.controller.handle(asker, &request)
    }

    /// The agent looks at the lent window: what it is given back is the tree and the frame to act on.
    pub fn look(&self, thread: &str, grant: &Grant) -> Value {
        self.ask(
            &Rig::agent(thread),
            json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }),
        )
    }

    /// An `act` that clicks the element called `name`, on `frame`.
    pub fn click(&self, thread: &str, grant: &Grant, frame: &Value, name: &str) -> Value {
        self.ask(
            &Rig::agent(thread),
            json!({
                "v": 1, "op": "act", "thread": thread, "lease": grant.lease, "window": grant.window,
                "generation": grant.generation, "frame": frame,
                "selector": { "role": "button", "name": name }, "action": { "kind": "click" },
            }),
        )
    }

    /// The lines the log has, as one text.
    pub fn logged(&self) -> String {
        self.log.locked().join("\n")
    }
}
