//! The microphone and recognizer of Windows behind the conversation's input port (`Microphone`), beside the Mac's (`SenseMic`) and with nothing shared with the voice that reads a reply aloud.
//!
//! What the port promises the window's thread: no call here waits. `open` starts the thread of the capture and returns, `stop` and `cancel` send it a word, `poll` reads what it told. The
//! thread reads what the PC can do, decides the way (`decide`), opens the microphone and the recognizer, and lets go of them whichever way the capture ends; if the way is not allowed or is
//! not there, the capture's first and last word is a `Failed` that says exactly what is missing, and nothing was opened.
//!
//! `stop` is the ask for the last words, as the Mac's adapter has it: the microphone stays open for the tail of the talk, and a little longer while a person is still speaking, and then the
//! recognizer is asked (`capture`). A microphone that goes away from under a talk that is still listened to is told once as `MicEvent::Lost`, as the Mac's is, and the capture is let go of with it.
//! What the talk had said in full by then is told first, once, as its last words (`MicEvent::Heard` with `Said`) and in the same beat, and what was in progress is told with nothing: the conversation
//! keeps the words that were said and does not send them behind a person's back, which a loss alone cannot tell it to do.
//!
//! A conversation whose key is still down goes on over a capture that said its last words by itself: it lets that one go (`cancel`) and opens the next at once. A PC that has no microphone for that
//! next capture has lost the one that the talk was listened to with, and the capture is told as that (`MicEvent::Lost`): it is not a PC that never had one, which is what a fresh press finds.
//!
//! A capture whose recognizer ended by itself with words said stays open to the conversation until it lets go of it, as the Mac's does, but listens to nothing: its recognizer and input are closed
//! when its last words are told, and the meter of its microphone is all that is kept (`Told::Ended`). A microphone that goes before the conversation lets go of it is told once as `MicEvent::Lost`,
//! with no words (they were its last words), so that what was said is kept and not sent by a release that comes after a loss that nobody told. The watch ends when the conversation lets go of the
//! capture or asks it to stop, when the port is dropped, and at the latest with the capture's whole time (`Limits::whole`), and tells nothing then.
//!
//! A playback watch holds bounded PCM until adoption or cancellation. The port remembers the chosen language and online consent between captures.
//! A watch must have a local recognizer for that language. Online dictation cannot take its buffered audio.

use super::capture::Limits;
use super::facts::{Consent, Facts, Missing, Policy, Way, decide};
use super::provider::{Provider, pcm::Input};
use super::tag::Tag;
use super::trouble::Trouble;
use super::worker::{Ask, Told, Worker};
use crate::speech::{Access, Heard};
use crate::voice::turns::{CaptureId, MicEvent, Microphone};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

/// The number that stamps a capture. It is the process's own and is never used twice, so that what a recognizer says late can never be taken for what the next one says.
pub(super) fn next_stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Live {
    id: CaptureId,
    worker: Worker,
    /// Its recognizer ended by itself with words said, and was told so (`Told::Ended`): the capture is kept for as long as it watches its microphone, which is where it is still the conversation's
    /// to let go of, and what it tells then is the microphone going and nothing else.
    watching: bool,
}

pub struct WindowsMic {
    provider: Arc<dyn Provider>,
    call: Option<Arc<super::provider::pcm::Call>>,
    consent: Option<Consent>,
    limits: Limits,
    live: Vec<Live>,
    watch: Option<(CaptureId, Input)>,
    language: Option<Tag>,
    /// The capture that ended last, until the conversation lets go of it (`cancel`): only its number.
    ended: Option<CaptureId>,
    /// The conversation let go of the capture that ended last, at this beat: a capture that is opened now goes on over it (`Ask::continues`). It is forgotten at the next `poll`.
    going_on: bool,
}

impl WindowsMic {
    pub(crate) fn is_watching(&self, id: CaptureId) -> bool {
        self.watch.as_ref().is_some_and(|(active, _)| *active == id)
    }

