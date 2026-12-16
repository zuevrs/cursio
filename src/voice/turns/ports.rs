//! The two devices of a conversation, as traits, so that a test puts its own in and a build that has no voice puts none.
//!
//! Nothing here blocks: a device is asked to do something and says what happened when it is asked (`poll`), from the thread that drives the
//! conversation. What the system calls back from its own threads waits in a queue until then, so that no callback of a device ever runs
//! conversation logic or touches the window.

use super::ids::{CaptureId, SpeechId};
use super::state::{NoVoice, Spoke};
use crate::speech::{Access, Heard};

/// What the microphone's side has to tell.
#[derive(Clone, Debug, PartialEq)]
pub enum MicEvent {
    /// What the recognizer of a capture heard or said. A `Heard::Failed` with no words says that it ended without saying why.
    Heard(CaptureId, Heard),
    /// The system's answer to the question that `ask` raised.
    Access(Result<(), String>),
}

/// The microphone and the recognizer that listens to it: the system's own, the one that ordinary dictation uses.
pub trait Microphone {
    /// Whether the system lets Cursio listen.
    fn access(&self) -> Access;
    /// Asks the system, which shows its own question; the answer comes with `poll`.
    fn ask(&mut self);
    /// Opens the microphone for a capture, listening in `language` (empty: the system's), on this Mac where it can be.
    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String>;
    /// Closes the microphone and has the recognizer give its last words.
    fn stop(&mut self, id: CaptureId);
    /// Closes the microphone and drops what was heard. A capture that is not open is no matter.
    fn cancel(&mut self, id: CaptureId);
    /// What happened since it was last asked, oldest first.
    fn poll(&mut self) -> Vec<MicEvent>;
    /// Something is open or asked, and `poll` has to be called while it is.
    fn busy(&self) -> bool;
}

/// What says a reply aloud.
pub trait Speaker {
    /// A conversation begins: what the voice has to set up before its first reply is set up now, off the way of that reply.
    fn prepare(&mut self) {}
    /// Begins to say `text`. `language` is the person's own language as a tie-breaker for a text that does not show its own; the voice follows the
    /// text. Fails where there is no voice that could say it, and then nothing is said.
    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice>;
    /// Stops what is said, at once. What is not said is no matter.
    fn stop(&mut self, id: SpeechId);
    /// What ended since it was last asked, oldest first.
    fn poll(&mut self) -> Vec<(SpeechId, Spoke)>;
    fn busy(&self) -> bool;
}

/// A speaker for a build, or a Mac, that has none: it says nothing, and says why.
pub struct Mute;

impl Speaker for Mute {
    fn speak(&mut self, _: SpeechId, _: &str, _: &str) -> Result<(), NoVoice> {
        Err(NoVoice::Unavailable)
    }

    fn stop(&mut self, _: SpeechId) {}

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        Vec::new()
    }

    fn busy(&self) -> bool {
        false
    }
}
