//! The microphone of a conversation on Windows: the port of `speech::windows` (`WindowsMic`), with what a conversation asks of it that the port leaves to its caller.
//!
//! - The microphone counts as open for the whole program while a capture is (`speech::hold_microphone`), so that dictation and the trial of Settings, which look before they open one, find it
//!   taken; and a conversation does not open one while one of them holds it.
//! - A permission that is taken away while a capture goes on is told as that (`MicEvent::Access(Err)`), which pauses the conversation with the way to allow it again in view, and not as a failure
//!   of the recognizer, which a person takes for something that another press mends.
//! - The person's yes to hearing online is passed to the port, which keeps it in memory for as long as it lives: it is the person's, given for this run, and written nowhere.
//! - A talk that is asked to stop is passed on to the port at once. The port keeps its microphone open for the tail of the talk before its recognizer is asked for its last words (`Limits::tail`, as the
//!   Mac's does), and for no tail when the talk has stood still: a person lets go of the key a moment before they have done, and a recognizer that is told to finish stops taking the sound at once,
//!   SAPI's and the online one alike. The tail is the port's alone, which has the levels that it is read from, so that a talk is not kept open for it twice.
//!
//! Windows asks nobody for the microphone of a desktop app (its Privacy settings are the answer, and `access` reads them), so a question about it is never asked here.

use super::{CaptureId, MicEvent, Microphone};
use crate::speech::windows::{Consent, WindowsMic};
#[cfg(windows)]
use crate::speech::listening_for_dictation;
use crate::speech::{Access, Heard, MicHold, hold_microphone};

pub struct WindowsInput {
    mic: WindowsMic,
    /// The captures that are open, each with its claim on the microphone of the program.
    held: Vec<(CaptureId, MicHold)>,
    /// How many microphones of dictation and of the trial of Settings are open now: the program's own count, which a test swaps for the one that it wants.
    dictating: fn() -> usize,
}

impl WindowsInput {
    /// The microphone and recognizers of this PC's own Windows.
    #[cfg(windows)]
    pub fn system() -> WindowsInput {
        WindowsInput { mic: WindowsMic::system(), held: Vec::new(), dictating: listening_for_dictation }
    }

    /// The input over a port of a test, in a program where nothing dictates.
    #[cfg(test)]
    pub fn over(mic: WindowsMic) -> WindowsInput {
        WindowsInput { mic, held: Vec::new(), dictating: || 0 }
    }

    /// The same, in a program where `count` microphones of dictation are open.
    #[cfg(test)]
    pub fn beside_dictation(mut self, count: fn() -> usize) -> WindowsInput {
        self.dictating = count;
        self
    }

    /// How many captures this input holds the microphone of the program for.
    #[cfg(test)]
    pub fn holds(&self) -> usize {
        self.held.len()
    }

    fn let_go(&mut self, id: CaptureId) {
        self.held.retain(|(held, _)| *held != id);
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
        // Only a capture that is open has last words to give. The port keeps its microphone for the tail of the talk, and asking again does not move the moment.
        if self.held.iter().any(|(held, _)| *held == id) {
            self.mic.stop(id);
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        self.let_go(id);
        self.mic.cancel(id);
    }

    fn poll(&mut self) -> Vec<MicEvent> {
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
