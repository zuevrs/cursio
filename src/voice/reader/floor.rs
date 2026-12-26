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
use crate::voice::sample::{Selection, chosen_in, selection_for};
use crate::voice::turns::{NoVoice, Speaker, SpeechId, Spoke};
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
}

impl Tracked {
    fn silence(&mut self) {
        if let Some(id) = self.live.take() {
            self.inner.stop(id);
        }
        #[cfg(target_os = "macos")]
        self.inner.call_voice(&crate::config::VoiceConfig::default());
    }
}

impl Speaker for Tracked {
    #[cfg(target_os = "macos")]
    fn call_voice(&mut self, config: &crate::config::VoiceConfig) {
        self.inner.call_voice(config);
    }

    fn prepare(&mut self) {
        self.inner.prepare();
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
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

pub(crate) struct Floor {
    voice: Option<Tracked>,
    selection: Option<Selection>,
    make: fn() -> Box<dyn Speaker>,
    holder: Option<Ticket>,
    given: u64,
    /// How many spoken conversations are on (one, but counted, so that what ends one that another began is never taken for the end of both).
    call: u32,
}

impl Floor {
    fn new(make: fn() -> Box<dyn Speaker>) -> Floor {
        Floor { selection: None, voice: None, make, holder: None, given: 0, call: 0 }
    }

    /// A reading asks for the voice. A conversation that is on keeps it. Otherwise whoever has it is silenced at once and the voice is the asker's, until it
    /// lets go or another asks.
    pub(crate) fn claim(&mut self) -> Result<Ticket, Refused> {
        let ticket = self.claim_clean()?;
        #[cfg(target_os = "macos")]
        if let (Some(choice), Some(voice)) = (&self.selection, &mut self.voice) {
            choice.apply_model(voice);
        }
        Ok(ticket)
    }

    /// A preview brings its own unsaved choice. Start with a clean driver.
    pub(crate) fn claim_clean(&mut self) -> Result<Ticket, Refused> {
        if self.call > 0 {
            return Err(Refused::Call);
        }
        let make = self.make;
        let voice = self.voice.get_or_insert_with(|| Tracked { inner: make(), live: None });
        voice.silence();
        self.given += 1;
        let ticket = Ticket(self.given);
        self.holder = Some(ticket);
        Ok(ticket)
    }

    /// Whether `ticket` is the right to the voice that stands now.
    pub(crate) fn holds(&self, ticket: Ticket) -> bool {
        self.holder == Some(ticket)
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
        if !self.holds(ticket) {
            return;
        }
        if let Some(voice) = self.voice.as_mut() {
            voice.silence();
        }
        self.holder = None;
    }

    /// A spoken conversation has begun: a reading that is going is silenced, and none begins until it is over.
    pub(crate) fn call_begins(&mut self) {
        self.call += 1;
        if let Some(voice) = self.voice.as_mut() {
            voice.silence();
        }
        self.holder = None;
    }

    pub(crate) fn call_ends(&mut self) {
        self.call = self.call.saturating_sub(1);
    }

    /// Whether anything of a reading has the voice now.
    #[cfg(test)]
    pub(crate) fn is_held(&self) -> bool {
        self.holder.is_some()
    }

    /// A test's own voice in the place of the system's, and a floor as it was at the start.
    #[cfg(test)]
    pub(crate) fn use_voice(&mut self, voice: Box<dyn Speaker>) {
        *self = Floor::new(output::system);
        self.voice = Some(Tracked { inner: voice, live: None });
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
        if floor.selection.as_ref() != Some(&next) {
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
