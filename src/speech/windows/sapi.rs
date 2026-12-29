//! Free speech on this PC: the desktop recognizers that Windows lists through SAPI, which are the engine of its own dictation and take what is said with no network. Which languages they have is
//! what the system has installed; Windows has none for Russian, so there it says what is missing (`facts::Missing::OnThisPc`) instead of going elsewhere.
//!
//! The recognizer is opened in-process, on the default input or the adopted PCM stream, with the dictation topic and nothing else loaded: no grammar of phrases, no commands. Where a recognizer will not take the dictation
//! topic it is a failure of its own (`Trouble::NoDictation`), never a reason to ask a service.

mod stream;

use super::facts::{Offline, Takes};
use super::meter::Meter;
use super::provider::{Event, Gauge, Recognizer, Stamped, look, pcm::Pcm};
use super::tag::Tag;
use super::trouble::Trouble;
use std::ffi::c_void;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{AudioCategory_Communications, AudioClientProperties, IAudioClient2};
use windows::Win32::Media::Speech::{
    ISpObjectToken, ISpObjectTokenCategory, ISpRecoContext, ISpRecoGrammar, ISpRecoResult, ISpRecognizer, SPCAT_RECOGNIZERS, SPEI_END_SR_STREAM, SPEI_FALSE_RECOGNITION, SPEI_HYPOTHESIS, SPEI_RECOGNITION,
    SPEI_RESERVED1, SPEI_RESERVED2, SPET_LPARAM_IS_OBJECT, SPEVENT, SPEVENTENUM, SPLO_STATIC, SPRS_ACTIVE, SPRS_INACTIVE, SPRST_ACTIVE, SPRST_INACTIVE, SPRST_INACTIVE_WITH_PURGE, SpInprocRecognizer,
    SpObjectToken, SpObjectTokenCategory,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{IUnknown, Interface, PCWSTR, PWSTR, w};

/// How long a recognizer is given, once it is asked to finish, to hand over what it was still working on. What it has by then is all there is: the capture's own limit for the last words is
/// longer than this.
const SETTLE: Duration = Duration::from_millis(600);

/// The one grammar of a recognizer here: the dictation topic.
const GRAMMAR: u64 = 1;

const fn bit(event: SPEVENTENUM) -> u64 {
    1u64 << event.0
}

/// The events that are asked for: the two that SAPI always wants set (`SPFEI_FLAGCHECK`), what is heard so far, a phrase that is final, a phrase that was not recognized (to let go of it), and the
/// end of the stream.
const INTEREST: u64 = bit(SPEI_RESERVED1) | bit(SPEI_RESERVED2) | bit(SPEI_HYPOTHESIS) | bit(SPEI_RECOGNITION) | bit(SPEI_FALSE_RECOGNITION) | bit(SPEI_END_SR_STREAM);

const HYPOTHESIS: i32 = SPEI_HYPOTHESIS.0;
const RECOGNITION: i32 = SPEI_RECOGNITION.0;
const END_OF_STREAM: i32 = SPEI_END_SR_STREAM.0;

/// The recognizers that Windows lists, as facts. A desktop one (its id ends in `-DESK`, which is how Windows names the recognizers of its own dictation) takes free speech; any other only follows
/// phrases it is given, and is listed as that.
pub fn catalog() -> Vec<Offline> {
    // SAFETY: SAPI is used from the thread that entered COM (`system::apartment`), and every object made here is let go of at the end of the call.
    unsafe { list() }.unwrap_or_default()
}

unsafe fn list() -> windows::core::Result<Vec<Offline>> {
    // SAFETY: as in `catalog`; the strings that SAPI hands out are copied and freed by `take`.
    unsafe {
        let category: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None::<&IUnknown>, CLSCTX_ALL)?;
        category.SetId(SPCAT_RECOGNIZERS, false)?;
        let tokens = category.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
        let mut count = 0u32;
        tokens.GetCount(&mut count)?;
        let mut found = Vec::new();
        for at in 0..count {
            if let Some(offline) = tokens.Item(at).ok().and_then(|token| describe(&token)) {
                found.push(offline);
            }
        }
        Ok(found)
    }
}

