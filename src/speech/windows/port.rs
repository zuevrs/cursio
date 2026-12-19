//! The microphone and recognizer of Windows behind the conversation's input port (`Microphone`), beside the Mac's (`SenseMic`) and with nothing shared with the voice that reads a reply aloud.
//!
//! What the port promises the window's thread: no call here waits. `open` starts the thread of the capture and returns, `stop` and `cancel` send it a word, `poll` reads what it told. The
//! thread reads what the PC can do, decides the way (`decide`), opens the microphone and the recognizer, and lets go of them whichever way the capture ends; if the way is not allowed or is
//! not there, the capture's first and last word is a `Failed` that says exactly what is missing, and nothing was opened.
//!
//! `stop` is the ask for the last words, as the Mac's adapter has it: the microphone stays open for the tail of the talk, and a little longer while a person is still speaking, and then the
//! recognizer is asked (`capture`). A microphone that goes away from under a talk that is still listened to is told once as `MicEvent::Lost`, as the Mac's is, and the capture is let go of with it.
//!
//! Nothing is remembered here beyond the captures that are open: not the facts of the PC (they are read for each capture, and a device that comes or goes is seen by the next one), not the
//! microphone, not a transcript. The person's yes to the online dictation (`allow_online`) is held for the life of this port and is never written anywhere.

use super::capture::Limits;
use super::facts::{Consent, Facts, Missing, Policy, Way, decide};
use super::provider::Provider;
use super::tag::Tag;
use super::worker::{Ask, Told, Worker};
use crate::speech::{Access, Heard};
use crate::voice::turns::{CaptureId, MicEvent, Microphone};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::TryRecvError;

/// The number that stamps a capture. It is the process's own and is never used twice, so that what a recognizer says late can never be taken for what the next one says.
pub(super) fn next_stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Live {
    id: CaptureId,
    worker: Worker,
}

pub struct WindowsMic {
    provider: Arc<dyn Provider>,
    consent: Option<Consent>,
    limits: Limits,
    live: Vec<Live>,
}

impl WindowsMic {
    /// A port over `provider`: the system's (`system`), or a test's.
    pub fn with(provider: Arc<dyn Provider>) -> WindowsMic {
        WindowsMic { provider, consent: None, limits: Limits::default(), live: Vec::new() }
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
    fn access(&self) -> Access {
        match self.provider.refusal() {
            Some(trouble) => Access::Refused(trouble.say()),
            None => Access::Ready,
        }
    }

    /// Windows asks nobody for a desktop app's microphone: its Privacy settings are the answer, and they are read by `access`.
    fn ask(&mut self) {}

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        if self.live.iter().any(|live| live.id == id) {
            return Err(tr!("The microphone is already open for this talk").to_string());
        }
        let ask = Ask { language: Tag::parse(language), policy: Policy { local_only: on_device, consent: self.consent } };
        let worker = Worker::spawn(self.provider.clone(), next_stamp(), ask, self.limits.clone())?;
        self.live.push(Live { id, worker });
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        if let Some(live) = self.live.iter().find(|live| live.id == id) {
            live.worker.stop();
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        // What the recognizer says after this has nowhere to go: the capture's channel is dropped with it.
        if let Some(at) = self.live.iter().position(|live| live.id == id) {
            self.live.remove(at).worker.abort();
        }
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        let mut events = Vec::new();
        let mut over = Vec::new();
        for (at, live) in self.live.iter().enumerate() {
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
                    // The microphone went from under a talk that was listened to: told once, after what the recognizer said before it went, and the capture is let go of with it. It is not a failure of
                    // the recognizer and not a quiet room, and nothing is opened in its place: the next press, or the resume of a call, opens one on the input that is there then.
                    Ok(Told::Lost(why)) => {
                        events.push(MicEvent::Lost(live.id, why));
                        over.push(at);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        // It ended without a last word: it says so, and without a why.
                        events.push(MicEvent::Heard(live.id, Heard::Failed(String::new())));
                        over.push(at);
                        break;
                    }
                }
            }
        }
        // A capture that has said its last, or lost its microphone, is let go: its thread is already closing what it opened.
        for at in over.into_iter().rev() {
            self.live.remove(at);
        }
        events
    }

    fn busy(&self) -> bool {
        !self.live.is_empty()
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
