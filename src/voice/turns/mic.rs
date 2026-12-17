//! The system's own microphone and recognizer behind `Microphone`: on a Mac the very ones that ordinary dictation uses, through the same `Senses`, with the
//! system's own permission flow. Nothing is sent anywhere that dictation would not send it: recognition is on this Mac where `on_device` is asked
//! for and the language is installed for it, and otherwise it is Apple's, as it is for dictation.
//!
//! On Windows the microphone of a conversation is the port of `speech::windows` (`WindowsMic`), with the few things that a conversation asks of it that the port leaves to its caller
//! (`WindowsInput`): the microphone counts as open for the whole program while a capture is, so that nothing else of it opens a second; a permission that is taken away while a capture
//! goes on is told as what it is, a loss of leave, and not as a failure of the recognizer; and the person's yes to hearing online is passed on. What Windows asks of nobody (a question
//! about the microphone) is not asked here.

use super::ids::CaptureId;
use super::ports::{MicEvent, Microphone};
use crate::speech::{Access, Ear, Heard, Settings};
use crate::voice::Senses;
use futures::channel::mpsc::{TryRecvError, UnboundedReceiver, unbounded};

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

pub struct SenseMic {
    senses: Senses,
    open: Vec<Open>,
    /// The system's question is on the screen, and its answer is waited for.
    asking: Option<UnboundedReceiver<Heard>>,
}

struct Open {
    id: CaptureId,
    ear: Box<dyn Ear>,
    heard: UnboundedReceiver<Heard>,
}

impl SenseMic {
    pub fn new(senses: Senses) -> SenseMic {
        SenseMic { senses, open: Vec::new(), asking: None }
    }

    pub fn system() -> SenseMic {
        SenseMic::new(Senses::system())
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
        let settings = Settings {
            #[cfg(any(target_os = "macos", windows, test))]
            language: language.to_string(),
            #[cfg(any(target_os = "macos", windows, test))]
            on_device,
            // A conversation keeps no sound: that is for a dictation that failed.
            keep: None,
        };
        #[cfg(not(any(target_os = "macos", windows, test)))]
        let _ = (language, on_device);
        let (sink, heard) = unbounded();
        let ear = (self.senses.listen)(&settings, sink)?;
        self.open.push(Open { id, ear, heard });
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) {
        if let Some(open) = self.open.iter().find(|open| open.id == id) {
            open.ear.stop();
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
        }
        // A capture that has said its last is let go: its microphone closes with it.
        for at in over.into_iter().rev() {
            self.open.remove(at);
        }
        events
    }

    fn busy(&self) -> bool {
        !self.open.is_empty() || self.asking.is_some()
    }
}