unsafe fn describe(token: &ISpObjectToken) -> Option<Offline> {
    // SAFETY: as in `list`.
    unsafe {
        let id = take(token.GetId().ok()?)?;
        let name = token.GetStringValue(PCWSTR::null()).ok().and_then(take).unwrap_or_else(|| id.clone());
        let languages = token
            .OpenKey(w!("Attributes"))
            .ok()
            .and_then(|attributes| attributes.GetStringValue(w!("Language")).ok())
            .and_then(take)
            .map(|listed| Tag::from_sapi(&listed))
            .unwrap_or_default();
        let takes = if id.to_ascii_uppercase().ends_with("-DESK") { Takes::Dictation } else { Takes::Commands };
        Some(Offline { id, name, languages, takes })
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

/// A recognizer on this PC that is open and listens.
pub struct Dictating {
    capture: u64,
    language: String,
    // Let go of in the order that they are written: the grammar, the context, the recognizer.
    grammar: ISpRecoGrammar,
    context: ISpRecoContext,
    recognizer: ISpRecognizer,
    meter: Option<Meter>,
    pcm: Option<Arc<Pcm>>,
    said_listening: bool,
    finishing: Option<Instant>,
    ended: bool,
    closed: bool,
}

/// Opens the recognizer `id` (named `name`) on the watched or default input for dictation, for the capture `capture`, in `language`.
pub fn open(capture: u64, id: &str, name: &str, language: &Tag, pcm: Option<Arc<Pcm>>) -> Result<Dictating, Trouble> {
    let language = language.to_string();
    let fail = |error: windows::core::Error| Trouble::from_code(error.code().0, &language);
    // SAFETY: SAPI is used from the thread that entered COM (`system::apartment`), which is the thread that keeps the value that is made here and lets go of it.
    unsafe {
        let recognizer: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None::<&IUnknown>, CLSCTX_ALL).map_err(fail)?;
        let token: ISpObjectToken = CoCreateInstance(&SpObjectToken, None::<&IUnknown>, CLSCTX_ALL).map_err(fail)?;
        let token_id: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        token.SetId(PCWSTR::null(), PCWSTR(token_id.as_ptr()), false).map_err(fail)?;
        recognizer.SetRecognizer(&token).map_err(fail)?;
        let meter = if let Some(input) = &pcm {
            let stream = stream::new(input.clone());
            recognizer.SetInput(&stream, false).map_err(fail)?;
            None
        } else {
            recognizer.SetInput(None::<&IUnknown>, true).map_err(fail)?;
            // Only the actual recognizer input can opt into communications processing.
            // Some SAPI providers hide WASAPI or have initialized their client already.
            if let Ok(client) = recognizer.GetInputStream().and_then(|stream| stream.cast::<IAudioClient2>()) {
                let properties = AudioClientProperties {
                    cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
                    eCategory: AudioCategory_Communications,
                    ..Default::default()
                };
                let _ = client.SetClientProperties(&properties);
            }
            Meter::open()
        };
        let context = recognizer.CreateRecoContext().map_err(fail)?;
        context.SetInterest(INTEREST, INTEREST).map_err(fail)?;
        let grammar = context.CreateGrammar(GRAMMAR).map_err(fail)?;
        grammar.LoadDictation(PCWSTR::null(), SPLO_STATIC).map_err(|_| Trouble::NoDictation(name.to_string()))?;
        grammar.SetDictationState(SPRS_ACTIVE).map_err(fail)?;
        recognizer.SetRecoState(SPRST_ACTIVE).map_err(fail)?;
        Ok(Dictating { capture, language, grammar, context, recognizer, meter, pcm, said_listening: false, finishing: None, ended: false, closed: false })
    }
}

impl Dictating {
    fn tell(&self, out: &mut Vec<Stamped>, event: Event) {
        out.push(Stamped { capture: self.capture, event });
    }

    /// One event of the recognizer. What it carries as an object is held until it is let go of at the end of this call, whatever the event is.
    fn read_event(&mut self, event: &SPEVENT, out: &mut Vec<Stamped>) {
        let id = event._bitfield & 0xffff;
        let param = (event._bitfield >> 16) & 0xffff;
        let object = (param == SPET_LPARAM_IS_OBJECT.0 && event.lParam.0 != 0).then(|| {
            // SAFETY: an event of this kind hands over one reference to an object in `lParam`, and nothing else holds it: it is released when this value is dropped.
            unsafe { IUnknown::from_raw(event.lParam.0 as *mut c_void) }
        });
        match id {
            HYPOTHESIS => {
                if let Some(text) = object.as_ref().and_then(words) {
                    self.tell(out, Event::Hypothesis(text));
                }
            }
            RECOGNITION => {
                if let Some(text) = object.as_ref().and_then(words) {
                    self.tell(out, Event::Phrase { text, at: Some(event.ullAudioStreamOffset) });
                }
            }
            END_OF_STREAM => {
                let code = event.lParam.0 as i32;
                if code < 0 {
                    let trouble = Trouble::from_code(code, &self.language);
                    self.tell(out, Event::Trouble(trouble));
                } else if !self.ended {
                    self.ended = true;
                    self.tell(out, Event::Ended);
                }
            }
            _ => {}
        }
    }

    /// Stops the input and lets the recognizer go quiet. Errors are no matter here: what is being closed is closed either way, and the handles are given back when the value is dropped.
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(pcm) = &self.pcm { pcm.discard(); }
        // SAFETY: plain calls on the interfaces that this value holds.
        unsafe {
            let _ = self.grammar.SetDictationState(SPRS_INACTIVE);
            let _ = self.recognizer.SetRecoState(SPRST_INACTIVE_WITH_PURGE);
        }
    }
}

