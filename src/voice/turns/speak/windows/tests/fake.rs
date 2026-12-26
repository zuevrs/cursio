//! The stand-in for SAPI. It says nothing and opens nothing of the PC: it lists the voices that the test gives it, remembers every call that the room made (and on which thread), and ends a text only when the
//! test says so. Like the system it tells of the end of a text that was silenced or replaced, as a late word, so that the adapter is made to tell it from the end of the text being said.
//!
//! It also has the PC's output, which the test moves: an output is made for the place that the PC plays to when it is made, and says that it has moved once the PC plays to another (`Output::moved`), as
//! SAPI's does. The place is only a name here, and nothing is played to it.

use super::super::engine::{Ended, Endpoint, Engine, Fault, Output, Stream};
use crate::testkit::slack_for;
use crate::voice::turns::speak::{Grade, Pace, Voice};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// What the room asked of the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Call {
    Voices,
    Open,
    /// A text, said through the output that was made as the `output`th.
    Say { output: usize, voice: Option<String>, text: String },
    Silence,
    /// The output was let go of.
    Closed,
}

#[derive(Default)]
struct Inner {
    /// What `voices` gives, where the test says so: else the usual three.
    listed: Option<Result<Vec<Voice>, Fault>>,
    cannot_open: Option<Fault>,
    cannot_say: Option<Fault>,
    falls_over: bool,
    /// `voices` waits, once it is called, for `release`.
    held: bool,
    /// The room is inside `voices` now.
    listing: bool,
    /// `open` waits, once it is called, for `release`.
    held_open: bool,
    /// The room is inside `open` now.
    opening: bool,
    /// Where the PC plays to, where the test says so: else the one output that it usually has.
    place: Option<Endpoint>,
    /// How many outputs were made.
    made: usize,
    /// The pace that each output was given before a text, as the output that was given it (numbered as they were made) and the pace.
    paces: Vec<(usize, Pace)>,
    last: Stream,
    live: Option<Stream>,
    told: Vec<(Stream, Ended)>,
    calls: Vec<(Call, ThreadId)>,
    outputs: usize,
}

impl Inner {
    fn record(&mut self, call: Call) {
        self.calls.push((call, std::thread::current().id()));
    }

    fn place(&self) -> Endpoint {
        self.place.clone().unwrap_or_else(|| Endpoint::At("the speakers".to_string()))
    }
}

/// The test's handle on the stand-in, which the voice is given a clone of.
#[derive(Clone, Default)]
pub(super) struct Fake(Arc<(Mutex<Inner>, Condvar)>);

fn voice(id: &str, name: &str, language: &str, preferred: bool) -> Voice {
    Voice { id: id.to_string(), name: name.to_string(), language: language.to_string(), grade: Grade::Compact, skip: false, preferred }
}

/// The voices of a PC with English of two places and Russian.
pub(super) fn usual() -> Vec<Voice> {
    vec![voice("en-us-david", "David", "en-US", true), voice("en-gb-hazel", "Hazel", "en-GB", false), voice("ru-ru-irina", "Irina", "ru-RU", true)]
}

/// A PC whose only voices are English.
pub(super) fn only_english() -> Vec<Voice> {
    usual().into_iter().filter(|voice| voice.language.starts_with("en")).collect()
}

impl Fake {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wake(&self) {
        self.0.1.notify_all();
    }

    /// Waits until `ready` holds of the stand-in's state, for as long as a slow machine may take: what never comes is a failure that says `what`.
    fn wait_until(&self, what: &str, ready: impl Fn(&Inner) -> bool) {
        let inner = self.inner();
        let (_inner, outcome) = self.0.1.wait_timeout_while(inner, slack_for(Duration::from_secs(30)), |inner| !ready(inner)).unwrap_or_else(PoisonError::into_inner);
        assert!(!outcome.timed_out(), "{what}");
    }

    // What the PC has, and what goes wrong with it.

    pub(super) fn lists(&self, voices: Vec<Voice>) {
        self.inner().listed = Some(Ok(voices));
    }

    pub(super) fn cannot_list(&self, fault: Fault) {
        self.inner().listed = Some(Err(fault));
    }

    pub(super) fn cannot_open(&self, fault: Fault) {
        self.inner().cannot_open = Some(fault);
    }

    pub(super) fn opens_again(&self) {
        self.inner().cannot_open = None;
    }

