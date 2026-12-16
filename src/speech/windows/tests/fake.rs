//! A PC and a recognizer made of what a test says.

use super::super::{Event, Facts, Mic, Offline, Online, Provider, Recognizer, Stamped, Tag, Takes, Trouble, Way};
use crate::voice::turns::CaptureId;
use crate::voice::turns::tests::fixtures::{Bench, down};
use crate::voice::turns::Config;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub fn tag(text: &str) -> Tag {
    Tag::parse(text).expect("a language")
}

pub fn recognizer(id: &str, languages: &[&str], takes: Takes) -> Offline {
    Offline { id: id.to_string(), name: format!("Recognizer {id}"), languages: languages.iter().map(|language| tag(language)).collect(), takes }
}

/// A PC as an English one is: a desktop recognizer for US English, online dictation that lists English and Russian and is switched on, a microphone that nothing refuses.
pub fn pc() -> Facts {
    Facts {
        offline: vec![recognizer("MS-1033-80-DESK", &["en-US", "en"], Takes::Dictation)],
        online: Online { languages: vec![tag("en-US"), tag("ru-RU")], switched_on: Some(true) },
        microphone: Mic::Ready,
        system_language: Some(tag("en-US")),
    }
}

/// What the test tells a recognizer, and what the recognizer was asked.
#[derive(Default)]
pub struct Script {
    /// What the recognizer tells at its next look.
    pub queue: Vec<Stamped>,
    /// What it tells once it is asked to finish (stamped with its own capture).
    pub on_finish: Vec<Event>,
    pub finish_asked: u32,
    pub abort_asked: u32,
}

/// The PC, as a provider.
pub struct Fake {
    pub facts: Mutex<Facts>,
    pub refusal: Mutex<Option<Trouble>>,
    pub fail_open: Mutex<Option<Trouble>>,
    pub script: Arc<Mutex<Script>>,
    /// The captures that were opened, and the way that each was opened by.
    pub opened: Mutex<Vec<(u64, Way)>>,
    /// How many recognizers were dropped.
    pub released: Arc<AtomicUsize>,
    /// How many times the PC was read.
    pub reads: AtomicUsize,
}

impl Fake {
    pub fn new(facts: Facts) -> Arc<Fake> {
        Arc::new(Fake {
            facts: Mutex::new(facts),
            refusal: Mutex::new(None),
            fail_open: Mutex::new(None),
            script: Arc::new(Mutex::new(Script::default())),
            opened: Mutex::new(Vec::new()),
            released: Arc::new(AtomicUsize::new(0)),
            reads: AtomicUsize::new(0),
        })
    }

    pub fn english() -> Arc<Fake> {
        Fake::new(pc())
    }

    pub fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().expect("the script")
    }

    pub fn opened(&self) -> Vec<(u64, Way)> {
        self.opened.lock().expect("the opened").clone()
    }

    pub fn released(&self) -> usize {
        self.released.load(Ordering::SeqCst)
    }

    /// The stamp of the capture that was opened last.
    pub fn stamp(&self) -> u64 {
        self.opened().last().expect("a capture was opened").0
    }

    /// The recognizer of the capture that was opened last tells `event`.
    pub fn tell(&self, event: Event) {
        let capture = self.stamp();
        self.tell_for(capture, event);
    }

    /// An event stamped with the capture `capture`, whichever is open: what a recognizer says late, or says of another.
    pub fn tell_for(&self, capture: u64, event: Event) {
        self.script().queue.push(Stamped { capture, event });
    }

    pub fn phrase(&self, text: &str, at: u64) {
        self.tell(Event::Phrase { text: text.to_string(), at: Some(at) });
    }

    /// What the recognizer tells once it is asked to finish.
    pub fn when_finished(&self, events: Vec<Event>) {
        self.script().on_finish = events;
    }
}

struct Open {
    capture: u64,
    script: Arc<Mutex<Script>>,
    released: Arc<AtomicUsize>,
}

impl Recognizer for Open {
    fn poll(&mut self, out: &mut Vec<Stamped>) {
        out.append(&mut self.script.lock().expect("the script").queue);
    }

    fn finish(&mut self) {
        let mut script = self.script.lock().expect("the script");
        script.finish_asked += 1;
        let more: Vec<Stamped> = std::mem::take(&mut script.on_finish).into_iter().map(|event| Stamped { capture: self.capture, event }).collect();
        script.queue.extend(more);
    }

    fn abort(&mut self) {
        self.script.lock().expect("the script").abort_asked += 1;
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.released.fetch_add(1, Ordering::SeqCst);
    }
}

impl Provider for Fake {
    fn refusal(&self) -> Option<Trouble> {
        self.refusal.lock().expect("the refusal").clone()
    }

    fn facts(&self) -> Facts {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.facts.lock().expect("the facts").clone()
    }

    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble> {
        if let Some(trouble) = self.fail_open.lock().expect("the failure").clone() {
            return Err(trouble);
        }
        self.opened.lock().expect("the opened").push((capture, way.clone()));
        Ok(Box::new(Open { capture, script: self.script.clone(), released: self.released.clone() }))
    }
}

/// A capture of the conversation, as its order gives one out: the port is asked to open for it and a test has no other way to make one.
pub fn capture_id() -> CaptureId {
    let mut bench = Bench::new(Config::default());
    bench.at(0, down());
    bench.id()
}

/// Waits until `ready` is true: a state is waited for, and the deadline only ends a hang.
pub fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while !ready() {
        assert!(Instant::now() < deadline, "gave up waiting until {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
