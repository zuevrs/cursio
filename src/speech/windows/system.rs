//! What the real Windows gives the engine: its settings, its recognizers and its microphone, behind the `Provider` that the port asks. Nothing in here decides anything: the facts are read, the
//! way that `facts::decide` chose is opened, and what goes wrong is told as the `Trouble` that Windows' own code stands for.

pub(super) mod wasapi;

use super::facts::{Facts, Mic, Way};
use super::provider::{Provider, Recognizer, pcm::Pcm};
use super::trouble::Trouble;
use super::{meter, online, sapi, settings};
use std::sync::Arc;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// The Windows of this PC.
pub struct System;

/// The COM apartment of a thread: entered the first time that the thread asks Windows anything about speech, and left when the thread ends, which is after everything that it made is let go of.
struct Apartment {
    entered: bool,
}

impl Apartment {
    fn enter() -> Apartment {
        // SAFETY: a plain call that has no pointer to give; whether it was entered is kept, so that it is left as many times as it was entered.
        let entered = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Apartment { entered }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.entered {
            // SAFETY: paired with the call that entered it, on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

thread_local! {
    static APARTMENT: Apartment = Apartment::enter();
}

/// Makes sure that the thread that is asking is in a COM apartment.
fn apartment() {
    APARTMENT.with(|_| {});
}

impl Provider for System {
    fn refusal(&self) -> Option<Trouble> {
        settings::microphone_refused().then_some(Trouble::Denied)
    }

    fn facts(&self) -> Facts {
        apartment();
        let microphone = if settings::microphone_refused() {
            Mic::Denied
        } else {
            match meter::has_input() {
                Some(true) => Mic::Ready,
                Some(false) => Mic::NoDevice,
                None => Mic::Unknown,
            }
        };
        Facts { offline: sapi::catalog(), online: online::facts(), microphone, system_language: online::system_language() }
    }

    fn record(&self, pcm: Arc<Pcm>) -> Result<(), Trouble> {
        apartment();
        if let Some(why) = self.refusal() { return Err(why) }
        wasapi::record(&pcm)
    }

    fn open_pcm(&self, capture: u64, way: &Way, pcm: Arc<Pcm>) -> Result<Box<dyn Recognizer>, Trouble> {
        apartment();
        let Way::OnThisPc { recognizer, name, language } = way else { return Err(Trouble::Unavailable) };
        Ok(Box::new(sapi::open(capture, recognizer, name, language, Some(pcm))?))
    }

    fn open(&self, capture: u64, way: &Way) -> Result<Box<dyn Recognizer>, Trouble> {
        apartment();
        match way {
            Way::OnThisPc { recognizer, name, language } => sapi::open(capture, recognizer, name, language, None).map(|open| Box::new(open) as Box<dyn Recognizer>),
            Way::Online { language } => online::open(capture, language).map(|open| Box::new(open) as Box<dyn Recognizer>),
        }
    }
}