/// The words of a result, as the person would read them.
fn words(object: &IUnknown) -> Option<String> {
    let result: ISpRecoResult = object.cast().ok()?;
    let mut text = PWSTR::null();
    // SAFETY: `text` is where SAPI puts the one string that it allocates; `take` copies it and frees it. The two `u32::MAX` are SAPI's own "the whole phrase".
    unsafe { result.GetText(u32::MAX, u32::MAX, true, &mut text, None) }.ok()?;
    take(text)
}

impl Recognizer for Dictating {
    fn poll(&mut self, out: &mut Vec<Stamped>) {
        if self.closed {
            return;
        }
        if !self.said_listening {
            self.said_listening = true;
            self.tell(out, Event::Listening);
        }
        let mut events = [SPEVENT::default(); 8];
        loop {
            let mut fetched = 0u32;
            // SAFETY: `events` has room for the number that is asked, and `fetched` is where SAPI says how many it wrote.
            let got = unsafe { self.context.GetEvents(events.len() as u32, events.as_mut_ptr(), &mut fetched) };
            let fetched = usize::try_from(fetched).unwrap_or(0).min(events.len());
            if got.is_err() || fetched == 0 {
                break;
            }
            for event in &events[..fetched] {
                self.read_event(event, out);
            }
            if fetched < events.len() {
                break;
            }
        }
        // What the recognizer said is told first. The meter then says the level, or that the endpoint is gone, which the stream of the recognizer may never say.
        if let Some(event) = look(&mut self.meter) {
            self.tell(out, event);
        }
        if self.pcm.is_none() && !self.ended && self.finishing.is_some_and(|since| since.elapsed() >= SETTLE) {
            self.ended = true;
            self.tell(out, Event::Ended);
        }
    }

    fn finish(&mut self) {
        if self.closed || self.finishing.is_some() {
            return;
        }
        if let Some(pcm) = &self.pcm {
            // End the input after the talk's tail. Let SAPI drain it to END_SR_STREAM.
            pcm.close();
            self.finishing = Some(Instant::now());
            return;
        }
        // SAFETY: a plain call on the interface that this value holds. The recognizer is let to say what it has: nothing is purged.
        let _ = unsafe { self.recognizer.SetRecoState(SPRST_INACTIVE) };
        self.finishing = Some(Instant::now());
    }

    fn abort(&mut self) {
        self.close();
    }

    /// The input is stopped and the recognizer goes quiet here, and every handle of SAPI is let go of when this value is dropped at the end of the call. What is kept is the meter that it already
    /// held (it takes no sound and opens no stream), and none is opened.
    fn into_watch(mut self: Box<Self>) -> Option<Box<dyn Gauge>> {
        self.close();
        self.meter.take().map(|meter| Box::new(meter) as Box<dyn Gauge>)
    }
}

impl Drop for Dictating {
    fn drop(&mut self) {
        self.close();
    }
}
