//! One voice for the whole process, and who has it.
//!
//! The computer says one thing at a time, and a person can start a reading in any Thread of any window while another is going on, or begin a spoken
//! conversation over one. Everything that speaks goes through here: a reading asks for the voice (`Floor::claim`) and holds it until it lets go; a new reading
//! takes it from the one that has it, which is silenced at once and finds out at its next beat (`holds`); and a conversation that is on has it for as long as it
//! goes (`call_begins`, `call_ends`), so a reading is refused while one is on and one that was going is silenced when one begins. The voice itself is made
//! when it is first needed, by `output`, and dropped with the process.
//!
//! The windows of a program are drawn on one thread, so the floor is that thread's: it is the same for every window, and a test (which has a thread of its own)
//! has a floor of its own and puts its own voice in it (`Floor::use_voice`).

use super::output;
use super::reading::{End, Reading, Stage};
use crate::voice::sample::{Selection, chosen_in, selection_for};
use crate::voice::turns::{Mute, NoVoice, Speaker, SpeechId, Spoke};
use std::cell::RefCell;

/// The right to the voice. It is never given twice, so that a reading that was silenced cannot be taken for the one that has the voice now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ticket(u64);

/// Why a reading may not begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// A spoken conversation is on: it has the voice, and is not talked over.
    Call,
}

/// The voice, with a note of what it is saying so that the one who has it can be silenced without knowing what it said.
struct Tracked {
    inner: Box<dyn Speaker>,
    live: Option<SpeechId>,
    refusal: Option<NoVoice>,
}

impl Tracked {
    // A sentence can finish between the last UI beat and the call taking the voice.
    // Freeze the result here. A callback after stop cannot move the saved place.
    fn interrupt(&mut self) -> Option<(SpeechId, Spoke)> {
        let id = self.live.take()?;
        let result = self.inner.poll().into_iter().find(|(ended, _)| *ended == id);
        self.inner.stop(id);
        result
    }

    fn silence(&mut self) {
        self.refusal = None;
        if let Some(id) = self.live.take() {
            self.inner.stop(id);
        }
        #[cfg(any(target_os = "macos", windows))]
        self.inner.call_voice(&crate::config::VoiceConfig::default());
    }
}

impl Speaker for Tracked {
    #[cfg(any(target_os = "macos", windows))]
    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        self.inner.call_voice(config);
    }

    fn prepare(&mut self) {
        if self.refusal.is_none() {
            self.inner.prepare();
        }
    }

    fn prepare_preview(&mut self, installed: &[crate::voice::turns::Voice]) {
        if self.refusal.is_none() {
            self.inner.prepare_preview(installed);
        }
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        if let Some(reason) = &self.refusal {
            return Err(reason.clone());
        }
        let said = self.inner.speak(id, text, language);
        if said.is_ok() {
            self.live = Some(id);
        }
        said
    }

    fn stop(&mut self, id: SpeechId) {
        self.inner.stop(id);
        if self.live == Some(id) {
            self.live = None;
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        let told = self.inner.poll();
        if told.iter().any(|(id, _)| self.live == Some(*id)) {
            self.live = None;
        }
        told
    }

    fn busy(&self) -> bool {
        self.inner.busy()
    }
}

/// Only a passage may keep its place. A preview is discarded on interruption.
#[derive(PartialEq, Eq)]
enum Use {
    Preview,
    Passage,
    Interrupted(Option<(SpeechId, Spoke)>),
    WaitingForCall,
}

pub(crate) struct Floor {
    voice: Option<Tracked>,
    selection: Option<Selection>,
    make: fn() -> Box<dyn Speaker>,
    holder: Option<Ticket>,
    usage: Use,
    service_enabled: bool,
    given: u64,
    /// How many spoken conversations are on (one, but counted, so that what ends one that another began is never taken for the end of both).
    call: u32,
}

impl Floor {
    fn new(make: fn() -> Box<dyn Speaker>) -> Floor {
        Floor {
            selection: None,
            voice: None,
            make,
            holder: None,
            usage: Use::Preview,
            service_enabled: false,
            given: 0,
            call: 0,
        }
    }

    /// A reading asks for the voice. A conversation that is on keeps it. Otherwise whoever has it is silenced at once and the voice is the asker's, until it
    /// lets go or another asks.
    pub(crate) fn claim(&mut self) -> Result<Ticket, Refused> {
        let ticket = self.claim_clean()?;
        if let (Some(choice), Some(voice)) = (&self.selection, &mut self.voice) {
            voice.refusal = choice.validate().err();
            #[cfg(any(target_os = "macos", windows))]
            if voice.refusal.is_none() {
                choice.apply_model(voice);
            }
        }
        self.usage = Use::Passage;
        Ok(ticket)
    }

    /// A device scan must not preempt another window. Any later request
    /// or call invalidates the scan, even if it ended before the scan did.
    pub(crate) fn request_preview(&mut self) -> Result<Ticket, Refused> {
        if self.call > 0 {
            return Err(Refused::Call);
        }
        self.given += 1;
        Ok(Ticket(self.given))
    }

    pub(crate) fn latest(&self, ticket: Ticket) -> bool {
        self.call == 0 && self.given == ticket.0
    }

    /// A preview brings its own unsaved choice. Start with a clean driver.
    pub(crate) fn claim_clean(&mut self) -> Result<Ticket, Refused> {
        let ticket = self.request_preview()?;
        let make = self.make;
        let voice = self.voice.get_or_insert_with(|| Tracked { inner: make(), live: None, refusal: None });
        voice.silence();
        self.usage = Use::Preview;
        self.holder = Some(ticket);
        Ok(ticket)
    }

