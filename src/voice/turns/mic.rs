//! The system's own microphone and recognizer behind `Microphone`: the very ones that ordinary dictation uses, through the same `Senses`, with the
//! system's own permission flow. Nothing is sent anywhere that dictation would not send it: recognition is on this Mac where `on_device` is asked
//! for and the language is installed for it, and otherwise it is Apple's, as it is for dictation.

use super::ids::CaptureId;
use super::ports::{MicEvent, Microphone};
use crate::speech::{Access, Ear, Heard, Settings};
use crate::voice::Senses;
use futures::channel::mpsc::{TryRecvError, UnboundedReceiver, unbounded};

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
            #[cfg(target_os = "macos")]
            language: language.to_string(),
            #[cfg(target_os = "macos")]
            on_device,
        };
        #[cfg(not(target_os = "macos"))]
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
