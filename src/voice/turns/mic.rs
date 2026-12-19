//! The system's own microphone and recognizer behind `Microphone`: on a Mac the very ones that ordinary dictation uses, through the same `Senses`, with the
//! system's own permission flow. Nothing is sent anywhere that dictation would not send it: recognition is on this Mac where `on_device` is asked
//! for and the language is installed for it, and otherwise it is Apple's, as it is for dictation.
//!
//! A microphone is opened only when a capture asks for it, and is let go of with the capture: when it said its last, when it was cancelled, and when the system took the microphone away from
//! under it (`MicEvent::Lost`, told once). Nothing here opens one again by itself: after a loss it is the person's next press, or resume, that does.
//!
//! On Windows the microphone of a conversation is the port of `speech::windows` (`WindowsMic`), with the few things that a conversation asks of it that the port leaves to its caller
//! (`WindowsInput`): the microphone counts as open for the whole program while a capture is, so that nothing else of it opens a second; a permission that is taken away while a capture
//! goes on is told as what it is, a loss of leave, and not as a failure of the recognizer; and the person's yes to hearing online is passed on. What Windows asks of nobody (a question
//! about the microphone) is not asked here.

use super::ids::CaptureId;
use super::ports::{MicEvent, Microphone};
use crate::speech::{Access, Ear, Eye, Heard, Settings, Watch};
use crate::voice::Senses;
use futures::channel::mpsc::{TryRecvError, UnboundedReceiver, unbounded};
use std::time::{Duration, Instant};

/// The microphone and recognizers of Windows, with the few things that a conversation asks of them (all of it but the calls of the system is built for the tests of every platform).
#[cfg(any(windows, test))]
mod windows;
#[cfg(any(windows, test))]
pub use windows::WindowsInput;

/// The microphone of conversations on this system: the Windows port where this is Windows, and the system's own dictation (`SenseMic`) everywhere else. A window that is drawn for a test or a
/// scripted run touches no device of the system and has the stand-in of dictation, as it always had.
pub fn system() -> Box<dyn Microphone> {
    #[cfg(windows)]
    if !cfg!(feature = "offscreen") {
        return Box::new(WindowsInput::system());
    }
    Box::new(SenseMic::system())
}

/// How long the microphone of a talk stays open after it was asked to stop, so that the end of the last word is not cut off with it: a person lets go of the key a moment before they have done.
/// The recognizer is asked for its last words when this is over, and the sound of the time between is part of what it recognizes.
const RELEASE_TAIL: Duration = Duration::from_millis(250);

pub struct SenseMic {
    senses: Senses,
    open: Vec<Open>,
    /// How the microphone is opened for its level alone, where this system has a way (`can_watch`): none says that it cannot be.
    watch: Option<Watch>,
    /// The microphones that are open for their level alone, with no recognizer behind them.
    eyes: Vec<Watched>,
    /// The system's question is on the screen, and its answer is waited for.
    asking: Option<UnboundedReceiver<Heard>>,
    /// What time it is, for the tail of a talk: the program's own clock, or a test's.
    clock: fn() -> Instant,
}

/// A microphone that is open for its level alone, for the capture `id`: what it hears is levels, which come out of `poll` as they are given.
struct Watched {
    id: CaptureId,
    eye: Box<dyn Eye>,
    heard: UnboundedReceiver<Heard>,
}

struct Open {
    id: CaptureId,
    ear: Box<dyn Ear>,
    heard: UnboundedReceiver<Heard>,
    /// The talk was asked to stop: when its recognizer is asked for its last words, unless it was let go of before.
    stop_at: Option<Instant>,
    /// The recognizer was asked for its last words, once: it is not asked again.
    stopped: bool,
}

impl SenseMic {
    pub fn new(senses: Senses) -> SenseMic {
        SenseMic { senses, open: Vec::new(), watch: None, eyes: Vec::new(), asking: None, clock: Instant::now }
    }

    /// The same, whose microphone can be opened for its level alone with `watch`, and handed to the recognizer when a person is found in it. Nothing is opened until a conversation asks.
    #[cfg(any(target_os = "macos", test))]
    pub fn watching(self, watch: Watch) -> SenseMic {
        SenseMic { watch: Some(watch), ..self }
    }

    /// The same over a clock of a test's own, which time never goes by on but when the test says.
    #[cfg(test)]
    pub fn with_clock(senses: Senses, clock: fn() -> Instant) -> SenseMic {
        SenseMic { clock, ..SenseMic::new(senses) }
    }

    pub fn system() -> SenseMic {
        let mic = SenseMic::new(Senses::system());
        // Only the Mac has a way to open the microphone for its level alone, and to make the talk of it. Cutting in stays off until it was tried on real equipment (`barge::PROVEN`).
        #[cfg(target_os = "macos")]
        let mic = mic.watching(crate::speech::watch);
        mic
    }
}

impl Microphone for SenseMic {
    fn access(&self) -> Access {
        (self.senses.access)()
    }

    fn ask(&mut self) {
        if self.asking.is_some() {
            return;
        }
        let (sink, answer) = unbounded();
        (self.senses.ask)(sink);
        self.asking = Some(answer);
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        let (sink, heard) = unbounded();
        let ear = (self.senses.listen)(&settings(language, on_device), sink)?;
        self.open.push(Open { id, ear, heard, stop_at: None, stopped: false });
        Ok(())
    }

