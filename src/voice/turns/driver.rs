//! The conversation as a window drives it: the order of it (`Machine`), the two devices, and the tap that tells the reply from what the Thread is told.
//!
//! The window owns one `Turns` and does five things with it:
//!
//! 1. calls `start` when the person asks for a conversation with the agent of a Thread, and `end` when they are done;
//! 2. hands it the key (`key_down`, `key_up`), the person's other asks (`listen`, `cancel`, `interrupt`, `pause`, `resume`, `resend`, `discard`, and the
//!    message that they put together: `edit`, `edited`, `send`) and the facts of the world (`focus`, `sleep`, `mic_taken`), as they happen;
//! 3. calls `observe` with what the Thread is now, at every change of it and about once a second, and `thread_event` with each event of the Thread
//!    (`chat::Event`) as the Thread takes it;
//! 4. calls `tick` while `wants_ticks` says so (about every 100 ms): the devices are asked what happened and time goes on;
//! 5. does what a call gives back: when it returns a `Submission`, hands the words to the Thread through the way that is apart from the composer
//!    (the Thread's normal validation, its permission paths and its record of the message as a turn of the person), and says what became of
//!    it with `submitted`. It never answers a question of the agent with them or touches the draft, and it never queues the words or steers a turn
//!    with them unless the `Submission` says `Delivery::Queue` or `Delivery::Steer`, which only the person's own press of `queue` or `steer` asks for.
//!
//! `snapshot` is what to draw. Nothing in here draws, waits or blocks.

use super::barge::Sound;
use log::info;
use super::ids::{Binding, CaptureId, Call, TurnId};
use super::machine::{Effect, Input, Machine};
use super::onset::Talking;
use super::pace::Pace;
use super::ports::{MicEvent, Microphone, Mute, Overhear, Routes, Speaker};
use super::press::Press;
use super::route::{NoRoutes, SystemRoutes};
use super::reply::{ReplyTap, Seen};
use super::state::{Config, Delivery, Look, Snapshot, Spoke, Submitted};
use crate::chat::Event;
use crate::speech::{Access, Heard};
use std::time::{Duration, Instant};

/// How long a microphone that is to be opened waits for a voice that can still be heard before it is not opened at all (`Speaker::audible`): the voice that was told to stop has stopped well within
/// this, and a voice that has not is not a thing to listen over.
const AUDIBLE_PATIENCE: Duration = Duration::from_millis(1500);

/// Words that a conversation hands to the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submission {
    /// The number of this message. The outcome and the reply are told by it, and a retry has another.
    pub turn: TurnId,
    pub text: String,
    /// Where it goes: a turn of its own, or (only where the person asked for it of words that were kept) beside the turn that is at work.
    pub delivery: Delivery,
    /// Set where the words are the one order to press a button of the window that the Thread was lent, and go to the host in place of the Thread: the window never hands them to the Thread, and tells what became of
    /// the press with `Turns::pressed`. Nothing is told with `submitted` for it.
    pub press: Option<Press>,
}

/// Why a conversation was not begun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The Thread takes no typed words.
    NoText,
    /// The Thread is not the one that the conversation was asked for (the look says another binding).
    Target,
}

/// What the levels of the open talk say of when a person's sound began in it, so that the ears can be told before any word comes (`Overhear::spoke`): once for each utterance.
struct Voiced {
    capture: CaptureId,
    talking: Talking,
    told: bool,
}

pub struct Turns {
    #[cfg(windows)]
    pending_voice: Option<crate::config::VoiceConfig>,
    mic: Box<dyn Microphone>,
    revoked: bool,
    pub(super) input: super::route::Selection,
    speaker: Box<dyn Speaker>,
    routes: Box<dyn Routes>,
    tap: ReplyTap,
    machine: Option<Machine>,
    language: String,
    on_device: bool,
    /// Captures that the conversation asked to open while the voice could still be heard, with when they were asked: each is opened the moment the voice is quiet, and none while it is not.
    parked: Vec<(CaptureId, Instant)>,
    /// What hears the person's words before the conversation takes them, for as long as this conversation is (`overhear`).
    ears: Option<Box<dyn Overhear>>,
    /// The sound of the talk that is listened to, as far as the ears have been told of it.
    voiced: Option<Voiced>,
    /// How long the turn that went last took, in numbers (`pace`), and the last words of the person that it is counted from, as they were last seen of the open talk.
    pace: Pace,
    spoke: Option<Instant>,
}

