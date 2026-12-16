//! What the system gives the engine, as two traits: a recognizer that is open (`Recognizer`) and what opens one (`Provider`). The real ones are Windows' (`system`), and a test puts its own in:
//! nothing in the order of a capture, the decisions or the port knows which it has.
//!
//! A recognizer lives and dies on the thread of its capture (it is not `Send`: a COM object belongs to the apartment that made it). What the system calls back from its own threads waits in a
//! queue that `poll` empties, so that no callback of the system ever runs engine logic.

use super::facts::{Facts, Way};
use super::trouble::Trouble;

/// What a recognizer tells, as it happens.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The microphone is open and the recognizer listens.
    Listening,
    /// The words of the phrase that is being said so far. They may change.
    Hypothesis(String),
    /// A phrase that is final: it does not change. `at` is where the recognizer puts it (a position or a time), where it says, so that the same phrase told twice is told once; two phrases
    /// that read alike but were said one after the other are two.
    Phrase { text: String, at: Option<u64> },
    /// How loud the microphone hears now, from 0 to 1.
    Level(f32),
    /// The recognizer has no more to say: it was asked to finish and has, or it ended by itself.
    Ended,
    /// The recognizer failed.
    Trouble(Trouble),
}

/// An event, with the capture that the recognizer that told it was opened for: what is stamped with another capture is let go.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamped {
    pub capture: u64,
    pub event: Event,
}

/// A recognizer that is open. Dropping it closes the microphone and gives back every handle of the system, on every path: finished, cancelled, failed or forgotten.
pub trait Recognizer {
    /// Moves what the recognizer has to tell since it was last asked into `out`, oldest first. Never waits.
    fn poll(&mut self, out: &mut Vec<Stamped>);
    /// Asks for its last words: the microphone closes, the recognizer says what it has, and `Ended` follows.
    fn finish(&mut self);
    /// Closes at once. What it would still say is no matter.
    fn abort(&mut self);
}

/// What opens a recognizer, and tells what can be opened.
pub trait Provider: Send + Sync {
    /// Whether the Privacy settings of Windows refuse desktop apps the microphone: a read of settings, with no device touched, cheap enough for the window's own thread.
    fn refusal(&self) -> Option<Trouble>;
    /// What this PC can do. It reads settings and lists recognizers, opens no microphone and asks nobody, and it may take a moment: from the thread of a capture, never the window's.
    fn facts(&self) -> Facts;
    /// Opens the microphone and the recognizer for `way`, for the capture stamped `capture`. From the thread of the capture, which keeps what comes back.
    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble>;
}