    fn start(&mut self, id: CaptureId, language: &str, on_device: bool, input: Option<Input>) -> Result<(), String> {
        if self.watch.is_some() || self.live.iter().any(|live| live.id == id) {
            return Err(tr!("The microphone is already open for this talk").to_string());
        }
        self.language = Tag::parse(language);
        let ask = Ask {
            input,
            language: self.language.clone(),
            policy: Policy { local_only: on_device, consent: self.consent },
            continues: std::mem::take(&mut self.going_on),
            watches: true,
        };
        let worker = Worker::spawn_for(self.provider.clone(), next_stamp(), ask, self.limits.clone(), self.call.as_ref())?;
        self.live.push(Live { id, worker, watching: false });
        Ok(())
    }

    /// A port over `provider`: the system's (`system`), or a test's.
    pub fn with(provider: Arc<dyn Provider>) -> WindowsMic {
        WindowsMic { provider, call: None, consent: None, limits: Limits::default(), live: Vec::new(), watch: None, language: None, ended: None, going_on: false }
    }

    /// The port over this PC's own Windows: its recognizers, its microphone and its settings. Nothing is read or opened until a capture is.
    #[cfg(windows)]
    pub fn system() -> WindowsMic {
        WindowsMic::with(Arc::new(super::system::System))
    }

    /// The times of a capture, for a test that cannot wait for the real ones.
    #[cfg(test)]
    pub fn limited(mut self, limits: Limits) -> WindowsMic {
        self.limits = limits;
        self
    }

    /// Records the person's informed yes to the online dictation of Windows, or takes it back (none). Until a yes that counts (`Consent::counts`) is recorded, no capture goes online, and one
    /// that would have to is refused before anything is opened.
    pub fn allow_online(&mut self, consent: Option<Consent>) {
        self.consent = consent;
    }

    /// What this PC can do, read now: opens no microphone and asks nobody. It reads settings and lists recognizers, which takes a moment, so it is for a thread of its own.
    pub fn facts(&self) -> Facts {
        self.provider.facts()
    }

    /// The way that a capture in `language` (empty: Windows' own) would take now, or exactly what is missing, under what the port holds (`allow_online`) and `on_device`. Like `facts`, it is
    /// for a thread of its own. It is what the window reads before it offers a conversation, so that it says what is missing before anyone speaks.
    pub fn readiness(&self, language: &str, on_device: bool) -> Result<Way, Missing> {
        decide(&self.facts(), Tag::parse(language).as_ref(), &Policy { local_only: on_device, consent: self.consent })
    }
}

impl Microphone for WindowsMic {
    fn continuous(&mut self, enabled: bool) {
        if enabled && self.provider.native_input() {
            self.call.get_or_insert_with(Default::default);
        } else { self.call = None; }
    }

    fn mute_input(&mut self, muted: bool) {
        #[cfg(windows)]
        if let Some(call) = &self.call
            && let Some(source) = call.source.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        {
            source.ring.gate(muted);
        }
        #[cfg(not(windows))]
        let _ = muted;
    }

    fn access(&self) -> Access {
        match self.provider.refusal() {
            Some(trouble) => Access::Refused(trouble.say()),
            None => Access::Ready,
        }
    }

    /// Windows asks nobody for a desktop app's microphone: its Privacy settings are the answer, and they are read by `access`.
    fn ask(&mut self) {}