    pub(super) fn cannot_say(&self, fault: Fault) {
        self.inner().cannot_say = Some(fault);
    }

    pub(super) fn says_again(&self) {
        self.inner().cannot_say = None;
    }

    /// The engine panics when it is asked to say something.
    pub(super) fn falls_over(&self, yes: bool) {
        self.inner().falls_over = yes;
    }

    /// The next listing of the voices does not return until `release`.
    pub(super) fn hold_the_list(&self) {
        self.inner().held = true;
    }

    /// The next output that is made does not return from `open` until `release`.
    pub(super) fn hold_the_open(&self) {
        self.inner().held_open = true;
    }

    /// The room goes on from the list, or from the output that it was making, in which it was held.
    pub(super) fn release(&self) {
        {
            let mut inner = self.inner();
            inner.held = false;
            inner.held_open = false;
        }
        self.wake();
    }

    pub(super) fn wait_until_listing(&self) {
        self.wait_until("the room is listing the voices", |inner| inner.listing);
    }

    pub(super) fn wait_until_opening(&self) {
        self.wait_until("the room is making an output", |inner| inner.opening);
    }

    /// Whether the room is inside the engine's list now.
    pub(super) fn is_listing(&self) -> bool {
        self.inner().listing
    }

    // Where the PC plays to. An output is made for the place that it is when the output is made.

    /// The PC plays to the output named `place` from now on: the one that outputs were made for, if that is its name, and another if it is not.
    pub(super) fn plays_to(&self, place: &str) {
        self.inner().place = Some(Endpoint::At(place.to_string()));
    }

    /// The PC has no output left to play to, and none can be made.
    pub(super) fn loses_the_output(&self) {
        let mut inner = self.inner();
        inner.place = Some(Endpoint::Nowhere);
        inner.cannot_open = Some(Fault::Unavailable);
    }

    /// An output is there again, named `place`, and one can be made.
    pub(super) fn gets_an_output(&self, place: &str) {
        let mut inner = self.inner();
        inner.place = Some(Endpoint::At(place.to_string()));
        inner.cannot_open = None;
    }

    /// Windows cannot say where the PC plays to.
    pub(super) fn cannot_tell_where_it_plays(&self) {
        self.inner().place = Some(Endpoint::Unknown);
    }

    /// Waits until the room's thread has gone: it holds a handle on the stand-in for as long as it lives, and so does an output that it keeps open.
    pub(super) fn wait_until_alone(&self) {
        let deadline = Instant::now() + slack_for(Duration::from_secs(30));
        while Arc::strong_count(&self.0) > 1 {
            assert!(Instant::now() < deadline, "the room's thread ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub(super) fn wait_until_closed(&self, outputs: usize) {
        self.wait_until("the output is let go of", |inner| inner.calls.iter().filter(|(call, _)| *call == Call::Closed).count() >= outputs);
    }

    // How the texts end.

    /// The text being said comes to its end.
    pub(super) fn finish(&self) {
        let mut inner = self.inner();
        if let Some(stream) = inner.live.take() {
            inner.told.push((stream, Ended::Finished));
        }
    }

    /// The text being said ends because the engine failed.
    pub(super) fn fail(&self, fault: Fault) {
        let mut inner = self.inner();
        if let Some(stream) = inner.live.take() {
            inner.told.push((stream, Ended::Failed(fault)));
        }
    }

    /// The engine tells, late, that `stream` ended.
    pub(super) fn tell_late(&self, stream: Stream) {
        self.inner().told.push((stream, Ended::Finished));
    }

    /// The text that is being said, as the engine numbered it.
    pub(super) fn live(&self) -> Option<Stream> {
        self.inner().live
    }

    // What the engine was asked.

    pub(super) fn calls(&self) -> Vec<Call> {
        self.inner().calls.iter().map(|(call, _)| call.clone()).collect()
    }

    /// The texts that were given to the engine to say, in order.
    pub(super) fn said(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Say { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }

    /// The voice that each text was given with, in order: none where the engine's own was asked for.
    pub(super) fn voices_said_with(&self) -> Vec<Option<String>> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Say { voice, .. } => Some(voice),
                _ => None,
            })
            .collect()
    }

