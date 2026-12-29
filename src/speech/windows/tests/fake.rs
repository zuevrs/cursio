//! A PC and a recognizer made of what a test says.

use super::super::provider::pcm::Pcm;
use super::super::{Event, Facts, Gauge, Mic, Offline, Online, Provider, Reading, Recognizer, Stamped, Tag, Takes, Trouble, Way, look};
use crate::voice::turns::CaptureId;
use crate::voice::turns::tests::fixtures::{Bench, down};
use crate::voice::turns::Config;
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    /// What the meter of the input gives at its next looks, in order, one at each look of the recognizer, or of the meter that is all that is left of one that ended by itself. Where none is left, a
    /// look gives no reading.
    pub readings: VecDeque<Reading>,
    /// How many times a recognizer was looked at.
    pub looks: u32,
    /// How many times the meter of a recognizer that ended by itself was looked at.
    pub watched: u32,
}

/// The PC, as a provider.
pub struct Fake {
    input: Mutex<Option<Arc<Pcm>>>,
    pub streams: AtomicUsize,
    pub facts: Mutex<Facts>,
    pub refusal: Mutex<Option<Trouble>>,
    pub fail_open: Mutex<Option<Trouble>>,
    /// Whether the default input has a meter for the recognizers that are opened: where it has none, they listen with no levels.
    pub has_meter: AtomicBool,
    pub script: Arc<Mutex<Script>>,
    /// The captures that were opened, and the way that each was opened by.
    pub opened: Mutex<Vec<(u64, Way)>>,
    /// How many recognizers were dropped.
    pub released: Arc<AtomicUsize>,
    /// How many meters are kept now, each of a recognizer that ended by itself and was handed over (`Recognizer::into_watch`).
    pub watching: Arc<AtomicUsize>,
    /// How many times the PC was read.
    pub reads: AtomicUsize,
}

impl Fake {
    pub fn recording(&self) -> bool {
        self.input.lock().expect("input").is_some()
    }

    pub fn feed(&self, samples: &[i16]) {
        self.input.lock().expect("input").as_ref().expect("recording").push(samples);
    }

    pub fn read_pcm(&self, bytes: &mut [u8]) -> usize {
        let input = self.input.lock().expect("input").clone().expect("recording");
        input.read(bytes)
    }

    pub fn new(facts: Facts) -> Arc<Fake> {
        Arc::new(Fake {
            input: Mutex::default(),
            streams: AtomicUsize::new(0),
            facts: Mutex::new(facts),
            refusal: Mutex::new(None),
            fail_open: Mutex::new(None),
            has_meter: AtomicBool::new(true),
            script: Arc::new(Mutex::new(Script::default())),
            opened: Mutex::new(Vec::new()),
            released: Arc::new(AtomicUsize::new(0)),
            watching: Arc::new(AtomicUsize::new(0)),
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

    /// How many meters of recognizers that ended by themselves are kept now.
    pub fn watching(&self) -> usize {
        self.watching.load(Ordering::SeqCst)
    }

    /// How many times such a meter was looked at, in all.
    pub fn watched(&self) -> u32 {
        self.script().watched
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

    /// What the meter of the input gives at the next looks of the recognizer, one at each, after what it was told before.
    pub fn reads(&self, readings: Vec<Reading>) {
        self.script().readings.extend(readings);
    }

    /// Whether the default input has a meter, for the recognizers that are opened after this.
    pub fn meter_is_there(&self, there: bool) {
        self.has_meter.store(there, Ordering::SeqCst);
    }
}

/// The meter of the default input, as a test says it is: it gives what it was given at the look of the recognizer, which is the script's next reading.
struct Endpoint {
    gives: Cell<Reading>,
}

impl Gauge for Endpoint {
    fn read(&self) -> Reading {
        self.gives.get()
    }
}

struct Open {
    capture: u64,
    script: Arc<Mutex<Script>>,
    released: Arc<AtomicUsize>,
    watching: Arc<AtomicUsize>,
    gauge: Option<Endpoint>,
}

/// What is left of the meter of a recognizer that ended by itself: it gives the script's next reading at each look, and is counted for as long as it is kept.
struct Watch {
    script: Arc<Mutex<Script>>,
    watching: Arc<AtomicUsize>,
}

impl Gauge for Watch {
    fn read(&self) -> Reading {
        let mut script = self.script.lock().expect("the script");
        script.watched += 1;
        script.readings.pop_front().unwrap_or(Reading::Unread)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.watching.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Recognizer for Open {
    /// What it was told, and then what its meter says, as the recognizers of the system do. What the script has for both is taken at one look, so that what a test tells together is told together.
    fn poll(&mut self, out: &mut Vec<Stamped>) {
        {
            let mut script = self.script.lock().expect("the script");
            script.looks += 1;
            out.append(&mut script.queue);
            if let Some(gauge) = &self.gauge {
                gauge.gives.set(script.readings.pop_front().unwrap_or(Reading::Unread));
            }
        }
        if let Some(event) = look(&mut self.gauge) {
            out.push(Stamped { capture: self.capture, event });
        }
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

    /// Its input is closed here, as the system's is, and it is dropped (and counted) at the end of the call: what is kept is its meter, where the input has one.
    fn into_watch(mut self: Box<Self>) -> Option<Box<dyn Gauge>> {
        self.abort();
        self.gauge.take()?;
        self.watching.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(Watch { script: self.script.clone(), watching: self.watching.clone() }))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.released.fetch_add(1, Ordering::SeqCst);
    }
}

impl Provider for Fake {
    fn record(&self, pcm: Arc<Pcm>) -> Result<(), Trouble> {
        self.streams.fetch_add(1, Ordering::SeqCst);
        *self.input.lock().expect("input") = Some(pcm.clone());
        wait_until("the capture thread was released", || pcm.closed());
        self.input.lock().expect("input").take();
        Ok(())
    }

    fn open_pcm(&self, capture: u64, way: &Way, pcm: Arc<Pcm>) -> Result<Box<dyn Recognizer>, Trouble> {
        let input = self.input.lock().expect("input");
        assert!(input.as_ref().is_some_and(|active| Arc::ptr_eq(active, &pcm)));
        assert!(matches!(way, Way::OnThisPc { .. }));
        self.open(capture, way)
    }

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
        let gauge = self.has_meter.load(Ordering::SeqCst).then(|| Endpoint { gives: Cell::new(Reading::Unread) });
        Ok(Box::new(Open { capture, script: self.script.clone(), released: self.released.clone(), watching: self.watching.clone(), gauge }))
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
