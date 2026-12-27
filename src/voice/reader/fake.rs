//! A voice for the tests of a reading: it says nothing, remembers what it was given, and ends a speech only when the test says so, so that the order of a
//! reading, a pause, a replacement and a late word from the system are all made to happen by the test and never by a clock.

use crate::voice::turns::{NoVoice, Speaker, SpeechId, Spoke};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Log {
    /// Every `speak` that was accepted, in order: the number, the text and the language that came with it.
    given: Vec<(SpeechId, String, String)>,
    narrators: Vec<String>,
    live: Option<SpeechId>,
    ended: Vec<(SpeechId, Spoke)>,
    stopped: Vec<SpeechId>,
    /// Languages (as the first letters of their tags) that no installed voice speaks.
    lacking: Vec<String>,
    unavailable: bool,
    prepared: u32,
    #[cfg(target_os = "macos")]
    model: String,
}

/// The test's handle on a `Fake`: the voice goes to the reading, and this stays with the test.
#[derive(Clone, Default)]
pub(crate) struct Script(Rc<RefCell<Log>>);

pub(crate) struct Fake(Script);

impl Script {
    #[cfg(target_os = "macos")]
    pub(crate) fn model(&self) -> String {
        self.0.borrow().model.clone()
    }

    pub(crate) fn voice(&self) -> Fake {
        Fake(self.clone())
    }

    /// The texts that were said, in order.
    pub(crate) fn said(&self) -> Vec<String> {
        self.0.borrow().given.iter().map(|(_, text, _)| text.clone()).collect()
    }

    /// The language that came with each text, in order.
    pub(crate) fn languages(&self) -> Vec<String> {
        self.0.borrow().given.iter().map(|(_, _, language)| language.clone()).collect()
    }

    pub(crate) fn narrators(&self) -> Vec<String> {
        self.0.borrow().narrators.clone()
    }

    pub(crate) fn given(&self) -> Vec<(SpeechId, String, String)> {
        self.0.borrow().given.clone()
    }

    pub(crate) fn live(&self) -> Option<SpeechId> {
        self.0.borrow().live
    }

    pub(crate) fn stopped(&self) -> Vec<SpeechId> {
        self.0.borrow().stopped.clone()
    }

    pub(crate) fn prepared(&self) -> u32 {
        self.0.borrow().prepared
    }

    /// The speech that is being said ends, to its end.
    pub(crate) fn finish(&self) {
        let mut log = self.0.borrow_mut();
        if let Some(id) = log.live.take() {
            log.ended.push((id, Spoke::Finished));
        }
    }

    /// The system tells, late, that `id` ended: it may be one that was stopped, and nothing is live for it.
    pub(crate) fn tell_late(&self, id: SpeechId, how: Spoke) {
        self.0.borrow_mut().ended.push((id, how));
    }

    /// Something other than the reading ends what is being said.
    pub(crate) fn cut_from_outside(&self) {
        let mut log = self.0.borrow_mut();
        if let Some(id) = log.live.take() {
            log.ended.push((id, Spoke::Cut));
        }
    }

    /// No voice that is installed speaks the language that begins with `tag`.
    pub(crate) fn lacks(&self, tag: &str) {
        self.0.borrow_mut().lacking.push(tag.to_string());
    }

    pub(crate) fn has_no_voice(&self) {
        self.0.borrow_mut().unavailable = true;
    }
}

impl Speaker for Fake {
    #[cfg(target_os = "macos")]
    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        self.0.0.borrow_mut().model = config.piper_model.clone();
    }

    fn prepare(&mut self) {
        self.0.0.borrow_mut().prepared += 1;
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        let mut log = self.0.0.borrow_mut();
        if log.unavailable {
            return Err(NoVoice::Unavailable);
        }
        // The voice follows the text: a text in Cyrillic is Russian whatever the hint says, which is all that these tests need of it.
        let tag = if text.chars().any(|c| ('\u{400}'..='\u{4FF}').contains(&c)) { "ru" } else { language.get(..2).unwrap_or("en") };
        if log.lacking.iter().any(|lacking| tag.starts_with(lacking.as_str())) {
            return Err(NoVoice::Language(tag.to_string()));
        }
        if let Some(old) = log.live.take() {
            log.ended.push((old, Spoke::Cut));
        }
        log.narrators.push(crate::voice::turns::preferences().voice);
        log.given.push((id, text.to_string(), language.to_string()));
        log.live = Some(id);
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        let mut log = self.0.0.borrow_mut();
        if log.live == Some(id) {
            log.live = None;
            log.stopped.push(id);
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        std::mem::take(&mut self.0.0.borrow_mut().ended)
    }

    fn busy(&self) -> bool {
        let log = self.0.0.borrow();
        log.live.is_some() || !log.ended.is_empty()
    }
}