    fn language_changed(&mut self, language: &str) {
        self.language = Tag::parse(language);
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.start(id, language, on_device, None)
    }

    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        if self.watch.is_some() || !self.live.is_empty() { return Err(Trouble::Busy.say()) }
        let input = if let Some(call) = &self.call {
            let pcm = super::provider::pcm::Pcm::for_call(self.provider.as_ref(), true, Some(call))?;
            Input::produce(self.provider.clone(), pcm, self.language.clone())?
        } else { Input::start(self.provider.clone(), self.language.clone())? };
        self.watch = Some((id, input));
        Ok(())
    }

    fn unwatch(&mut self, id: CaptureId) {
        if self.is_watching(id) { self.watch = None; }
    }

    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, language: &str, _on_device: bool) -> Result<(), String> {
        if !self.is_watching(watch) { return Err(Trouble::DeviceLost.say()) }
        let Some((_, input)) = self.watch.take() else { return Err(Trouble::DeviceLost.say()) };
        input.0.adopt(preroll).map_err(|why| why.say())?;
        // The online recognizer always opens its own microphone. Only SAPI accepts this stream.
        self.start(id, language, true, Some(input))
    }

    fn stop(&mut self, id: CaptureId) {
        if let Some(live) = self.live.iter().find(|live| live.id == id) {
            live.worker.stop();
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        self.unwatch(id);
        // A capture that ended (it is over, or its recognizer ended by itself and its microphone is still watched) is let go of by the conversation as every one is, and where it goes on over a new
        // one it opens it at once: that one is the talk's, and what it finds is told as such.
        let was_over = self.ended == Some(id);
        if was_over {
            self.ended = None;
        }
        if was_over || self.live.iter().any(|live| live.id == id && live.watching) {
            self.going_on = true;
        }
        // What the recognizer says after this has nowhere to go: the capture's channel is dropped with it.
        if let Some(at) = self.live.iter().position(|live| live.id == id) {
            self.live.remove(at).worker.abort();
        }
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        // A capture that is let go of and one that goes on over it come in the same beat, or the second is no going on.
        self.going_on = false;
        let mut events = Vec::new();
        if let Some((id, input)) = &self.watch {
            let id = *id;
            match input.0.levels() {
                Ok(levels) => events.extend(levels.into_iter().map(|level| MicEvent::Heard(id, Heard::Level(level)))),
                Err(why) => {
                    self.watch = None;
                    events.push(if why == Trouble::DeviceLost {
                        MicEvent::Lost(id, why.say())
                    } else {
                        MicEvent::Heard(id, Heard::Failed(why.say()))
                    });
                }
            }
        }
        let mut over = Vec::new();
        for (at, live) in self.live.iter_mut().enumerate() {
            loop {
                match live.worker.try_recv() {
                    Ok(Told::Heard(heard)) => {
                        let last = matches!(heard, Heard::Said(_) | Heard::Failed(_));
                        events.push(MicEvent::Heard(live.id, heard));
                        if last {
                            over.push(at);
                            break;
                        }
                    }
                    // The recognizer ended by itself with its words said: they are told once, as the last words of the talk, and the capture is kept, for its microphone alone, until the conversation
                    // lets go of it. What is told after it is that microphone going, once, or nothing.
                    Ok(Told::Ended(said)) => {
                        events.push(MicEvent::Heard(live.id, Heard::Said(said)));
                        live.watching = true;
                    }
                    // The microphone went from under a talk that was listened to: told once, after what the recognizer said before it went, and the capture is let go of with it. It is not a failure of
                    // the recognizer and not a quiet room, and nothing is opened in its place: the next press, or the resume of a call, opens one on the input that is there then. What the talk had
                    // said in full is told before the loss, as its last words and in the same beat, so that it is kept and not lost with the rest: nothing that was in progress is.
                    Ok(Told::Lost { said, why }) => {
                        if let Some(text) = said {
                            events.push(MicEvent::Heard(live.id, Heard::Said(text)));
                        }
                        events.push(MicEvent::Lost(live.id, why));
                        over.push(at);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        // It ended without a last word: it says so, and without a why. One that was watching its microphone had said its last, and its watch ended with its time or a stop: that is no word.
                        if !live.watching {
                            events.push(MicEvent::Heard(live.id, Heard::Failed(String::new())));
                        }
                        over.push(at);
                        break;
                    }
                }
            }
        }
        // A capture that has said its last, or lost its microphone, is let go: its thread is already closing what it opened.
        let mut gone = Vec::new();
        for at in over.into_iter().rev() {
            gone.push(self.live.remove(at).id);
        }
        // The one that was opened last of them is the one that the conversation goes on from.
        if let Some(id) = gone.first() {
            self.ended = Some(*id);
        }
        events
    }

    fn busy(&self) -> bool {
        self.watch.is_some() || !self.live.is_empty()
    }
}

impl Drop for WindowsMic {
    /// A port that is dropped closes what is open.
    fn drop(&mut self) {
        for live in self.live.drain(..) {
            live.worker.abort();
        }
    }
}