    /// The output that each text was said through, in order, as the outputs were numbered when they were made (from 1).
    pub(super) fn said_through(&self) -> Vec<usize> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Say { output, .. } => Some(output),
                _ => None,
            })
            .collect()
    }

    /// The pace that the output that was made as the `output`th was given before each text, in order.
    pub(super) fn paces_of(&self, output: usize) -> Vec<Pace> {
        self.inner().paces.iter().filter(|(of, _)| *of == output).map(|(_, pace)| *pace).collect()
    }

    fn count(&self, wanted: Call) -> usize {
        self.calls().into_iter().filter(|call| *call == wanted).count()
    }

    pub(super) fn silences(&self) -> usize {
        self.count(Call::Silence)
    }

    pub(super) fn opens(&self) -> usize {
        self.count(Call::Open)
    }

    pub(super) fn listings(&self) -> usize {
        self.count(Call::Voices)
    }

    /// How many outputs are open now.
    pub(super) fn outputs(&self) -> usize {
        self.inner().outputs
    }

    /// The threads that the engine was called on, each once.
    pub(super) fn threads(&self) -> Vec<ThreadId> {
        let mut threads: Vec<ThreadId> = Vec::new();
        for (_, thread) in &self.inner().calls {
            if !threads.contains(thread) {
                threads.push(*thread);
            }
        }
        threads
    }
}

impl Engine for Fake {
    fn voices(&self) -> Result<Vec<Voice>, Fault> {
        let mut inner = self.inner();
        inner.record(Call::Voices);
        inner.listing = true;
        self.wake();
        let (mut inner, _) = self.0.1.wait_timeout_while(inner, slack_for(Duration::from_secs(30)), |inner| inner.held).unwrap_or_else(PoisonError::into_inner);
        inner.listing = false;
        match &inner.listed {
            Some(listed) => listed.clone(),
            None => Ok(usual()),
        }
    }

    fn open(&self) -> Result<Box<dyn Output>, Fault> {
        let mut inner = self.inner();
        inner.record(Call::Open);
        // As SAPI's, the output is made for the place that the PC plays to before it is made, and not after.
        let was = inner.place();
        inner.opening = true;
        self.wake();
        let (mut inner, _) = self.0.1.wait_timeout_while(inner, slack_for(Duration::from_secs(30)), |inner| inner.held_open).unwrap_or_else(PoisonError::into_inner);
        inner.opening = false;
        if let Some(fault) = &inner.cannot_open {
            return Err(fault.clone());
        }
        inner.outputs += 1;
        inner.made += 1;
        let number = inner.made;
        Ok(Box::new(Out { fake: self.clone(), number, was }))
    }
}

struct Out {
    fake: Fake,
    /// Which output of the engine this is, counted from 1 in the order they were made.
    number: usize,
    /// Where the PC played to when it was made.
    was: Endpoint,
}

impl Output for Out {
    fn pace(&mut self, pace: Pace) {
        self.fake.inner().paces.push((self.number, pace));
    }

    fn say(&mut self, voice: Option<&str>, text: &str, _wanted: &dyn Fn() -> bool) -> Result<Stream, Fault> {
        let falls_over = {
            let mut inner = self.fake.inner();
            inner.record(Call::Say { output: self.number, voice: voice.map(str::to_string), text: text.to_string() });
            inner.falls_over
        };
        // Outside the lock, so that the panic does not poison what the test reads afterwards.
        assert!(!falls_over, "the stand-in's engine fell over");
        let mut inner = self.fake.inner();
        if let Some(fault) = &inner.cannot_say {
            return Err(fault.clone());
        }
        // What was being said is replaced, and the engine tells of its end as it does of any.
        if let Some(old) = inner.live.take() {
            inner.told.push((old, Ended::Finished));
        }
        inner.last += 1;
        let stream = inner.last;
        inner.live = Some(stream);
        Ok(stream)
    }

    fn silence(&mut self) {
        let mut inner = self.fake.inner();
        inner.record(Call::Silence);
        if let Some(old) = inner.live.take() {
            inner.told.push((old, Ended::Finished));
        }
    }

    fn ended(&mut self) -> Vec<(Stream, Ended)> {
        std::mem::take(&mut self.fake.inner().told)
    }

    fn moved(&mut self) -> bool {
        let now = self.fake.inner().place();
        self.was.moved_to(&now)
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        let mut inner = self.fake.inner();
        inner.record(Call::Closed);
        inner.outputs -= 1;
        self.fake.wake();
    }
}
