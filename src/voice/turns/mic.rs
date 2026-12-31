//! The system's own microphone and recognizer behind `Microphone`: on a Mac the very ones that ordinary dictation uses, through the same `Senses`, with the
//! system's own permission flow. Nothing is sent anywhere that dictation would not send it: recognition is on this Mac where `on_device` is asked
//! for and the language is installed for it, and otherwise it is Apple's, as it is for dictation.
//!
//! A microphone is opened only when a capture asks for it, and is let go of with the capture: when it said its last, when it was cancelled, and when the system took the microphone away from
//! under it (`MicEvent::Lost`, told once). Nothing here opens one again by itself: after a loss it is the person's next press, or resume, that does.
//!
//! What `poll` gives out for a capture is what its recognizer gave, in the order that it gave it and once each: its levels (`Heard::Level`, about fifteen a second) are the microphone's own and
//! are never made up where none came, and nothing comes after its last words, after its loss or after it was cancelled. What is read of those levels here (and of when its words last changed), to
//! keep the end of a talk from cutting off a person who is still speaking, belongs to that capture alone: it begins with it and goes with it, and nothing of it is carried to the next microphone that is opened, or to the talk
//! that a watch is handed on to (a watch reads none of it). A reader of the same levels that wants the same reading (`Talking`) keeps one for each capture and gives it the levels as they come.
//!
//! On Windows the microphone of a conversation is the port of `speech::windows` (`WindowsMic`), with the few things that a conversation asks of it that the port leaves to its caller
//! (`WindowsInput`): the microphone counts as open for the whole program while a capture is, so that nothing else of it opens a second; a permission that is taken away while a capture
//! goes on is told as what it is, a loss of leave, and not as a failure of the recognizer; and the person's yes to hearing online is passed on. What Windows asks of nobody (a question
//! about the microphone) is not asked here.

use super::barge::Processing;
use super::ids::CaptureId;
use super::onset::Talking;
use super::ports::{MicEvent, Microphone};
use crate::speech::{Access, Ear, Eye, Heard, Settings, Watch};
use crate::voice::{Listen, Senses};
use futures::channel::mpsc::{TryRecvError, UnboundedReceiver, unbounded};
use log::info;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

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

pub(super) fn gone() -> String {
    use crate::speech::MIC_GONE;
    tr!(MIC_GONE).to_string()
}

