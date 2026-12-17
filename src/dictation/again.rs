//! What hears a kept sound again: the recognizer that runs on this computer, and only once it has been checked.
//!
//! The system's recognizer is never asked. It may send sound to a server, and the choice that keeps a failed talk's sound (`[voice] keep_failed`) is for a try on THIS computer. The recognizer here is
//! the optional one of `speech::local`: a program staged beside Cursio and a model that the person downloaded, each held to what was pinned. A build that has no such program has no way to hear the
//! sound again, and says so (`Local::verified`), so the sound is not kept for nothing.

use crate::speech::local::catalogue::{Held, Platform};
use crate::speech::local::engine::{Host, Setup};
use crate::speech::local::ready::Need;
use crate::speech::local::{says, store::Store};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What the tests say of the recognizer on this computer, with `CURSIO_VOICE_LOCAL_SAY`: a recognizer that is there, checked, and hears these words after a moment. Only a scripted window has it.
fn pretend() -> Option<String> {
    std::env::var("CURSIO_VOICE_LOCAL_SAY").ok()
}

/// The recognizer a retry may use. It is asked from a thread of its own (`hear` waits for the answer), and can be asked to stop from the window's.
pub trait Local: Send + Sync {
    /// Whether it can be used now: the program and the model are the ones that were pinned. `Err` is what the strip says of why it cannot.
    fn verified(&self) -> Result<(), String>;
    /// Hears `sound` again, in `language`. `Err` is why it could not, in words for the person.
    fn hear(&self, sound: &[i16], language: &str) -> Result<String, String>;
    /// Ends a `hear` that is going on, within a few milliseconds: its answer, if one is on the way, is thrown away.
    fn stop(&self);
}

/// The recognizer of this app: built the first time it is asked for, and held for as long as the app runs, so that the program is checked once.
#[derive(Default)]
pub struct System {
    host: Mutex<Option<Arc<Host>>>,
}

impl System {
    fn host(&self) -> Result<Arc<Host>, String> {
        let mut held = self.host.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(host) = held.as_ref() {
            return Ok(host.clone());
        }
        let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
        let data = crate::config::data_dir();
        let setup = exe_dir
            .and_then(|dir| Setup::staged(Platform::this(), &dir, Store::new(data.join("speech")), data.join("speech_work")))
            .ok_or_else(|| says::need(&Need::NotOffered(Held::NotStaged), "").line)?;
        let host = Arc::new(Host::new(setup));
        *held = Some(host.clone());
        Ok(host)
    }
}

/// The words for a failure of the engine, or for a stop that nobody is waiting for.
fn why(trouble: &crate::speech::local::engine::Trouble, language: &str) -> String {
    let language = if language.is_empty() { tr!("the system's language") } else { language };
    says::trouble(trouble, language).map_or_else(|| tr!("It was stopped").to_string(), |said| said.line)
}

impl Local for System {
    fn verified(&self) -> Result<(), String> {
        if pretend().is_some() {
            return Ok(());
        }
        let host = self.host()?;
        host.check_program().and_then(|()| host.check_model()).map_err(|trouble| why(&trouble, ""))
    }

    fn hear(&self, sound: &[i16], language: &str) -> Result<String, String> {
        if let Some(words) = pretend() {
            std::thread::sleep(Duration::from_millis(400));
            return Ok(words);
        }
        let host = self.host()?;
        let ticket = host.begin();
        host.recognize(&ticket, sound, language).map(|transcript| transcript.text).map_err(|trouble| why(&trouble, language))
    }

    fn stop(&self) {
        if let Some(host) = self.host.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            // A capture that begins takes the place of the one before: the program that is running for it is ended, and its answer is not given.
            let _ = host.begin();
        }
    }
}