    /// Whether `ticket` is the right to the voice that stands now.
    pub(crate) fn holds(&self, ticket: Ticket) -> bool {
        self.call == 0 && self.holder == Some(ticket)
    }

    /// The voice, for the one that has it: nobody else is given it, so a reading that was taken from cannot say anything.
    pub(crate) fn voice(&mut self, ticket: Ticket) -> Option<&mut dyn Speaker> {
        if !self.holds(ticket) {
            return None;
        }
        self.voice.as_mut().map(|voice| voice as &mut dyn Speaker)
    }

    /// The reading is over, or gone: what it was saying is silenced, and the voice is nobody's. A reading that was taken from lets go of nothing.
    pub(crate) fn release(&mut self, ticket: Ticket) {
        if self.holder != Some(ticket) {
            return;
        }
        if let Some(voice) = self.voice.as_mut() {
            voice.silence();
        }
        self.holder = None;
    }

    /// The UI checks the session and answer on every beat and every button press.
    /// A call may start and finish between beats. Consume its pause before any
    /// further action, including a queued Continue. Ending a call never speaks.
    pub(crate) fn update_reading(&mut self, ticket: Ticket, reading: &mut Reading, stands: bool, toggle: bool) -> bool {
        if self.holder != Some(ticket) || self.usage == Use::Preview {
            reading.end(End::Taken, &mut Mute);
            return true;
        }
        if !stands {
            self.release(ticket);
            reading.end(End::Closed, &mut Mute);
            return true;
        }
        if let Use::Interrupted(result) = &mut self.usage {
            reading.interrupted(result.take());
            self.usage = if self.call == 0 { Use::Passage } else { Use::WaitingForCall };
            return true;
        }
        let unblocked = self.usage == Use::WaitingForCall && self.call == 0;
        if unblocked {
            self.usage = Use::Passage;
        }
        let Some(voice) = self.voice(ticket) else { return false };
        if !toggle {
            return reading.tick(voice) || unblocked;
        }
        match reading.stage() {
            Stage::Reading => reading.pause(voice),
            Stage::Paused => reading.resume(voice),
            Stage::Over(_) => return false,
        }
        true
    }

    pub(crate) fn blocked(&self, ticket: Ticket) -> bool {
        self.holder == Some(ticket) && self.call > 0
    }

    /// A spoken conversation has begun: a reading that is going is silenced, and none begins until it is over.
    pub(crate) fn call_begins(&mut self) {
        self.given += 1;
        self.call += 1;
        if self.call == 1
            && let Some(ticket) = self.holder
        {
            match self.usage {
                Use::Preview => self.release(ticket),
                Use::Passage | Use::WaitingForCall => {
                    self.usage = Use::Interrupted(self.voice.as_mut().and_then(Tracked::interrupt));
                }
                Use::Interrupted(_) => {}
            }
        }
    }

    pub(crate) fn call_ends(&mut self) {
        self.call = self.call.saturating_sub(1);
    }

    /// Whether anything of a reading has the voice now.
    #[cfg(test)]
    pub(crate) fn is_held(&self) -> bool {
        self.call == 0 && self.holder.is_some()
    }

    /// A test's own voice in the place of the system's, and a floor as it was at the start.
    #[cfg(test)]
    pub(crate) fn use_voice(&mut self, voice: Box<dyn Speaker>) {
        *self = Floor::new(output::system);
        self.voice = Some(Tracked { inner: voice, live: None, refusal: None });
    }
}

thread_local! {
    static FLOOR: RefCell<Floor> = RefCell::new(Floor::new(output::system));
}

/// Apply the same effective output as Settings. A paused passage also loses
/// its ticket so it cannot resume in a different profile.
pub(crate) fn configure(config: &crate::config::VoiceConfig) {
    let next = selection_for(config, cfg!(target_os = "macos"));
    with(|floor| {
        let revoked = floor.service_enabled && !config.speech_service_enabled;
        floor.service_enabled = config.speech_service_enabled;
        if revoked || floor.selection.as_ref() != Some(&next) {
            floor.given += 1;
            if let Some(ticket) = floor.holder {
                floor.release(ticket);
            }
            floor.selection = Some(next);
        }
    });
    crate::voice::turns::set_preferences(chosen_in(config));
}

/// The floor of this thread, for the length of `act`. `act` does not ask for the floor again.
pub(crate) fn with<R>(act: impl FnOnce(&mut Floor) -> R) -> R {
    FLOOR.with(|floor| act(&mut floor.borrow_mut()))
}

/// A reading that held `ticket` is gone: what it was saying is silenced, and the voice is nobody's. It is said by a drop, which may come while the thread is ending, and then there is nothing
/// left to silence.
pub(crate) fn let_go(ticket: Ticket) {
    let _ = FLOOR.try_with(|floor| {
        if let Ok(mut floor) = floor.try_borrow_mut() {
            floor.release(ticket);
        }
    });
}

/// A spoken conversation begins: nothing of a reading goes on over it.
pub(crate) fn call_begins() {
    let _ = FLOOR.try_with(|floor| {
        if let Ok(mut floor) = floor.try_borrow_mut() {
            floor.call_begins();
        }
    });
}

/// A spoken conversation is over, or the window that held it is going. It is said by a drop as well, which may come while the thread is ending.
pub(crate) fn call_ends() {
    let _ = FLOOR.try_with(|floor| {
        if let Ok(mut floor) = floor.try_borrow_mut() {
            floor.call_ends();
        }
    });
}

#[cfg(test)]
mod tests;
