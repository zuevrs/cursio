//! What hears a kept sound again: the recognizer that runs on this computer, and only once it has been checked.
//!
//! The system's recognizer is never asked. It may send sound to a server, and the choice that keeps a failed talk's sound (`[voice] keep_failed`) is for a try on THIS computer. The recognizer here is
//! the optional one of `speech::local`: a program staged beside Cursio and a model that the person downloaded, each held to what was pinned. A build that has no such program has no way to hear the
//! sound again, and says so (`Local::verified`), so the sound is not kept for nothing.

use crate::speech::local::catalogue::{self, Held, Platform};
use crate::speech::local::engine::{Host, Setup};
use crate::speech::local::ready::Need;
use crate::speech::local::{
    says,
    store::{Standing, Store},
};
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

/// Whether `host` may be asked to hear a sound: the program and the model are the ones that were pinned, and the model is one that was held to its digest. A model that Cursio did not put in its place
/// (a person copied it) passes the quick look that the engine makes before every run, and the card in Settings says to check it first (`Need::Verify`): it is not read before that, here either.
fn check(host: &Host) -> Result<(), String> {
    host.check_program().and_then(|()| host.check_model()).map_err(|trouble| why(&trouble, ""))?;
    match host.setup().store.standing(&host.setup().model) {
        Standing::Unverified => Err(says::need(&Need::Verify, "").line),
        _ => Ok(()),
    }
}

impl Local for System {
    fn verified(&self) -> Result<(), String> {
        if pretend().is_some() {
            return Ok(());
        }
        let host = self.host()?;
        check(&host)
    }

    fn hear(&self, sound: &[i16], language: &str) -> Result<String, String> {
        if let Some(words) = pretend() {
            std::thread::sleep(Duration::from_millis(400));
            return Ok(words);
        }
        let host = self.host()?;
        // A talk in the system's language is of no language that the model could take by name: it is asked for the one that the system is set to, as the card in Settings reads it.
        let language = catalogue::asked_language(language, || crate::host::system_languages().into_iter().next());
        let ticket = host.begin();
        host.recognize(&ticket, sound, &language).map(|transcript| transcript.text).map_err(|trouble| why(&trouble, &language))
    }

    fn stop(&self) {
        if let Some(host) = self.host.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            // A capture that begins takes the place of the one before: the program that is running for it is ended, and its answer is not given.
            let _ = host.begin();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::cancel::Cancel;
    use crate::speech::local::fake_tests::{model_bytes, model_of};
    use crate::testkit::scratch::Scratch;

    /// A host over a model that stands on the disk as it is given, with no note that Cursio put it there. A program is named and never started: nothing here asks it for words.
    fn host_over(scratch: &Scratch, bytes: &[u8]) -> Host {
        let model = model_of(bytes);
        let store = Store::new(scratch.path().join("speech"));
        store.make_dir(&model).unwrap();
        std::fs::write(store.path(&model), bytes).unwrap();
        Host::new(Setup::standing_in(Path::new("/nonexistent/engine.sh"), model, store, scratch.path().join("work")))
    }

    #[test]
    fn a_model_that_was_copied_in_is_not_read_until_it_is_checked() {
        let scratch = Scratch::new("again-unverified");
        let host = host_over(&scratch, &model_bytes(3000));
        assert_eq!(host.setup().store.standing(&host.setup().model), Standing::Unverified);
        assert!(check(&host).is_err(), "the card says to check it first, so a second try is not given to it either");
        host.setup().store.adopt(&host.setup().model, 1_700_000_000, &mut |_| {}, &Cancel::new()).unwrap();
        assert_eq!(check(&host), Ok(()), "checked against its digest and noted, it is read");
    }

    #[test]
    fn a_model_that_is_gone_or_is_not_the_one_is_refused_as_before() {
        let scratch = Scratch::new("again-gone");
        let bytes = model_bytes(2000);
        let host = host_over(&scratch, &bytes);
        host.setup().store.adopt(&host.setup().model, 1, &mut |_| {}, &Cancel::new()).unwrap();
        assert_eq!(check(&host), Ok(()));
        std::fs::write(host.setup().store.path(&host.setup().model), model_bytes(1500)).unwrap();
        assert!(check(&host).is_err(), "a file of another size is not the model");
        std::fs::remove_file(host.setup().store.path(&host.setup().model)).unwrap();
        assert!(check(&host).is_err(), "and none is no model");
    }

    #[test]
    fn a_try_in_the_systems_language_asks_the_model_for_a_language_that_it_takes() {
        let model = model_of(&model_bytes(1000));
        assert!(!model.takes(""), "the language of a talk that the setting left to the system names none, and the model would say that it does not take it");
        for talk in ["", "  "] {
            let asked = catalogue::asked_language(talk, || Some("ru-RU".to_string()));
            assert!(model.takes(&asked), "{talk:?} -> {asked:?}");
        }
        assert!(!model.takes(&catalogue::asked_language("", || Some("ja-JP".to_string()))), "a system language that the model does not take is told as that language, and not as none");
    }
}
