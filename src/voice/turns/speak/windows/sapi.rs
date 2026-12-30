//! SAPI as the engine of the adapter: the voices that Windows lists as tokens, and one `ISpVoice` that says plain text to the PC's own default output and tells when each text ended.
//!
//! Nothing here is a service: the voices are the ones installed on this PC and speak with no network, no microphone is opened, and no file is written. A text is given as plain text (`SPF_IS_NOT_XML`), so
//! that words that look like markup are said as words and no tag of SAPI's own is ever read. It is all called from the room's thread, which enters COM for itself and lets go of what it made before it leaves.
//!
//! A voice of SAPI plays to the output that Windows used when it was made. So each one is made together with the answer to one question, which output Windows plays to (`playing_to`), and the room can ask it
//! again (`Speech::moved`): the question reads the id of the default output and does no more, so no output is opened, nothing is played and nothing is captured for it.

use super::super::{Pace, Voice};
use super::catalog::{Token, voice_of};
use super::engine::{Ended, Endpoint, Engine, Fault, Output, Stream, rate_of};
use crate::speech::windows::playback::{Playback, installed_category, token_of};
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::Media::Speech::{
    ISpObjectToken, ISpVoice, SPEI_END_INPUT_STREAM, SPEI_RESERVED1, SPEI_RESERVED2, SPEVENTENUM, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK,
    SpVoice,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::core::{IUnknown, PCWSTR, PWSTR, w};

const fn bit(event: SPEVENTENUM) -> u64 {
    1u64 << event.0
}

/// The events that are asked for: the two that SAPI always wants set (`SPFEI_FLAGCHECK`) and the end of a text.
const INTEREST: u64 = bit(SPEI_RESERVED1) | bit(SPEI_RESERVED2) | bit(SPEI_END_INPUT_STREAM);

/// A text is said as it is (never read as markup), without waiting for it, and in the place of what was queued.
pub(super) const SAY: u32 = (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0) as u32;

/// What silences: nothing to say, and what is queued is purged.
pub(super) const SILENCE: u32 = SPF_PURGEBEFORESPEAK.0 as u32;

/// The error that Windows gives for an endpoint that is not there (`E_NOTFOUND`).
const NO_ENDPOINT: u32 = 0x8007_0490;

/// SAPI, the engine of this PC.
pub(super) struct Sapi;

impl Engine for Sapi {
    fn voices(&self) -> Result<Vec<Voice>, Fault> {
        apartment();
        // SAFETY: SAPI is used from the thread that entered COM (`apartment`), and every object made here is let go of at the end of the call.
        unsafe { list() }.map_err(|_| Fault::Unavailable)
    }

    fn open(&self) -> Result<Box<dyn Output>, Fault> {
        apartment();
        // A PC with nowhere to play to says so before anything is handed to SAPI.
        if has_output() == Some(false) {
            return Err(Fault::Unavailable);
        }
        // SAFETY: as in `voices`; the output is kept by the thread that made it, and let go of there.
        unsafe { Speech::new() }.map(|speech| Box::new(speech) as Box<dyn Output>)
    }
}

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

/// The way into the list of the PC's outputs, made on the thread that asks.
fn enumerator() -> Option<IMMDeviceEnumerator> {
    // SAFETY: a plain call from the thread that entered COM; what it makes is let go of by whoever holds it, on the same thread.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL).ok() }
}

/// Where Windows plays to now: its default output, which is where SAPI plays when it is not told another. Only the one question is asked; no output is opened and nothing is played.
fn playing_to(devices: &IMMDeviceEnumerator) -> Endpoint {
    // SAFETY: plain calls on an interface that was made on this thread, which entered COM; the id that Windows hands out is copied and freed by `take`.
    unsafe {
        match devices.GetDefaultAudioEndpoint(eRender, eConsole) {
            Ok(device) => device.GetId().ok().and_then(take).map_or(Endpoint::Unknown, Endpoint::At),
            Err(error) if error.code().0 as u32 == NO_ENDPOINT => Endpoint::Nowhere,
            Err(_) => Endpoint::Unknown,
        }
    }
}

/// Keep the endpoint reader on its owning thread for this recording.
/// Only the default id is queried when polling the PCM queue.
pub(in crate::voice::turns::speak) fn watch_output() -> impl Fn() -> Option<String> {
    apartment();
    let devices = enumerator();
    move || match playing_to(devices.as_ref()?) {
        Endpoint::At(id) => Some(id),
        Endpoint::Nowhere | Endpoint::Unknown => None,
    }
}

/// Whether Windows has a default output to play to: `Some(false)` where it says that there is none, `None` where it could not be asked (then SAPI is let to say).
fn has_output() -> Option<bool> {
    match playing_to(&enumerator()?) {
        Endpoint::At(_) => Some(true),
        Endpoint::Nowhere => Some(false),
        Endpoint::Unknown => None,
    }
}

/// What a failure of SAPI says, in its own words and with its code.
fn failed(error: &windows::core::Error) -> Fault {
    let code = error.code().0 as u32;
    Fault::Failed(format!("{} ({code:#010x})", error.message().trim()).trim().to_string())
}

/// The voices that are installed, from their tokens.
unsafe fn list() -> windows::core::Result<Vec<Voice>> {
    // SAFETY: as in `Sapi::voices`; the strings that SAPI hands out are copied and freed by `take`.
    unsafe {
        let category = installed_category()?;
        let default = category.GetDefaultTokenId().ok().and_then(take);
        let tokens = category.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        let mut count = 0u32;
        tokens.GetCount(&mut count)?;
        let mut found = Vec::new();
        for at in 0..count {
            if let Some(voice) = tokens.Item(at).ok().and_then(|token| describe(&token, default.as_deref())) {
                found.push(voice);
            }
        }
        Ok(found)
    }
}

/// The voice that a token is: its id, its name and the languages it says it speaks. A token that says none is no voice to offer.
unsafe fn describe(token: &ISpObjectToken, default: Option<&str>) -> Option<Voice> {
    // SAFETY: as in `list`.
    unsafe {
        let id = take(token.GetId().ok()?)?;
        let name = token.GetStringValue(PCWSTR::null()).ok().and_then(take).unwrap_or_else(|| id.clone());
        let languages = token.OpenKey(w!("Attributes")).ok()?.GetStringValue(w!("Language")).ok().and_then(take)?;
        let default = default.is_some_and(|default| default.eq_ignore_ascii_case(&id));
        voice_of(&Token { id: &id, name: &name, languages: &languages, default })
    }
}

/// A string that SAPI allocated: copied, and given back.
fn take(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: SAPI allocated `text` with the COM allocator, and it ends in a zero; it is read once and freed once.
    unsafe {
        let owned = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        owned
    }
}

/// The voice of SAPI, which says to the default output of the PC.
struct Speech {
    voice: ISpVoice,
    playback: Playback,
    /// The voice that the PC itself uses, to go back to for a text that has no language to choose a voice by.
    own: Option<ISpObjectToken>,
    /// The id of the voice that was set last, none while it is the PC's own.
    set: Option<String>,
    /// The rate that the PC itself uses (what Windows' own speech settings say), which a pace is a step from, and the rate that is set now.
    own_rate: i32,
    requested_rate: i32,
    /// Where Windows played to when this voice was made, with the way to ask where it plays to now. A voice that was made where Windows could not be asked (no way to ask, or no answer) is never taken for one that moved.
    plays_to: Option<(IMMDeviceEnumerator, Endpoint)>,
}

impl Speech {
    unsafe fn new() -> Result<Speech, Fault> {
        // SAFETY: as in `Sapi::open`.
        unsafe {
            // Asked before the voice is made: a change of the output while it is being made is then seen at the first look, and not missed.
            let plays_to = enumerator().map(|devices| {
                let now = playing_to(&devices);
                (devices, now)
            });
            let voice: ISpVoice = CoCreateInstance(&SpVoice, None::<&IUnknown>, CLSCTX_ALL).map_err(|_| Fault::Unavailable)?;
            voice.SetInterest(INTEREST, INTEREST).map_err(|error| failed(&error))?;
            let own = voice.GetVoice().ok();
            // Where the rate cannot be read the PC's own is taken to be the middle of the scale, and a pace is a step from there.
            let mut own_rate = 0i32;
            if voice.GetRate(&mut own_rate).is_err() {
                own_rate = 0;
            }
            Ok(Speech { voice, playback: Playback::default(), own, set: None, own_rate, requested_rate: own_rate, plays_to })
        }
    }

    /// Makes `wanted` the voice that says the next text: the PC's own where none is named.
    unsafe fn pick(&mut self, wanted: Option<&str>) -> Result<(), Fault> {
        // SAFETY: plain calls on the interfaces that this value holds, from the thread that made them.
        unsafe {
            pick_voice(&mut self.set, wanted, self.own.as_ref(),
                |id| token_of(id, take).map_err(|error| failed(&error))?.ok_or(Fault::Unavailable),
                |token| self.voice.SetVoice(token).map_err(|error| failed(&error)),
            )
        }
    }
}

/// A fresh voice can speak its default even if GetVoice failed. After a switch only the saved token can restore it.
fn pick_voice<T>(
    set: &mut Option<String>,
    wanted: Option<&str>,
    own: Option<&T>,
    lookup: impl FnOnce(&str) -> Result<T, Fault>,
    apply: impl FnOnce(&T) -> Result<(), Fault>,
) -> Result<(), Fault> {
    if set.as_deref() == wanted {
        return Ok(());
    }
    match wanted {
        Some(id) => apply(&lookup(id)?)?,
        None => apply(own.ok_or(Fault::Unavailable)?)?,
    }
    *set = wanted.map(str::to_owned);
    Ok(())
}

#[cfg(test)]
#[path = "tests/pick.rs"]
mod pick_tests;

impl Output for Speech {
    fn pace(&mut self, pace: Pace) {
        self.requested_rate = rate_of(self.own_rate, pace);
    }

    fn say(&mut self, voice: Option<&str>, text: &str, wanted: &dyn Fn() -> bool) -> Result<Stream, Fault> {
        // SAFETY: plain calls on the interfaces that this value holds, from the thread that made them; the text is a zero-ended string that lives for the call, and `stream` is where SAPI puts one number.
        unsafe {
            let sentences: Vec<_> = super::super::sentences(text).collect();
            if sentences.is_empty() { return Err(Fault::Unavailable) }
            let mut stream = 0;
            let mut selected = voice.map(str::to_owned);
            let voices = if sentences.len() > 1 { list().map_err(|_| Fault::Unavailable)? } else { Vec::new() };
            for (index, sentence) in sentences.into_iter().enumerate() {
                if index > 0 {
                    let hint = voices.iter().find(|v| Some(v.id.as_str()) == voice).map_or("", |v| v.language.as_str());
                    let prefs = super::super::Prefs { voice: voice.unwrap_or_default().into(), ..Default::default() };
                    selected = match super::choose_for(&prefs, sentence, hint, &voices).map_err(|_| Fault::Unavailable)? {
                        super::super::Choice::System => None,
                        super::super::Choice::Voice { id } => Some(id),
                    };
                }
                self.pick(selected.as_deref())?;
                self.voice.SetRate(self.requested_rate).map_err(|error| failed(&error))?;
                let wide: Vec<u16> = sentence.replace('\0', " ").encode_utf16().chain([0]).collect();
                if self.moved() || !wanted() { return Err(Fault::Unavailable) }
                let flags = if index == 0 { SAY } else { SAY & !(SPF_PURGEBEFORESPEAK.0 as u32) };
                self.voice.Speak(PCWSTR(wide.as_ptr()), flags, Some(&mut stream)).map_err(|error| failed(&error))?;
            }
            // Only the last stream completes the generation. Silence purges all.
            self.playback.start(stream);
            Ok(stream)
        }
    }

    fn silence(&mut self) {
        // SAFETY: null text with purge stops the queue on the owning COM thread.
        let result = unsafe { self.voice.Speak(PCWSTR::null(), SILENCE, None) };
        self.playback.purge(result.is_ok());
    }

    fn ended(&mut self) -> Vec<(Stream, Ended)> {
        self.playback.ended(&self.voice).map(|(stream, result)| {
            let how = match result {
                Ok(()) => Ended::Finished,
                Err(error) => Ended::Failed(failed(&error)),
            };
            (stream, how)
        }).into_iter().collect()
    }

    fn moved(&mut self) -> bool {
        if self.playback.discard() {
            return true;
        }
        let Some((devices, was)) = &self.plays_to else { return false };
        was.moved_to(&playing_to(devices))
    }
}

impl Drop for Speech {
    fn drop(&mut self) {
        // What is being said stops with the voice, before the voice is let go of.
        self.silence();
    }
}
