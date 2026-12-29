//! What the system gives the engine, as traits: a recognizer that is open (`Recognizer`), what opens one (`Provider`), and the meter of the microphone that it listens to (`Gauge`). The real ones are
//! Windows' (`system`), and a test puts its own in: nothing in the order of a capture, the decisions or the port knows which it has.
//!
//! A recognizer lives and dies on the thread of its capture (it is not `Send`: a COM object belongs to the apartment that made it). What the system calls back from its own threads waits in a
//! queue that `poll` empties, so that no callback of the system ever runs engine logic.

pub mod pcm;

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

/// What one look at the meter of the microphone says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    /// The loudest that it heard since it was last looked at, from 0 to 1.
    Level(f32),
    /// Windows says that the endpoint is gone (`AUDCLNT_E_DEVICE_INVALIDATED`): unplugged, turned off, or no longer what the capture listens to. It is the one thing that a meter says of the microphone itself.
    Lost,
    /// No reading, and nothing known of why. A level is a help to the person, and a look that gives none is never taken for a microphone that is gone.
    Unread,
}

impl Reading {
    /// What Windows answered to a look at the meter: the level, or the code (`HRESULT`) that it failed with. Only the code that says that the endpoint was invalidated is a loss; any other failure is a
    /// look that gave nothing.
    pub fn of(answer: Result<f32, i32>) -> Reading {
        match answer {
            Ok(level) => Reading::Level(level.clamp(0.0, 1.0)),
            Err(code) if Trouble::from_code(code, "") == Trouble::DeviceLost => Reading::Lost,
            Err(_) => Reading::Unread,
        }
    }
}

/// The meter of the microphone that a recognizer listens to.
pub trait Gauge {
    /// Looks at the meter. Never waits.
    fn read(&self) -> Reading;
}

/// What a recognizer tells of the meter of its microphone at one look, if anything: the level, or, once, that the microphone is gone. That is the same `Trouble::DeviceLost` that the stream of the recognizer
/// gives, and the capture takes whichever comes first as the loss and lets the other go. A recognizer with no meter (`None`: the default input has none, or it could not be had) tells nothing of it, and
/// neither does one whose meter cannot be read: that is no word on the microphone, and no loss. A meter that said that its microphone is gone is let go of with it.
pub fn look<G: Gauge>(meter: &mut Option<G>) -> Option<Event> {
    match meter.as_ref()?.read() {
        Reading::Level(level) => Some(Event::Level(level.sqrt())),
        Reading::Lost => {
            *meter = None;
            Some(Event::Trouble(Trouble::DeviceLost))
        }
        Reading::Unread => None,
    }
}

/// A recognizer that is open. Dropping it closes the microphone and gives back every handle of the system, on every path: finished, cancelled, failed or forgotten.
pub trait Recognizer {
    /// Moves what the recognizer has to tell since it was last asked into `out`, oldest first. Never waits.
    fn poll(&mut self, out: &mut Vec<Stamped>);
    /// Asks for its last words: the microphone closes, the recognizer says what it has, and `Ended` follows.
    fn finish(&mut self);
    /// Closes at once. What it would still say is no matter.
    fn abort(&mut self);
    /// The recognizer ended by itself, with words said and nothing asked of it, and the key of the talk may still be down. Its input and its recognition are closed here, and what is handed on is
    /// the meter of the microphone and nothing else, so that a microphone that goes before the talk is let go of is still seen: the meter takes no sound and opens no stream, and it is the one
    /// that this recognizer already held, so that nothing is asked of the PC for it. None where there is no meter (or it could not be had): there is then nothing to watch, and the talk is over.
    fn into_watch(self: Box<Self>) -> Option<Box<dyn Gauge>> {
        None
    }
}

/// What opens a recognizer, and tells what can be opened.
pub trait Provider: Send + Sync {
    /// Native local recognition consumes the same bound PCM as a playback watch.
    fn native_input(&self) -> bool { false }
    /// Whether the Privacy settings of Windows refuse desktop apps the microphone: a read of settings, with no device touched, cheap enough for the window's own thread.
    fn refusal(&self) -> Option<Trouble>;
    /// What this PC can do. It reads settings and lists recognizers, opens no microphone and asks nobody, and it may take a moment: from the thread of a capture, never the window's.
    fn facts(&self) -> Facts;
    /// Pump the same input until it closes. No recognizer runs during a watch.
    fn record(&self, _pcm: std::sync::Arc<pcm::Pcm>) -> Result<(), Trouble> {
        Err(Trouble::Unavailable)
    }
    /// A recognizer that cannot consume PCM must never substitute another input.
    fn open_pcm(&self, _capture: u64, _way: &Way, _pcm: std::sync::Arc<pcm::Pcm>) -> Result<Box<dyn Recognizer>, Trouble> {
        Err(Trouble::Unavailable)
    }
    /// WinRT cannot consume PCM. It may open only if its implicit default
    /// still matches the input pinned when the person started this capture.
    fn open_online(&self, _capture: u64, _way: &Way, _pending: &pcm::Pcm) -> Result<Box<dyn Recognizer>, Trouble> {
        Err(Trouble::Unavailable)
    }
    /// Opens the microphone and the recognizer for `way`, for the capture stamped `capture`. From the thread of the capture, which keeps what comes back.
    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble>;
}