    fn can_watch(&self) -> bool {
        self.watch.is_some()
    }

    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        let Some(opener) = self.watch else { return Err(String::new()) };
        if self.eyes.iter().any(|seen| seen.id == id) {
            return Ok(());
        }
        // One watch at a time: a second microphone is never opened beside it.
        if !self.eyes.is_empty() {
            return Err(String::new());
        }
        let (sink, heard) = unbounded();
        let eye = opener(sink)?;
        self.eyes.push(Watched { id, eye, heard });
        Ok(())
    }

    fn unwatch(&mut self, id: CaptureId) {
        if let Some(at) = self.eyes.iter().position(|seen| seen.id == id) {
            // Whatever it says after this has nowhere to go: its receiver is dropped with it.
            self.eyes.remove(at).eye.cancel();
        }
    }

    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, language: &str, on_device: bool) -> Result<(), String> {
        let Some(at) = self.eyes.iter().position(|seen| seen.id == watch) else { return Err(String::new()) };
        // The microphone passes from the watch to the talk: what the watch heard that was not read is let go of with its receiver.
        let Watched { eye, .. } = self.eyes.remove(at);
        let (sink, heard) = unbounded();
        let ear = eye.adopt(preroll, &settings(language, on_device), sink)?;
        self.open.push(Open { id, ear, heard, stop_at: None, stopped: false });
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        let due = (self.clock)() + RELEASE_TAIL;
        if let Some(open) = self.open.iter_mut().find(|open| open.id == id && !open.stopped) {
            open.stop_at.get_or_insert(due);
        }
    }

    fn cancel(&mut self, id: CaptureId) {
        // Whatever the recognizer says after this has nowhere to go: its receiver is dropped with the capture.
        if let Some(at) = self.open.iter().position(|open| open.id == id) {
            let open = self.open.remove(at);
            open.ear.cancel();
        }
    }

    fn poll(&mut self) -> Vec<MicEvent> {
        let mut events = Vec::new();
        // A talk whose tail is over has its recognizer asked for its last words.
        let now = (self.clock)();
        for open in &mut self.open {
            if open.stop_at.is_some_and(|at| now >= at) {
                open.stop_at = None;
                open.stopped = true;
                open.ear.stop();
            }
        }
        if let Some(asking) = &mut self.asking {
            let mut answered = false;
            while let Ok(heard) = asking.try_recv() {
                if let Heard::Access(answer) = heard {
                    events.push(MicEvent::Access(answer));
                    answered = true;
                }
            }
            if answered {
                self.asking = None;
            }
        }
        let mut over = Vec::new();
        for (at, open) in self.open.iter_mut().enumerate() {
            let ended = over.len();
            loop {
                match open.heard.try_recv() {
                    Ok(Heard::Access(answer)) => events.push(MicEvent::Access(answer)),
                    Ok(heard) => {
                        let last = matches!(heard, Heard::Said(_) | Heard::Failed(_));
                        events.push(MicEvent::Heard(open.id, heard));
                        if last {
                            over.push(at);
                            break;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Closed) => {
                        events.push(MicEvent::Heard(open.id, Heard::Failed(String::new())));
                        over.push(at);
                        break;
                    }
                }
            }
            // What the recognizer said before the microphone went is told first. A capture that is still listening and whose microphone went is told so, once, and let go of at once: it is not a
            // failure of the recognizer and not a quiet room, and nothing is opened in its place. One that was asked to stop is not asked: its last words are those of the sound that it had taken.
            if over.len() == ended
                && open.stop_at.is_none()
                && !open.stopped
                && let Some(why) = open.ear.lost()
            {
                events.push(MicEvent::Lost(open.id, why));
                open.ear.cancel();
                over.push(at);
            }
        }
        // A capture that has said its last, or lost its microphone, is let go: its microphone closes with it.
        for at in over.into_iter().rev() {
            self.open.remove(at);
        }
        // A microphone that is open for its level alone says how loud it is, and nothing else. When the system took it away it says so once and is let go of: nothing is opened in its place.
        let mut gone = Vec::new();
        for (at, seen) in self.eyes.iter_mut().enumerate() {
            let mut ended = None;
            loop {
                match seen.heard.try_recv() {
                    Ok(Heard::Level(level)) => events.push(MicEvent::Heard(seen.id, Heard::Level(level))),
                    Ok(Heard::Failed(why)) => {
                        ended = Some(MicEvent::Heard(seen.id, Heard::Failed(why)));
                        break;
                    }
                    // A watch has no recognizer: what else comes with its number is not something that it heard.
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Closed) => {
                        ended = Some(MicEvent::Heard(seen.id, Heard::Failed(String::new())));
                        break;
                    }
                }
            }
            if ended.is_none()
                && let Some(why) = seen.eye.lost()
            {
                ended = Some(MicEvent::Lost(seen.id, why));
            }
            if let Some(event) = ended {
                events.push(event);
                seen.eye.cancel();
                gone.push(at);
            }
        }
        for at in gone.into_iter().rev() {
            self.eyes.remove(at);
        }
        events
    }

    fn busy(&self) -> bool {
        !self.open.is_empty() || !self.eyes.is_empty() || self.asking.is_some()
    }
}

/// What a talk listens by: a conversation keeps no sound (that is for a dictation that failed).
fn settings(language: &str, on_device: bool) -> Settings {
    #[cfg(not(any(target_os = "macos", windows, test)))]
    let _ = (language, on_device);
    Settings {
        #[cfg(any(target_os = "macos", windows, test))]
        language: language.to_string(),
        #[cfg(any(target_os = "macos", windows, test))]
        on_device,
        keep: None,
    }
}