impl Turns {
    pub fn new(mic: Box<dyn Microphone>, speaker: Box<dyn Speaker>) -> Turns {
        Turns {
            #[cfg(windows)]
            pending_voice: None,
            mic, revoked: false, input: Default::default(), speaker, routes: Box::new(NoRoutes), tap: ReplyTap::new(), machine: None, language: String::new(), on_device: true, parked: Vec::new(), ears: None, voiced: None, pace: Pace::default(), spoke: None }
    }

    /// A conversation by the system's own microphone and recognizer, and, where the build has one, its voice.
    pub fn system() -> Turns {
        let mut turns = Turns::new(super::mic::system(), super::speak::system()).with_routes(Box::new(SystemRoutes));
        turns.input = super::route::Selection::system();
        turns
    }

    /// Change the microphone without replacing the call, speaker, unsent message or route monitor.
    pub(crate) fn select_input(&mut self, provider: crate::speech::providers::Provider, language: String,
        cloud: Option<&crate::config::voice_provider::CloudInput>, online: bool) -> bool {
        use crate::speech::providers::Provider;
        if self.mic.busy() || !provider.selectable_input(cloud) { return false }
        self.mic = match provider {
            Provider::System => super::mic::system(),
            Provider::Parakeet => Box::new(super::mic::SenseMic::selected(language, None)),
            Provider::External(_) => Box::new(super::mic::SenseMic::selected(language, cloud.cloned())),
            _ => return false,
        };
        self.revoked = false;
        self.mic.allow_online(online);
        self.input.select();
        true
    }

    /// The conversation is told where the voice goes by `routes`. Without it the route is not known, which is no claim either way (`Route::Unknown`).
    /// Enable spoken questions separately from the Thread's own replies.
    pub(crate) fn conversation(&mut self, port: u16, model: &str) {
        if let Some(machine) = &mut self.machine {
            machine.conversation(port, model);
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn reply_voice(&mut self, voice: &crate::config::VoiceConfig) {
        self.speaker.call_voice(voice);
        // Windows supplies the route before start. A selected, unsupported
        // destination must refuse there too, before any transcript can escape.
        #[cfg(windows)]
        { self.pending_voice = Some(voice.clone()); }
        if self.machine.as_mut().is_some_and(|machine| machine.audio_target(voice)) {
            self.pause(Instant::now());
        }
    }

    pub fn with_routes(mut self, routes: Box<dyn Routes>) -> Turns {
        self.routes = routes;
        self
    }

    /// The sound path now: where the voice goes, what the open capture says is done to its sound, and whether the microphone can be watched. It asks the system and
    /// opens nothing. What it comes to is `barge::decide`'s, and the conversation is not told it unless the person asked to cut in by speaking.
    pub fn sound(&mut self) -> Sound {
        Sound { route: self.routes.route(), processing: self.mic.processing(), watch: self.mic.can_watch() }
    }

    /// The person's informed yes to the system's online recognition (Windows' online dictation), or the taking back of it. It is held by the microphone for as long as this conversation's
    /// devices are, and nothing is heard through a service that is not on this computer before it is given.
    pub fn allow_online(&mut self, yes: bool) {
        self.mic.allow_online(yes);
    }

    /// What hears the words of the person before the conversation takes them (`Overhear`), for as long as this conversation is: it is let go of when the conversation ends, and one that is
    /// not begun has none. The words that it takes are not a message, and nothing is told of them.
    pub fn overhear(&mut self, ears: Option<Box<dyn Overhear>>) {
        self.ears = ears;
    }

    /// A conversation with no voice: replies are shown and not read.
    pub fn silent(mic: Box<dyn Microphone>) -> Turns {
        Turns::new(mic, Box::new(Mute))
    }

    /// Begins a conversation tied to `binding`, which `look` must say is what the Thread is now. One that is going is ended first: the new one has
    /// nothing of it.
    pub fn start(&mut self, binding: Binding, config: Config, look: Look, now: Instant) -> Result<Call, Refused> {
        if !look.facts.takes_text {
            return Err(Refused::NoText);
        }
        if look.binding.as_ref() != Some(&binding) {
            return Err(Refused::Target);
        }
        self.end(now);
        self.input.select();
        self.parked.clear();
        self.pace = Pace::default();
        self.spoke = None;
        let call = Call::next();
        self.language = config.language.clone();
        self.on_device = config.on_device;
        let mut machine = Machine::new(call, binding, config, now);
        #[cfg(windows)]
        if let Some(voice) = self.pending_voice.take() { machine.audio_target(&voice); }
        let _ = machine.step(Input::Look(look), now);
        self.machine = Some(machine);
        self.speaker.prepare();
        Ok(call)
    }

    /// Ends the conversation that is going, whatever it was doing: the microphone closes, the voice stops, the reply is no longer waited for.
    pub fn end(&mut self, now: Instant) {
        self.run([Input::End], now);
        self.input.disconnect();
        self.tap.disarm();
        self.machine = None;
        self.parked.clear();
        self.ears = None;
        self.voiced = None;
    }

    /// The window is closing or quitting.
    pub fn quit(&mut self, now: Instant) {
        self.run([Input::Quit], now);
        self.input.disconnect();
        self.tap.disarm();
        self.machine = None;
        self.parked.clear();
        self.ears = None;
        self.voiced = None;
    }

    pub fn active(&self) -> bool {
        self.machine.is_some()
    }

    pub fn call(&self) -> Option<Call> {
        self.machine.as_ref().map(Machine::call)
    }

    pub fn binding(&self) -> Option<&Binding> {
        self.machine.as_ref().map(Machine::binding)
    }

    pub fn snapshot(&self, now: Instant) -> Option<Snapshot> {
        self.machine.as_ref().map(|machine| machine.snapshot(now))
    }

    /// What the end of this conversation would take away: the message that the person put together and did not send, and the words that were refused and wait for them (`Machine::unsent`).
    /// It has to be asked BEFORE `end` or `quit`, which let go of them; after either there is no conversation to ask.
    pub fn unsent(&self) -> Option<String> {
        self.machine.as_ref().and_then(Machine::unsent)
    }

    /// Callbacks that were let go of for naming what is not open (tests and logs).
    pub fn ignored(&self) -> u32 {
        self.machine.as_ref().map_or(0, Machine::ignored)
    }

    /// Whether `tick` has anything to do: time passes for the conversation, or a device may have something to say.
    pub fn wants_ticks(&self) -> bool {
        self.machine.as_ref().is_some_and(|machine| machine.wants_ticks() || self.mic.busy() || self.speaker.busy() || !self.parked.is_empty())
    }

    // The person.

    pub fn key_down(&mut self, repeat: bool, composing: bool, now: Instant) -> Option<Submission> {
        if !repeat && !composing && self.machine.as_ref().is_some_and(|m| m.mode() == super::Mode::PushToTalk && m.open_capture().is_none() && m.watching().is_none()) {
            self.input.select();
        }
        self.run([Input::KeyDown { repeat, composing }], now)
    }

    pub fn key_up(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::KeyUp], now)
    }

