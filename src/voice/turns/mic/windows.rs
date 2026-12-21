//! The microphone of a conversation on Windows: the port of `speech::windows` (`WindowsMic`), with what a conversation asks of it that the port leaves to its caller.
//!
//! - The microphone counts as open for the whole program while a capture is (`speech::hold_microphone`), so that dictation and the trial of Settings, which look before they open one, find it
//!   taken; and a conversation does not open one while one of them holds it.
//! - A permission that is taken away while a capture goes on is told as that (`MicEvent::Access(Err)`), which pauses the conversation with the way to allow it again in view, and not as a failure
//!   of the recognizer, which a person takes for something that another press mends.
//! - The person's yes to hearing online is passed to the port, which keeps it in memory for as long as it lives: it is the person's, given for this run, and written nowhere.
//! - A talk that is asked to stop keeps its microphone for a moment (`RELEASE_TAIL`, as the Mac's does), and its recognizer is asked for its last words when that is over: a person lets go of the
//!   key a moment before they have done, and a recognizer that is told to finish stops taking the sound at once, SAPI's and the online one alike.
//!
//! Windows asks nobody for the microphone of a desktop app (its Privacy settings are the answer, and `access` reads them), so a question about it is never asked here.

use super::{CaptureId, MicEvent, Microphone, RELEASE_TAIL};
use crate::speech::windows::{Consent, WindowsMic};
#[cfg(windows)]
use crate::speech::listening_for_dictation;
use crate::speech::{Access, Heard, MicHold, hold_microphone};
use std::time::Instant;

pub struct WindowsInput {
    mic: WindowsMic,
    /// The captures that are open, each with its claim on the microphone of the program.
    held: Vec<(CaptureId, MicHold)>,
    /// How many microphones of dictation and of the trial of Settings are open now: the program's own count, which a test swaps for the one that it wants.
    dictating: fn() -> usize,
    /// The talks that were asked to stop, each with the moment its recognizer is asked for its last words (`RELEASE_TAIL` after the ask), unless it is let go of before.
    stopping: Vec<(CaptureId, Instant)>,
    /// What time it is, for the tail of a talk: the program's own clock, or a test's.
    clock: fn() -> Instant,
}

impl WindowsInput {
    /// The microphone and recognizers of this PC's own Windows.
    #[cfg(windows)]
    pub fn system() -> WindowsInput {
        WindowsInput { mic: WindowsMic::system(), held: Vec::new(), dictating: listening_for_dictation, stopping: Vec::new(), clock: Instant::now }
    }

    /// The input over a port of a test, in a program where nothing dictates.
    #[cfg(test)]
    pub fn over(mic: WindowsMic) -> WindowsInput {
        WindowsInput { mic, held: Vec::new(), dictating: || 0, stopping: Vec::new(), clock: Instant::now }
    }

    /// The same, in a program where `count` microphones of dictation are open.
    #[cfg(test)]
    pub fn beside_dictation(mut self, count: fn() -> usize) -> WindowsInput {
        self.dictating = count;
        self
    }

    /// The same over a clock of a test's own, which time never goes by on but when the test says.
    #[cfg(test)]
    pub fn with_clock(mut self, clock: fn() -> Instant) -> WindowsInput {
        self.clock = clock;
        self
    }

    /// How many captures this input holds the microphone of the program for.
    #[cfg(test)]
    pub fn holds(&self) -> usize {
        self.held.len()
    }

    fn let_go(&mut self, id: CaptureId) {
        self.held.retain(|(held, _)| *held != id);
        self.stopping.retain(|(stopping, _)| *stopping != id);
    }
}

impl Microphone for WindowsInput {
    fn access(&self) -> Access {
        self.mic.access()
    }

    fn ask(&mut self) {
        self.mic.ask();
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        // Dictation and the trial of Settings hold the microphone of the program while they listen, and a second would be two things hearing the person at once.
        if (self.dictating)() > 0 {
            return Err(tr!("The microphone is in use for dictation or a test of the voice: end it first").to_string());
        }
        self.mic.open(id, language, on_device)?;
        self.held.push((id, hold_microphone()));
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        // Only a capture that is open has last words to give, and asking again does not move the moment.
        let open = self.held.iter().any(|(held, _)| *held == id);
        if open && !self.stopping.iter().any(|(stopping, _)| *stopping == id) {
            self.stopping.push((id, (self.clock)() + RELEASE_TAIL));
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        self.let_go(id);
        self.mic.cancel(id);
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        // A talk whose tail is over has its recognizer asked for its last words.
        let now = (self.clock)();
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.stopping).into_iter().partition(|(_, at)| now >= *at);
        self.stopping = waiting;
        for (id, _) in due {
            self.mic.stop(id);
        }
        let mut events = self.mic.poll();
        for event in &mut events {
            // A microphone that went from under a capture lets go of it as a last word does: the program's claim on the microphone does not outlive a capture that is over.
            if let MicEvent::Lost(id, _) = event {
                let id = *id;
                self.let_go(id);
                continue;
            }
            let MicEvent::Heard(id, heard) = event else { continue };
            if !matches!(heard, Heard::Said(_) | Heard::Failed(_)) {
                continue;
            }
            let id = *id;
            // A talk that was asked to stop and said its last words by itself before its tail was over has nothing left to be asked: the stop that waits is passed on now, so that a port that goes on
            // watching its microphone (`Told::Ended`) lets go of it, and does not keep it for the rest of its time.
            if matches!(heard, Heard::Said(_)) && self.stopping.iter().any(|(stopping, _)| *stopping == id) {
                self.mic.stop(id);
            }
            self.let_go(id);
            // A capture that ends because Windows no longer lets the program listen ends as that, and not as a recognizer that failed.
            if matches!(heard, Heard::Failed(_))
                && let Access::Refused(why) = self.mic.access()
            {
                *event = MicEvent::Access(Err(why));
            }
        }
        events
    }

    fn busy(&self) -> bool {
        self.mic.busy()
    }

    fn allow_online(&mut self, yes: bool) {
        self.mic.allow_online(yes.then(|| Consent::to(Consent::current())));
    }
}

#[cfg(test)]
mod tests;
