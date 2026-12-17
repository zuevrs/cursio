//! The controller over a fake window, a clock that stands still until it is told to move, a guard that says what it is told to, and a log that is kept:
//! what the tests of the controller, and of whatever is wired to it, are made on.

use super::fake::Fake;
use super::{Asker, Authority, Caller, Controller, Event, Grant, Response, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What the guard does as it is asked, before it answers: the person's hand, a Thread that closes, a window that changes.
pub type Hook = Arc<dyn Fn() + Send + Sync>;

pub struct Rig {
    pub controller: Arc<Controller>,
    pub fake: Arc<Fake>,
    pub now: Arc<AtomicU64>,
    /// What the controller wrote to the log, line by line.
    pub log: Arc<Mutex<Vec<String>>>,
    /// What the guard was asked, in order.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// What the guard answers.
    pub verdict: Arc<Mutex<Response>>,
    /// What happens while the guard thinks.
    pub during: Arc<Mutex<Option<Hook>>>,
    /// What the controller told, in order.
    pub events: Arc<Mutex<Vec<Event>>>,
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
        let during: Arc<Mutex<Option<Hook>>> = Arc::new(Mutex::new(None));
        let counter = Arc::new(AtomicU32::new(0));
        let guard = {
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
        let events = Arc::new(Mutex::new(Vec::new()));
        controller.subscribe({
            let events = events.clone();
            move |event| events.locked().push(event.clone())
        });
        Rig { controller: Arc::new(controller), fake, now, log, asked, verdict, during, events }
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

    /// The person's yes for the fake window `w1`, to a Thread that is open from now on.
    pub fn grant(&self, thread: &str, authority: Authority) -> Grant {
        self.grant_for(thread, authority, 60_000)
    }

    /// The same, for `ttl_ms`.
    pub fn grant_for(&self, thread: &str, authority: Authority, ttl_ms: u64) -> Grant {
        self.open(thread);
        self.controller.grant(thread, "w1", Scope::Window, authority, ttl_ms).expect("the person's yes is taken")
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

    /// What the controller has told so far.
    pub fn told(&self) -> Vec<Event> {
        self.events.locked().clone()
    }

    /// The lines the log has, as one text.
    pub fn logged(&self) -> String {
        self.log.locked().join("\n")
    }
}