impl super::Turns {
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn with_microphones(mut self, order: &[String]) -> Self {
        self.microphone_order(order);
        #[cfg(windows)]
        return self;
        #[cfg(target_os = "macos")]
        match self.input.routes() {
            Some(routes) => self.with_routes(routes),
            None => self,
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn microphone_order(&mut self, order: &[String]) {
        self.input.set_priority(order);
    }

    pub(crate) fn replacement_ready(&mut self) -> bool {
        self.input.select();
        self.input.check()
    }

    #[cfg(test)]
    pub(crate) fn simulate_input(&mut self, read: fn() -> Option<(String, Option<u32>)>) {
        self.input = super::route::Selection::new(read);
    }
}

/// Validate the whole callback batch before a level, partial or final can
/// reach the conversation or its other listeners. A terminal callback may
/// already have released the port, so use the machine's capture identity.
pub(super) fn poll_selected(
    input: &mut super::route::Selection,
    mic: &mut dyn Microphone,
    active: Option<CaptureId>,
) -> Vec<MicEvent> {
    let Some(id) = active else { return mic.poll() };
    let mut events = mic.poll();
    if !input.check() {
        // Close the receiver before the driver can act on this batch.
        mic.cancel(id);
        mic.unwatch(id);
        mic.continuous(false);
        // A concurrent permission answer still belongs to the person.
        events.retain(|event| matches!(event, MicEvent::Access(_)));
        events.push(MicEvent::Lost(id, gone()));
    } else if events.iter().any(|event| matches!(event, MicEvent::Lost(capture, _) if *capture == id)) {
        // The driver can detect a dead unit even when the UID and handle
        // already look healthy again. Reject its queued transcript as well.
        input.disconnect();
        mic.continuous(false);
        events.retain(|event| matches!(event, MicEvent::Access(_) | MicEvent::Lost(..)));
    }
    events
}

/// How long the microphone of a talk stays open after it was asked to stop, at the least, so that the end of the last word is not cut off with it: a person lets go of the key a moment before they have done.
/// The recognizer is asked for its last words when this is over, and the sound of the time between is part of what it recognizes. A talk that is settled (`SETTLED`) has no end of a word to wait for,
/// and is not kept open for it.
const RELEASE_TAIL: Duration = Duration::from_millis(250);

/// The most that a talk is kept open after it was asked to stop, when a person's sound is still coming in it: the end of a word that the key was let go of too early, or of a phrase whose end was
/// decided a moment before the person went on, is not cut off. It is a small part of the time that the conversation waits for the last words (`Timing::finalize`), because that time is counted from
/// the ask, and the recognizer needs most of it.
const MOST_TAIL: Duration = Duration::from_millis(700);

/// A key release can precede the end of a word. Keep the longer stability
/// check for manual input and use the measured live endpoint for calls.
const SETTLED: Duration = Duration::from_millis(1500);

pub struct SenseMic {
    // Capture the exact destination approved for this call. No lookup of a new default on resume.
    selected: Option<(String, Option<crate::config::voice_provider::CloudInput>)>,
    continuous: bool,
    session: Option<crate::speech::local::session::Session>,
    senses: Senses,
    processed: Option<Listen>,
    open: Vec<Open>,
    duplex: Option<Duplex>,
    /// How the microphone is opened for its level alone, where this system has a way (`can_watch`): none says that it cannot be.
    watch: Option<Watch>,
    /// The microphones that are open for their level alone, with no recognizer behind them.
    eyes: Vec<Watched>,
    /// The system's question is on the screen, and its answer is waited for.
    asking: Option<UnboundedReceiver<Heard>>,
    /// What time it is, for the tail of a talk: the program's own clock, or a test's.
    clock: fn() -> Instant,
}

/// A microphone that is open for its level alone, for the capture `id`: what it hears is levels, which come out of `poll` as they are given.
struct Watched {
    id: CaptureId,
    eye: Box<dyn Eye>,
    heard: UnboundedReceiver<Heard>,
}

/// During playback the local recognizer consumes the echo-cancelled microphone stream.
/// Only levels and an interruption signal leave here until the call accepts the handover.
struct Duplex {
    input: Open,
    require_processing: bool,
    reply: String,
    latest: Option<Heard>,
    recognized: bool,
    frames: u32,
    peak: f32,
}

impl Duplex {
    fn drain(&mut self, now: Instant, events: &mut Vec<MicEvent>, adopting: bool) -> Option<MicEvent> {
        let input = &mut self.input;
        // A correction can withdraw the offer. Resolve the whole poll
        // before signaling once for a new independent hypothesis.
        let offered = self.latest.is_some();
        input.take_in(now);
        while let Some(heard) = input.queue.pop_front() {
            match &heard {
                Heard::Level(level) => {
                    self.frames += 1;
                    self.peak = self.peak.max(*level);
                    events.push(MicEvent::Heard(input.id, heard));
                }
                Heard::Words(words) | Heard::Said(words) => {
                    self.recognized = true;
                    self.latest = super::echo::independent(words, &self.reply).then_some(heard);
                }
                Heard::Failed(_) | Heard::Access(_) => {
                    return Some(MicEvent::Heard(input.id, Heard::Failed(String::new())));
                }
            }
        }
        if let Some(why) = input.ear.lost() {
            return Some(MicEvent::Lost(input.id, why));
        }
        if self.require_processing && input.ear.voice_processing() != Some(true) {
            return Some(MicEvent::Heard(input.id, Heard::Failed(String::new())));
        }
        // A verified, still-open decoder with no hypothesis can hand off
        // on confirmed levels. An echo or a withdrawn offer cannot.
        if self.latest.is_none() && (input.over || (adopting && self.recognized && !self.reply.trim().is_empty())) {
            // A correction withdrew the offer while playback stopped. Report
            // no independent speech only after checking the live input above.
            let why = if adopting && offered { crate::speech::Trouble::NoSpeech.words().unwrap_or_default() } else { String::new() };
            return Some(MicEvent::Heard(input.id, Heard::Failed(why)));
        }
        if self.latest.is_some() && !offered {
            events.push(MicEvent::Interruption(input.id));
        }
        None
    }
}

struct Open {
    id: CaptureId,
    ear: Box<dyn Ear>,
    heard: UnboundedReceiver<Heard>,
    /// What came from the recognizer and has not gone on yet, in the order that it came. It is read as it is taken in: the levels in it say whether a person is still speaking.
    queue: VecDeque<Heard>,
    /// The recognizer said its last, or the way to it closed: nothing is taken in after it.
    over: bool,
    /// A person's own sound in the levels that came: the end of a talk waits for it, for a moment.
    talking: Talking,
    /// The words that the recognizer showed last, and when they last changed: a talk whose words have stood still for a while has no word on its way.
    shown: Option<(String, Instant)>,
    /// When the talk was asked to stop and was not settled: its recognizer is asked for its last words when the tail is over, unless it was let go of before.
    asked: Option<Instant>,
    /// The recognizer was asked for its last words, once: it is not asked again.
    stopped: bool,
    playback: Option<super::echo::Playback>,
    pending_reply: Option<String>,
}

impl Open {
    fn new(id: CaptureId, ear: Box<dyn Ear>, heard: UnboundedReceiver<Heard>) -> Open {
        Open { id, ear, heard, queue: VecDeque::new(), over: false, talking: Talking::default(), shown: None, asked: None, stopped: false, playback: None, pending_reply: None }
    }

    /// Takes in what has come, and reads the levels in it at the moment that they were taken in, and the words when they changed.
    fn take_in(&mut self, now: Instant) {
        if self.over {
            return;
        }
        let mut levels = Vec::new();
        loop {
            match self.heard.try_recv() {
                Ok(mut heard) => {
                    if let Some(playback) = &mut self.playback
                        && let Heard::Words(text) | Heard::Said(text) = &mut heard
                    {
                        let original = self.ear.sample_clock().map(|clock| (clock, text.clone()));
                        playback.revise(text);
                        // Level-only adoption must not turn a delayed copy of
                        // the reply into a new request, even on a final.
                        if let Some(reply) = &self.pending_reply && !super::echo::independent(text, reply) {
                            text.clear();
                        }
                        if let Some((clock, before)) = original { clock.revise(&before, text); }
                    }
                    if let Heard::Level(level) = &heard {
                        levels.push(*level);
                    }
                    if let Heard::Words(text) = &heard
                        && !text.trim().is_empty()
                        && self.shown.as_ref().is_none_or(|(shown, _)| shown != text)
                    {
                        self.shown = Some((text.clone(), now));
                    }
                    let last = matches!(heard, Heard::Said(_) | Heard::Failed(_));
                    self.queue.push_back(heard);
                    if last {
                        self.over = true;
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Closed) => {
                    self.queue.push_back(Heard::Failed(String::new()));
                    self.over = true;
                    break;
                }
            }
        }
        self.talking.frames(&levels, now);
    }

    /// Whether the tail of a talk that was asked to stop at `asked` is over: a moment at the least, and a little longer for as long as a person's sound is still coming, but never longer than the most.
    fn tail_over(&self, asked: Instant, now: Instant) -> bool {
        let waited = now.saturating_duration_since(asked);
        waited >= MOST_TAIL || (waited >= RELEASE_TAIL && !self.talking.speaking(now))
    }

    /// How long the words of the talk have stood still, when the talk is settled: its levels are coming in and say that nobody has spoken for `SETTLED`, and the words that the recognizer shows have not
    /// changed for as long. None where it is not: a voice that was heard lately, words that moved lately, a microphone that gives no levels (nothing is known of what it hears) and a talk with no words
    /// are all talks that an end of a word may still be on its way in, and they wait out the tail.
    fn settled(&self, now: Instant, quiet: Duration) -> Option<Duration> {
        if !self.talking.has_levels(now) || self.talking.heard_within(now, quiet) {
            return None;
        }
        let (_, since) = self.shown.as_ref()?;
        let still = now.saturating_duration_since(*since);
        (still >= quiet).then_some(still)
    }

    /// The recognizer is asked for its last words, once. What it says at once goes on in this beat.
    fn release(&mut self, now: Instant) {
        self.asked = None;
        self.stopped = true;
        self.ear.stop();
        self.take_in(now);
    }
}

impl SenseMic {
    fn finish_capture(&mut self, id: CaptureId, live: bool) {
        let now = (self.clock)();
        let Some(open) = self.open.iter_mut().find(|open| open.id == id && !open.stopped) else { return };
        // A second ask does not move the moment of the first.
        if open.asked.is_some() {
            return;
        }
        // What has come is read first, so that whether a word is on its way is told from the levels and the words as they are now.
        open.take_in(now);
        if open.over {
            return;
        }
        let quiet = if !live { SETTLED }
            else if open.shown.as_ref().is_some_and(|(text, _)| super::machine::quick_control(text)) { super::state::CONTROL_QUIET }
            else { super::state::LIVE_QUIET };
        if self.continuous && open.ear.sample_clock().is_some() {
            open.release(now);
            return;
        }
        match open.settled(now, quiet) {
            Some(still) => {
                info!("voice mic: last words asked for at once, the words have stood still for {} ms", still.as_millis());
                open.release(now);
            }
            None => open.asked = Some(now),
        }
    }


    pub(super) fn selected(language: String, cloud: Option<crate::config::voice_provider::CloudInput>) -> Self {
        let mut mic = Self::new(Senses::system());
        mic.selected = Some((language, cloud));
        mic
    }

    pub fn new(senses: Senses) -> SenseMic {
        SenseMic { continuous: false, session: None, senses, selected: None, duplex: None, processed: None, open: Vec::new(), watch: None, eyes: Vec::new(), asking: None, clock: Instant::now }
    }

    /// The same, whose microphone can be opened for its level alone with `watch`, and handed to the recognizer when a person is found in it. Nothing is opened until a conversation asks.
    #[cfg(any(target_os = "macos", test))]
    pub fn watching(self, watch: Watch) -> SenseMic {
        SenseMic { watch: Some(watch), ..self }
    }

    /// The same over a clock of a test's own, which time never goes by on but when the test says.
    #[cfg(test)]
    pub fn with_clock(senses: Senses, clock: fn() -> Instant) -> SenseMic {
        SenseMic { clock, ..SenseMic::new(senses) }
    }

    #[cfg(test)]
    pub(super) fn with_processed(self, input: Listen) -> Self {
        Self { processed: Some(input), ..self }
    }

    pub fn system() -> SenseMic {
        let mic = SenseMic::new(Senses::system());
        // Only the Mac has a way to open the microphone for its level alone, and to make the talk of it. Cutting in stays off until it was tried on real equipment (`barge::PROVEN`).
        #[cfg(target_os = "macos")]
        let mic = SenseMic { processed: Some(crate::speech::listen_for_interruptions), ..mic.watching(crate::speech::watch) };
        mic
    }

    fn local(&self) -> bool { self.continuous && matches!(self.selected, Some((_, None))) }

    fn segment(&mut self, language: &str, sink: crate::speech::Sink, watch: bool) -> Result<Box<dyn Ear>, String> {
        if self.session.is_none() { self.session = Some(crate::speech::call_session()?); }
        let language = crate::speech::local::catalogue::asked_language(language, || crate::host::system_languages().into_iter().next());
        let session = self.session.as_mut().ok_or_else(gone)?;
        let result = session.listen(&language, sink, watch);
        if result.is_err() { self.session = None; }
        result
    }

    fn listen(&mut self, id: CaptureId, language: &str, on_device: bool, input: Listen) -> Result<(), String> {
        let (sink, heard) = unbounded();
        let settings = settings(language, on_device);
        let ear = if self.local() { self.segment(language, sink, false) } else { match &self.selected {
            Some((_, Some(cloud))) => crate::speech::providers::listen_call(cloud, &settings, sink, self.continuous),
            Some((_, None)) => crate::speech::listen_local(&settings, sink),
            None => input(&settings, sink),
        } }?;
        self.open.push(Open::new(id, ear, heard));
        Ok(())
    }
}

impl Microphone for SenseMic {
    fn continuous(&mut self, enabled: bool) {
        self.continuous = enabled;
        if !enabled { self.session = None; }
    }

    fn local_recognition(&self) -> bool { self.local() }

    fn playback(&mut self) {
        if let Some(session) = &self.session { session.playback(); }
    }

    fn mute_input(&mut self, muted: bool) {
        if let Some(session) = &mut self.session { session.mute(muted); }
    }

    fn sample_clock(&self, id: CaptureId) -> Option<std::sync::Arc<crate::speech::local::ear::SampleClock>> {
        self.open.iter().find(|c| c.id == id)?.ear.sample_clock()
    }

    #[cfg(target_os = "macos")]
    fn audio_tap(&self, id: CaptureId, tap: super::realtime::Tap) {
        if let Some(open) = self.open.iter().find(|c| c.id == id) {
            open.ear.audio_tap(tap)
        } else if let Some(d) = self.duplex.as_ref().filter(|d| d.input.id == id) {
            d.input.ear.audio_tap(tap)
        }
    }

    fn language_changed(&mut self, language: &str) {
        if let Some((selected, _)) = &mut self.selected { language.clone_into(selected); }
    }

    fn access(&self) -> Access {
        match &self.selected {
            Some((_, Some(cloud))) => crate::speech::providers::cloud_access(cloud),
            Some((language, None)) => crate::speech::local_access(language),
            None => (self.senses.access)(),
        }
    }

    fn ask(&mut self) {
        if self.asking.is_some() {
            return;
        }
        let (sink, answer) = unbounded();
        if self.selected.is_some() { crate::speech::ask_microphone(sink) } else { (self.senses.ask)(sink) }
        self.asking = Some(answer);
    }

    fn open(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.listen(id, language, on_device, self.senses.listen)
    }

    fn open_processed(&mut self, id: CaptureId, language: &str, on_device: bool) -> Result<(), String> {
        self.listen(id, language, on_device, self.processed.unwrap_or(self.senses.listen))
    }

    fn processing(&self) -> Processing {
        // Never carry a previous engine's state across a stop, replacement or ambiguous overlap.
        let active = match (self.open.as_slice(), self.eyes.as_slice()) {
            ([], []) => self.duplex.as_ref().and_then(|d| d.input.ear.voice_processing())
                .or_else(|| self.session.as_ref().and_then(|session| session.processing())),
            ([talk], []) if !talk.stopped && !talk.over => talk.ear.voice_processing(),
            ([], [watch]) => watch.eye.voice_processing(),
            _ => None,
        };
        match active {
            Some(true) => Processing::On,
            Some(false) => Processing::Off,
            None => Processing::Unknown,
        }
    }

    fn can_watch(&self) -> bool {
        self.watch.is_some() || self.local()
    }

    fn watch(&mut self, id: CaptureId) -> Result<(), String> {
        if self.local() {
            // Isolated routes can adopt on onset. The same decoder already
            // owns the start of the word when the level detector fires.
            let language = self.selected.as_ref().map(|(lang, _)| lang.clone()).unwrap_or_default();
            if self.busy() { return Err(String::new()) }
            let (sink, heard) = unbounded();
            let ear = self.segment(&language, sink, true)?;
            self.duplex = Some(Duplex { input: Open::new(id, ear, heard), require_processing: false,
                reply: String::new(), latest: None, recognized: false, frames: 0, peak: 0.0 });
            return Ok(());
        }
        let Some(opener) = self.watch else { return Err(String::new()) };
        if self.eyes.iter().any(|seen| seen.id == id) {
            return Ok(());
        }
        // One watch at a time: a second microphone is never opened beside it.
        if self.busy() {
            return Err(String::new());
        }
        let (sink, heard) = unbounded();
        let eye = opener(sink)?;
        self.eyes.push(Watched { id, eye, heard });
        Ok(())
    }

    fn watch_reply(&mut self, id: CaptureId, language: &str, reply: &str) -> Result<(), String> {
        if self.busy() { return Err(String::new()) }
        // Only a watch without reference words can use a level-only
        // fallback. A known reply needs the local recognizer to verify it.
        let (sink, heard) = unbounded();
        let opened = if self.local() {
            self.segment(language, sink, true)
        } else {
            self.processed.ok_or_else(String::new).and_then(|listen| listen(&settings(language, true), sink))
        }
            .and_then(|ear| {
                if ear.voice_processing() == Some(true) { return Ok(ear) }
                ear.cancel();
                Err(String::new())
            });
        let ear = match opened {
            Ok(ear) => ear,
            Err(_) if reply.trim().is_empty() => return self.watch(id),
            Err(why) => return Err(why),
        };
        let mut input = Open::new(id, ear, heard);
        input.playback = Some(super::echo::Playback::new(reply));
        self.duplex = Some(Duplex { input, require_processing: true, reply: reply.into(), latest: None, recognized: false, frames: 0, peak: 0.0 });
        Ok(())
    }

    fn unwatch(&mut self, id: CaptureId) {
        if self.duplex.as_ref().is_some_and(|d| d.input.id == id) && let Some(d) = self.duplex.take() {
            info!("voice duplex: stopped frames={} peak={:.3}", d.frames, d.peak);
            d.input.ear.cancel();
        }
        if let Some(at) = self.eyes.iter().position(|seen| seen.id == id) {
            // Whatever it says after this has nowhere to go: its receiver is dropped with it.
            self.eyes.remove(at).eye.cancel();
        }
    }

    fn adopt(&mut self, watch: CaptureId, id: CaptureId, preroll: Duration, language: &str, on_device: bool) -> Result<(), String> {
        if self.duplex.as_ref().is_some_and(|d| d.input.id == watch) && let Some(mut d) = self.duplex.take() {
            // The recognizer can finalize or correct the offered partial
            // while the speaker stops. Only hand over its current words.
            let now = (self.clock)();
            let mut pending = Vec::new();
            if !on_device && !self.local() {
                d.input.ear.cancel();
                return Err(String::new());
            }
            if let Some(terminal) = d.drain(now, &mut pending, true) {
                d.input.ear.cancel();
                return Err(match terminal {
                    MicEvent::Heard(_, Heard::Failed(why)) => why,
                    _ => String::new(),
                });
            }
            for event in pending {
                if let MicEvent::Heard(_, level @ Heard::Level(_)) = event {
                    d.input.queue.push_back(level);
                }
            }
            info!("voice duplex: adopted frames={} speech={}", d.frames, d.latest.is_some());
            d.input.id = id;
            // The reply may have been stable for seconds. Start the endpoint
            // clock at handover and retain the actual speech levels for the tail.
            d.input.shown = None;
            if d.require_processing && d.latest.is_none() && !d.reply.is_empty() {
                d.input.pending_reply = Some(d.reply);
            }
            if let Some(words) = d.latest {
                if let Heard::Words(text) = &words {
                    d.input.shown = Some((text.clone(), now));
                }
                d.input.queue.push_back(words);
            }
            self.open.push(d.input);
            return Ok(());
        }
        let Some(at) = self.eyes.iter().position(|seen| seen.id == watch) else { return Err(String::new()) };
        // The microphone passes from the watch to the talk: what the watch heard that was not read is let go of with its receiver.
        let Watched { eye, .. } = self.eyes.remove(at);
        let (sink, heard) = unbounded();
        let ear = eye.adopt(preroll, &settings(language, on_device), sink)?;
        self.open.push(Open::new(id, ear, heard));
        Ok(())
    }

    fn stop(&mut self, id: CaptureId) { self.finish_capture(id, false) }

    fn stop_question(&mut self, id: CaptureId) {
        // The live endpoint already waited for quiet. Recheck both the
        // transcript and fresh levels before omitting the key-release tail.
        self.finish_capture(id, true)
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
        let now = (self.clock)();
        if let Some(session) = &mut self.session { session.poll(); }
        if let Some(duplex) = &mut self.duplex
            && let Some(terminal) = duplex.drain(now, &mut events, false)
        {
            // No level in this poll can hand over a dead watch. Release
            // the channel now, even if the driver already changed calls.
            let id = duplex.input.id;
            self.unwatch(id);
            events.clear();
            events.push(terminal);
        }
        // What has come is read first, so that the end of a talk is told from the sound that is heard now and not from the sound of a beat ago.
        for open in &mut self.open {
            open.take_in(now);
        }
        // A talk whose tail is over has its recognizer asked for its last words.
        for open in &mut self.open {
            let Some(asked) = open.asked else { continue };
            // A recognizer that said its last has nothing more to be asked for.
            if open.over || !open.tail_over(asked, now) {
                continue;
            }
            info!("voice mic: last words asked for after a tail of {} ms", now.saturating_duration_since(asked).as_millis());
            open.release(now);
        }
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
        for open in &mut self.open {
            // A queued final can set over in the same poll that the engine
            // stops. A dead stream cannot validate that final. A deliberately
            // stopped engine, in contrast, owns its finalization callbacks.
            if !open.stopped
                && open.queue.iter().any(|heard| matches!(heard, Heard::Said(_)))
                && let Some(why) = open.ear.lost()
            {
                open.ear.cancel();
                open.over = true;
                events.push(MicEvent::Lost(open.id, why));
                continue;
            }
            while let Some(heard) = open.queue.pop_front() {
                match heard {
                    Heard::Access(answer) => events.push(MicEvent::Access(answer)),
                    heard => events.push(MicEvent::Heard(open.id, heard)),
                }
            }
            // What the recognizer said before the microphone went is told first. A capture that is still listening and whose microphone went is told so, once, and let go of at once: it is not a
            // failure of the recognizer and not a quiet room, and nothing is opened in its place. One that was asked to stop is not asked: its last words are those of the sound that it had taken.
            if !open.over
                && open.asked.is_none()
                && !open.stopped
                && let Some(why) = open.ear.lost()
            {
                events.push(MicEvent::Lost(open.id, why));
                open.ear.cancel();
                open.over = true;
            }
        }
        // A capture that has said its last, or lost its microphone, is let go: its microphone closes with it.
        self.open.retain(|open| !open.over);
        // A microphone that is open for its level alone says how loud it is, and nothing else. When the system took it away it says so once and is let go of: nothing is opened in its place.
        let mut gone = Vec::new();
        for (at, seen) in self.eyes.iter_mut().enumerate() {
            let mut ended = None;
            loop {
                match seen.heard.try_recv() {
                    Ok(Heard::Level(level)) => events.push(MicEvent::Heard(seen.id, Heard::Level(level))),
                    Ok(Heard::Failed(why)) => {
                        ended = Some(MicEvent::Heard(seen.id, Heard::Failed(why)));
                        break;
                    }
                    // A watch has no recognizer: what else comes with its number is not something that it heard.
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Closed) => {
                        ended = Some(MicEvent::Heard(seen.id, Heard::Failed(String::new())));
                        break;
                    }
                }
            }
            if ended.is_none()
                && let Some(why) = seen.eye.lost()
            {
                ended = Some(MicEvent::Lost(seen.id, why));
            }
            if let Some(event) = ended {
                events.push(event);
                seen.eye.cancel();
                gone.push(at);
            }
        }
        for at in gone.into_iter().rev() {
            self.eyes.remove(at);
        }
        events
    }

    fn busy(&self) -> bool {
        self.duplex.is_some() || !self.open.is_empty() || !self.eyes.is_empty() || self.asking.is_some()
    }
}

/// What a talk listens by: a conversation keeps no sound (that is for a dictation that failed).
fn settings(language: &str, on_device: bool) -> Settings {
    #[cfg(not(any(target_os = "macos", windows, test)))]
    let _ = (language, on_device);
    Settings {
        #[cfg(any(target_os = "macos", windows, test))]
        language: language.to_string(),
        #[cfg(any(target_os = "macos", windows, test))]
        on_device,
        keep: None,
    }
}

#[cfg(test)]
mod interruptions;

#[cfg(test)]
mod tests {
    use super::super::state::Timing;
    use super::*;

    #[test]
    fn a_verified_pending_decoder_survives_the_cut_and_filters_late_playback() {
        struct Input(bool);
        impl Ear for Input {
            fn voice_processing(&self) -> Option<bool> { Some(self.0) }
            fn stop(&self) {}
            fn cancel(&self) {}
        }
        let call = super::super::Call::next();
        let watch = CaptureId::new(call, 1);
        let talk = CaptureId::new(call, 2);
        for verified in [false, true] {
            let mut mic = SenseMic::new(Senses {
                access: || Access::Ready, ask: |_| unreachable!(), listen: |_, _| unreachable!(),
            });
            let (sink, heard) = unbounded();
            let mut input = Open::new(watch, Box::new(Input(verified)), heard);
            input.playback = Some(super::super::echo::Playback::new("Build complete"));
            mic.duplex = Some(Duplex { input, require_processing: true, reply: "Build complete".into(),
                latest: None, recognized: false, frames: 3, peak: 0.6 });
            assert_eq!(mic.adopt(watch, talk, Duration::from_millis(650), "", true).is_ok(), verified);
            if verified {
                sink.unbounded_send(Heard::Words("Build complete".into())).unwrap();
                sink.unbounded_send(Heard::Said("Wait".into())).unwrap();
                assert_eq!(mic.poll(), vec![MicEvent::Heard(talk, Heard::Words(String::new())),
                    MicEvent::Heard(talk, Heard::Said("Wait".into()))]);
            }
        }
    }

    #[test]
    fn a_talk_that_waits_for_a_person_is_kept_open_for_a_small_part_of_the_time_that_the_last_words_have() {
        // That time is counted from the ask: a recognizer that is asked late is given up on with what was said before, and a part of a phrase is no phrase.
        let finalize = Timing::default().finalize;
        assert!(RELEASE_TAIL < MOST_TAIL && MOST_TAIL * 3 < finalize, "{RELEASE_TAIL:?} {MOST_TAIL:?} {finalize:?}");
    }

    // Live calls now finish on the endpoint. Manual input still needs
    // longer stability than the maximum key-release tail.
    #[test]
    fn live_quiet_covers_the_endpoint_without_shortening_manual_input() {
        use super::super::state::{Config, LIVE_QUIET};
        let timing = Config { hands_free: true, ..Default::default() }.for_system_call().timing;
        assert_eq!(LIVE_QUIET, timing.end_of_speech);
        assert_eq!(LIVE_QUIET, timing.grace);
        // Thinking pauses fit in live quiet. A manual release retains its own tail.
        assert_eq!(LIVE_QUIET, Duration::from_millis(1350));
        assert!(MOST_TAIL < LIVE_QUIET && LIVE_QUIET < SETTLED);
    }
}
