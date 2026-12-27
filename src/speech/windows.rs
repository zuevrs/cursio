//! The microphone and the speech recognition of Windows, for a spoken conversation with an agent.
//!
//! It sits behind the input port that the conversation already has (`voice::turns::Microphone`), as the Mac's `SenseMic` does, and shares nothing with the voice that reads a reply aloud:
//! `WindowsMic` is one half of a conversation, and the build puts it in only where the other half is in too.
//!
//! What is here, in the order of a capture:
//! - `facts`: what a PC can do (`Facts`: the recognizers that run on it, Windows' online dictation, the microphone) and what the person allowed (`Policy`, `Consent`), and the one way
//!   that follows from the two, or exactly what is missing (`decide`). The rules are written at the top of that file and are the point of the module.
//! - `provider` and `capture`: the system as two traits, and one capture in order: partial and final words, one last word, time limits, and callbacks that come late or twice.
//! - `worker` and `port`: the thread of a capture, and the port that the window talks to. No call of the window's thread waits.
//! - `trouble`: the failures of the microphone and the recognizer, each worded as what the person can do about it.
//! - `system` (Windows only): the real provider. Free speech with no network is the desktop recognizers that Windows lists through SAPI (`sapi`); online dictation is the system's
//!   `SpeechRecognizer` (`online`); the level of the microphone is read from its endpoint (`meter`); the Privacy settings are read from the registry (`settings`).
//!
//! What this does not do, on purpose: it does not type or press a key in any other app, put anything on the clipboard, match what is heard to a list of commands and call that dictation, open the
//! microphone before the way is decided, send the voice anywhere the person did not allow, or keep audio, words or device names after a capture. It downloads nothing: where this PC has no
//! recognizer for a language that takes free speech with no network, that is the missing capability that is reported, and a local engine is what is to be integrated for it.

mod capture;
mod facts;
#[cfg(windows)]
mod meter;
#[cfg(windows)]
mod online;
pub(crate) mod playback;
mod port;
mod provider;
#[cfg(windows)]
mod sapi;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod system;
mod tag;
mod trial;
mod trouble;
mod worker;

#[cfg(test)]
pub(crate) mod tests;

pub use capture::Limits;
pub use facts::{Consent, Facts, Mic, Missing, Next, Offline, Online, Policy, Takes, Way, decide, notice};
pub use port::WindowsMic;
pub use provider::{Event, Gauge, Provider, Reading, Recognizer, Stamped, look};
pub use tag::Tag;
pub use trial::Trial;
pub use trouble::{Slow, Trouble};

/// This PC's own Windows as the provider that a window asks: the Settings page reads the PC through it and opens the microphone of its test the way that a conversation's captures are opened.
#[cfg(windows)]
pub fn system_provider() -> std::sync::Arc<dyn Provider> {
    std::sync::Arc::new(system::System)
}