    pub fn listen(&mut self, now: Instant) -> Option<Submission> {
        if self.machine.as_ref().is_some_and(|m| m.phase() == super::Phase::Idle && m.mode() == super::Mode::HandsFree)
            && self.snapshot(now).is_some_and(|s| !s.armed)
        {
            self.input.select();
        }
        self.run([Input::Listen], now)
    }

    pub fn cancel(&mut self, now: Instant) -> Option<Submission> {
        // The hands-free capsule and floating bar are mute switches. Keep
        // the rearm policy independent of their explicit off state.
        if self.machine.as_ref().is_some_and(|m| m.live_call()
            && !matches!(m.phase(), super::Phase::Paused(_) | super::Phase::Ended(_) | super::Phase::Editing))
        {
            return self.mute(true, now);
        }
        self.run([Input::Cancel], now)
    }

    /// Stops the voice. The agent is not touched.
    pub fn interrupt(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Interrupt], now)
    }

    pub fn mute(&mut self, on: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Mute(on)], now)
    }

    pub fn hands_free(&mut self, on: bool, now: Instant) -> Option<Submission> {
        self.run([Input::HandsFree(on)], now)
    }

    pub fn pause(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Pause], now)
    }

    pub fn resume(&mut self, now: Instant) -> Option<Submission> {
        if self.machine.as_ref().is_some_and(|m| matches!(m.phase(), super::Phase::Paused(_))) {
            self.input.select();
        }
        self.run([Input::Resume], now)
    }

    /// Hands the words that were kept to the Thread again, as a message with a number of its own. Only for the person to ask.
    pub fn resend(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Resend], now)
    }

    pub fn discard(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Discard], now)
    }

    /// Hands the words that were kept for an agent at work to the Thread to wait behind its turn. Only for the person to ask, and only where `Snapshot::kept_ways` offered it.
    pub fn queue(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Queue], now)
    }

    /// Hands the words that were kept for an agent at work to the Thread to go into its turn. Only for the person to ask, and only where `Snapshot::kept_ways` offered it.
    pub fn steer(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Steer], now)
    }

    /// The person takes the message into their own hands: what is being said, waits to go or was kept is text that they can write in, and nothing goes until `send`.
    pub fn edit(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Edit], now)
    }

    /// What the field of the message holds now: its text, the caret in it (bytes) and whether letters of an input method are marked in it.
    pub fn edited(&mut self, text: &str, caret: usize, composing: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Edited { text: text.to_string(), caret, composing }], now)
    }

    /// The person sends the message that they put together. Only for the person to ask.
    pub fn send(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Send], now)
    }

    /// The language that the conversation listens in and says its replies by, from the next talk and the next reply on: a talk that is open is not changed under the person.
    pub fn set_language(&mut self, language: String) {
        self.mic.language_changed(&language);
        self.language = language;
    }

    /// The language used by the speaker for the next answer.
    pub(crate) fn reply_language(&self) -> &str {
        &self.language
    }

    /// Use the active route when deciding whether a sample is available.
    pub(crate) fn local_service(&self) -> bool {
        self.speaker.local_service()
    }

    /// Whether the voice may be heard now without taking anything from the person (`Machine::can_sample`).
    pub fn can_sample(&self) -> bool {
        self.machine.as_ref().is_some_and(Machine::can_sample)
    }

    /// The person asked to hear the voice: `words` are said as a reply is, with the choice of voice and pace that the process holds now (`set_preferences`), the microphone shut and what it
    /// would hear of them let go of. Nothing is sent and no agent is asked. Where the person's own words are in the making nothing is said and the person is told so (`Notice::SampleWaits`);
    /// whether it is being said is the answer.
    pub fn sample(&mut self, words: &str, now: Instant) -> bool {
        let said = self.can_sample() && !words.trim().is_empty();
        // The voice that was chosen says the sentence whatever its language (`run`, where it is asked to speak), and nothing else that the sentence sets going.
        self.run([Input::Sample { text: words.to_string() }], now);
        said
    }

    // The world.

    /// The window is, or is not, the one in front in the app that is in front.
    pub fn focus(&mut self, active: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Focus(active)], now)
    }

    /// The person is, or is not, in the app that the screen was handed to, with the strip that says so up. It is no focus: it lets a call that stands still read a reply to them, and opens nothing.
    pub fn attend(&mut self, on: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Attend(on)], now)
    }

    pub fn sleep(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Sleep], now)
    }

    pub fn wake(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Wake], now)
    }

    /// Ordinary dictation has the microphone, or has let go of it.
    pub fn mic_taken(&mut self, taken: bool, now: Instant) -> Option<Submission> {
        self.run([Input::MicTaken(taken)], now)
    }

    /// After the cloud configuration is revoked, even Resume must wait for an explicit input choice.
    pub(crate) fn revoke_input(&mut self, now: Instant) {
        self.revoked = true;
        self.mic_lost(tr!("Voice input changed. Check the provider and try again.").into(), now);
    }

    /// The microphone was taken away from an open capture or a watch (a device was unplugged, the input changed).
    pub fn mic_lost(&mut self, why: String, now: Instant) {
        let Some(capture) = self.machine.as_ref().and_then(|machine| machine.open_capture().or_else(|| machine.watching())) else { return };
        self.run([Input::MicLost { capture, why }], now);
    }

    // The Thread.

    /// The Thread was closed, or carried out of the window: the conversation is over, the microphone is let go of and the voice stops. What it was is kept to be shown
    /// until `end` is called, which puts the panel away.
    pub fn thread_closed(&mut self, now: Instant) -> Option<Submission> {
        let out = self.run([Input::ThreadClosed], now);
        self.tap.disarm();
        out
    }

    /// What the Thread is now. Said at every change of it, and about once a second.
    pub fn observe(&mut self, look: Look, now: Instant) -> Option<Submission> {
        self.run([Input::Look(look)], now)
    }

    /// A helper of the Thread's own agent has something to tell the person: a question that waits on the screen, or its end (`Input::Announce`). It is said aloud once, when nothing else is
    /// going on, and let go of when it can no longer be true. `key` names the event, so that the same one told twice is one.
    pub fn announce(&mut self, key: u64, text: String, now: Instant) -> Option<Submission> {
        self.run([Input::Announce { key, text }], now)
    }

    /// One event of the Thread `thread`, as the Thread takes it. An event of another Thread is let go of.
    pub fn thread_event(&mut self, thread: u64, event: &Event, now: Instant) -> Option<Submission> {
        let Some(machine) = &self.machine else { return None };
        if machine.binding().thread != thread {
            return None;
        }
        let seen = match machine.stream_limit() {
            Some(most) => self.tap.observe_live(event, most),
            None => self.tap.observe(event),
        };
        if matches!(event, Event::Said { .. }) {
            self.pace.told(now);
        }
        // The first phrase of a reply that is told ahead of the end of the turn is a reply ready to be read: what is counted from here is how soon the voice is asked for it.
        if seen.iter().any(|seen| matches!(seen, Seen::Replied { .. } | Seen::Early { .. })) {
            self.pace.ready(now);
        }
        self.run(seen.into_iter().map(Input::Saw), now)
    }

    /// What became of the words that a `Submission` carried.
    pub fn submitted(&mut self, turn: TurnId, outcome: Submitted, now: Instant) -> Option<Submission> {
        self.run([Input::Sent { turn, outcome }], now)
    }

    /// What became of the press that a `Submission` carried (`Submission::press`), in the words that the window tells the person: said once, as the answer to what they asked, and the call listens after it. None
    /// says nothing. What comes for a press that was given up (the window sets `Press::cancelled` too, which it is told of by the flag) is let go of.
    pub fn pressed(&mut self, turn: TurnId, said: Option<String>, now: Instant) -> Option<Submission> {
        self.run([Input::Pressed { turn, said }], now)
    }

    /// Asks the devices what happened and lets time go on.
    pub fn tick(&mut self, now: Instant) -> Option<Submission> {
        if self.machine.is_none() {
            return None;
        }
        let mut inputs: Vec<Input> = Vec::new();
        // The route comes first: a headset that was pulled out is known before what the microphone then heard of the voice.
        if self.machine.as_ref().is_some_and(Machine::wants_sound) {
            let sound = self.sound();
            inputs.push(Input::Sound(sound));
        }
        // A microphone that waits for the voice to go quiet is opened the moment it has, and given up on if the voice does not.
        for (id, since) in std::mem::take(&mut self.parked) {
            if !self.speaker.audible() {
                inputs.extend(self.begin_capture(id));
            } else if now.saturating_duration_since(since) >= AUDIBLE_PATIENCE {
                inputs.push(Input::OpenFailed { capture: id, why: tr!("The voice is still speaking, so the microphone was not opened").to_string() });
            } else {
                self.parked.push((id, since));
            }
        }
        let active = self.machine.as_ref().and_then(|m| m.open_capture().or_else(|| m.watching()));
        for event in super::mic::poll_selected(&mut self.input, self.mic.as_mut(), active) {
            inputs.push(match event {
                MicEvent::Heard(capture, heard) => Input::Heard { capture, heard },
                MicEvent::Access(answer) => Input::Access(answer),
                MicEvent::Interruption(id) => Input::Interruption(id),
                MicEvent::Lost(capture, why) => Input::MicLost { capture, why },
            });
        }
        for (speech, at) in self.speaker.began() {
            self.pace.began(speech, at);
        }
        for (speech, how) in self.speaker.poll() {
            inputs.push(Input::Spoke { speech, how });
        }
        inputs.push(Input::Tick);
        self.run(inputs, now)
    }

    /// What the recognizer said, after what hears the person has heard it: the words so far of the talk that is listened to, and its last words, which are not the conversation's when they
    /// were taken. Words of any other opening, and words that are not words, are the conversation's to tell apart as they always were. The levels of that talk's microphone are read for the moment a
    /// person's sound began in it, which the ears are told before any word comes: the recognizer is slow, and a last word that has no word before it says nothing of when it began.
    fn overheard(&mut self, capture: CaptureId, heard: Heard, now: Instant) -> Input {
        let talk = self.machine.as_ref().is_some_and(|machine| {
            !machine.realtime_selected() && machine.accepts_audio(capture) && match &heard {
                Heard::Words(text) | Heard::Said(text) => !machine.playback_copy(capture, text, now),
                _ => true,
            }
        });
        if let (true, Some(ears)) = (talk, self.ears.as_mut()) {
            match &heard {
                Heard::Level(level) => {
                    if self.voiced.as_ref().is_none_or(|voiced| voiced.capture != capture) {
                        self.voiced = Some(Voiced { capture, talking: Talking::default(), told: false });
                    }
                    if let Some(voiced) = self.voiced.as_mut() {
                        let guarding = self.machine.as_ref().is_some_and(|m| m.guarding_work());
                        voiced.talking.feed(if guarding { *level * 3.0 } else { *level }, now);
                        if !voiced.told && voiced.talking.speaking(now) {
                            voiced.told = true;
                            ears.spoke(capture);
                        }
                    }
                }
                #[cfg(target_os = "macos")]
                Heard::Words(_) | Heard::Said(_) if self.machine.as_ref().is_some_and(|m| m.audio.unverified == Some(capture)) => {}
                // Call controls belong to the call even over a shared window.
                Heard::Words(words) | Heard::Said(words) if super::machine::spoken_hang_up(words) => {}
                Heard::Words(words) => ears.partial(capture, words),
                Heard::Said(words) => {
                    // The last words end the utterance: the sound that comes next is a new one, and is told afresh.
                    self.voiced = None;
                    if ears.said(capture, words) {
                        return Input::Overheard { capture, interrupt: crate::screen::attended_voice::interrupts_reply(words) };
                    }
                }
                _ => {}
            }
        }
        Input::Heard { capture, heard }
    }

    /// Opens the microphone for capture `id`, as the system lets it, and says what follows from it where it does not open: the system's question, or why it cannot be.
    fn begin_capture(&mut self, id: CaptureId) -> Option<Input> {
        if self.revoked {
            return Some(Input::MicLost { capture: id, why: tr!("Voice input changed. Check the provider and try again.").into() });
        }
        match self.mic.access() {
            Access::Ready => {
                if !self.input.check() {
                    return Some(Input::MicLost { capture: id, why: super::mic::gone() });
                }
                // The sound of the talk begins from here, and not from when the key was pressed or the voice went quiet: the ears are told, before any word of it, that it is no older.
                if let Some(ears) = self.ears.as_mut() {
                    ears.opened(id, Duration::ZERO);
                }
                let opened = if self.machine.as_ref().is_some_and(Machine::process_regular_input) {
                    self.mic.open_processed(id, &self.language, self.on_device)
                } else {
                    self.mic.open(id, &self.language, self.on_device)
                };
                // The default may change while the native stream starts.
                if opened.is_ok() && !self.input.check() {
                    self.mic.cancel(id);
                    return Some(Input::MicLost { capture: id, why: super::mic::gone() });
                }
                #[cfg(target_os = "macos")]
                if opened.is_ok() && self.on_device && let Some(m) = self.machine.as_mut()
                    && m.realtime_selected() && m.audio.endpoint.is_some()
                {
                    let tap = super::realtime::Tap::default();
                    self.mic.audio_tap(id, tap.clone());
                    m.audio.attach(id, tap);
                }
                opened.err().map(|why| Input::OpenFailed { capture: id, why })
            }
            Access::Undecided => {
                self.mic.ask();
                Some(Input::AccessAsked { capture: id })
            }
            Access::Refused(why) => Some(Input::Refused { capture: id, why }),
        }
    }

    /// Takes capture `id` off the list of those that wait for the voice to go quiet, and says whether it was on it.
    fn unpark(&mut self, id: CaptureId) -> bool {
        let before = self.parked.len();
        self.parked.retain(|(parked, _)| *parked != id);
        self.parked.len() != before
    }

    /// Feeds inputs to the conversation and does what it asks for, which may ask for more inputs (a microphone that cannot be opened). The one
    /// message that may come out of it is returned: a conversation never has two at once.
    fn run(&mut self, inputs: impl IntoIterator<Item = Input>, now: Instant) -> Option<Submission> {
        let mut queue: std::collections::VecDeque<Input> = inputs.into_iter().collect();
        let mut out = None;
        // The voice could not be begun: the microphone is not opened to listen for a person over a voice that is not said.
        let mut voiceless = false;
        while let Some(input) = queue.pop_front() {
            // Dispatch in capture order. An earlier event in this very poll
            // can seal the recognizer, change the route or cancel the talk.
            let input = match input {
                Input::Heard { capture, heard: Heard::Level(level) }
                    if self.machine.as_ref().and_then(Machine::watching) == Some(capture) =>
                {
                    // Only adjacent levels of the same watch. A terminal event or
                    // a binding change must be dispatched in its original position.
                    let mut levels = vec![level];
                    while let Some(Input::Heard { capture: id, heard: Heard::Level(next) }) = queue.front() {
                        if *id != capture {
                            break;
                        }
                        levels.push(*next);
                        queue.pop_front();
                    }
                    // A watch that ended in this poll has already released
                    // its device. Never interrupt playback to adopt a dead input.
                    if matches!(queue.front(), Some(Input::MicLost { capture: id, .. }
                        | Input::Heard { capture: id, heard: Heard::Failed(_) }) if *id == capture)
                    {
                        continue;
                    }
                    Input::WatchLevels { capture, levels }
                }
                Input::Heard { capture, heard } => self.overheard(capture, heard, now),
                other => other,
            };
            let Some(machine) = self.machine.as_mut() else { break };
            if let Input::Mute(on) = &input { self.mic.mute_input(*on); }
            if matches!(input, Input::Tick) {
                let active = machine.open_capture();
                machine.local_clock(active.and_then(|id| self.mic.sample_clock(id).map(|clock| (id, clock))));
            }
            let effects = machine.step(input, now);
            let continuous = machine.continuous_input();
            if continuous { self.mic.continuous(true); }
            // The end of what the person said is read while the talk is open: the effects below may be its end, and it is gone by then. A talk that ended without sending leaves nothing to count from.
            match machine.spoke_until() {
                Some(at) => self.spoke = Some(at),
                None if !machine.has_a_talk() && !effects.iter().any(|effect| matches!(effect, Effect::Submit { .. })) => self.spoke = None,
                None => {}
            }
            for effect in effects {
                match effect {
                    Effect::Open { id } => {
                        // The microphone is never opened while the voice can be heard: on a system that cannot take its own voice out of what the microphone hears, that would be the voice being
                        // recognized as the person. It is opened as soon as the voice is quiet (`tick`).
                        if self.speaker.audible() {
                            self.parked.push((id, now));
                        } else {
                            queue.extend(self.begin_capture(id));
                        }
                    }
                    Effect::Stop(id) => {
                        // A capture that was never opened has no last words to give: it ends as one that heard nothing.
                        if self.unpark(id) {
                            queue.push_back(Input::Unheard { capture: id });
                        } else if self.machine.as_ref().is_some_and(|m| m.settled_question(id)) {
                            self.mic.stop_question(id);
                        } else {
                            self.mic.stop(id);
                        }
                    }
                    Effect::Cancel(id) => {
                        self.unpark(id);
                        self.mic.cancel(id);
                    }
                    Effect::Submit { turn, text } => {
                        // Armed before the words leave, so that nothing the Thread says of them can come first.
                        self.tap.arm(turn, &text);
                        self.pace.sent(self.spoke.take(), now);
                        out = Some(Submission { turn, text, delivery: Delivery::Turn, press: None });
                    }
                    Effect::Press { turn, text, press } => {
                        // Nothing goes to the Thread, so no reply is tapped for, and no turn of the pace is begun: what the host comes to is no reply of the agent.
                        out = Some(Submission { turn, text, delivery: Delivery::Turn, press: Some(press) });
                    }
                    Effect::HandOver { turn, text, delivery, tracked } => {
                        // The reply of a message that is waited for already stays the one that is: words handed over beside its turn do not take the tap from it.
                        if tracked {
                            self.tap.arm(turn, &text);
                        }
                        out = Some(Submission { turn, text, delivery, press: None });
                    }
                    #[cfg(target_os = "macos")]
                    Effect::Realtime(id) => {
                        if let Some(m) = self.machine.as_mut() && m.audio.commit(id).is_none() {
                            queue.push_front(Input::RealtimeFailed(id));
                        }
                    }
                    Effect::Speak { id, text } => {
                        self.mic.playback();
                        voiceless = false;
                        // The sentence that a person asked to hear the voice by is said by the voice that was chosen whatever its language, as the Settings' own sample is: it is that voice that is
                        // heard, not what the Mac would pick for the sentence. It is so for its own speech alone and the process is put back as it was at once: a sentence that cannot be said
                        // is followed in this very run by the reply that was put aside for it, and that reply is read by the language that it is in.
                        let chosen = self.machine.as_ref().is_some_and(|machine| machine.says_a_sample(id)).then(super::speak::preferences);
                        if self.machine.as_ref().is_some_and(|machine| machine.says_a_reply(id)) {
                            self.pace.queued(id, now);
                        }
                        if let Some(chosen) = &chosen {
                            super::speak::set_preferences(super::speak::Prefs { anywhere: true, ..chosen.clone() });
                        }
                        let said = self.speaker.speak(id, &text, &self.language);
                        if let Some(chosen) = chosen {
                            super::speak::set_preferences(chosen);
                        }
                        if let Err(why) = said {
                            if let Some(machine) = self.machine.as_mut() {
                                machine.sample_refused(id);
                            }
                            voiceless = true;
                            queue.push_back(Input::Spoke { speech: id, how: Spoke::Failed(why) });
                        }
                    }
                    Effect::Silence(id) => {
                        self.speaker.stop(id)
                    }
                    Effect::Disarm => self.tap.disarm(),
                    // A watch never asks the person: the question is for a talk that they began. Where the system was not asked yet, or said no, there is no watch.
                    Effect::Watch { .. } if voiceless => {}
                    Effect::Watch { id } => match self.mic.access() {
                        Access::Ready => {
                            if !self.input.check() {
                                queue.push_back(Input::MicLost { capture: id, why: super::mic::gone() });
                                continue;
                            }
                            let reply = self.machine.as_ref().and_then(Machine::duplex_reply).filter(|_| self.on_device || self.mic.local_recognition());
                            let start = match reply {
                                Some(text) => self.mic.watch_reply(id, &self.language, text),
                                None => self.mic.watch(id),
                            };
                            if let Err(why) = start {
                                queue.push_back(Input::OpenFailed { capture: id, why });
                            } else if !self.input.check() {
                                self.mic.unwatch(id);
                                queue.push_back(Input::MicLost { capture: id, why: super::mic::gone() });
                            } else if self.machine.as_ref().is_some_and(|m| m.measuring_speakers()) {
                                if reply.is_some_and(|text| !text.trim().is_empty()) && let Some(m) = self.machine.as_mut() {
                                    m.require_watch_words(id);
                                }
                                #[cfg(target_os = "macos")]
                                if self.on_device && let Some(m) = self.machine.as_mut() && m.realtime_selected() && m.audio.endpoint.is_some() {
                                    let tap = super::realtime::Tap::default();
                                    self.mic.audio_tap(id, tap.clone());
                                    m.audio.watch = Some((id, tap));
                                }
                                let actual = self.sound();
                                info!("route={:?} processing={:?}", actual.route, actual.processing);
                                queue.push_front(Input::Sound(actual));
                            }
                        }
                        Access::Undecided => queue.push_back(Input::OpenFailed { capture: id, why: String::new() }),
                        Access::Refused(why) => queue.push_back(Input::OpenFailed { capture: id, why }),
                    },
                    Effect::Unwatch(id) => {
                        #[cfg(target_os = "macos")]
                        if let Some(m) = self.machine.as_mut() { m.audio.watch = None; }
                        self.mic.unwatch(id)
                    }
                    Effect::Adopt { watch, id, preroll } => {
                        if !self.input.check() {
                            self.mic.unwatch(watch);
                            queue.push_back(Input::MicLost { capture: id, why: super::mic::gone() });
                            continue;
                        }
                        // The talk has the sound from `preroll` before now, which is where its words may begin.
                        if let Some(ears) = self.ears.as_mut() {
                            ears.opened(id, preroll);
                            // The cut itself established speech. Hold a pending window action before
                            // adoption can block or fail, without waiting for another loud syllable.
                            ears.spoke(id);
                            self.voiced = Some(Voiced { capture: id, talking: Talking::default(), told: true });
                        }
                        if let Err(why) = self.mic.adopt(watch, id, preroll, &self.language, self.on_device) {
                            queue.push_back(Input::OpenFailed { capture: id, why });
                        } else {
                            #[cfg(target_os = "macos")]
                            if let Some(m) = self.machine.as_mut() && m.realtime_selected() {
                                let tap = match m.audio.watch.take().filter(|(old, _)| *old == watch) {
                                    Some((_, tap)) => { tap.adopt(preroll); tap }
                                    None => super::realtime::Tap::default(),
                                };
                                self.mic.audio_tap(id, tap.clone());
                                m.audio.attach(id, tap);
                            }
                            info!("voice interruption adopted preroll_ms={}", preroll.as_millis());
                        }
                    }
                }
            }
            if !continuous { self.mic.continuous(false); }
        }
        if let Some((id, next)) = self.machine.as_ref().and_then(Machine::next_sentence) {
            self.speaker.prefetch(id, next, &self.language);
        } else {
            self.speaker.discard_prefetch();
        }
        out
    }

    /// What was counted of the turn that went last (`pace`).
    #[cfg(test)]
    pub(super) fn pace(&self) -> super::pace::Gaps {
        self.pace.gaps()
    }
}

impl Drop for Turns {
    /// A conversation that is dropped lets go of the microphone and the voice.
    fn drop(&mut self) {
        let _ = self.run([Input::Quit], Instant::now());
    }
}
