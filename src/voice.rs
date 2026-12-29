//! Dictation as the window has it: the key, the microphone, the pill on the
//! screen, and the words that are to go to a pane. The order of things is
//! [`Dictation`]'s; this does what it asks for.

use crate::config::VoiceConfig;
use crate::speech::providers::{self, Provider};
use crate::dictation::again::{Local, System};
use crate::dictation::keep::{Failed, Finish, Moment, Run, Sound, Tap, retryable};
use crate::dictation::{Bar, Caption, Dictation, Effect, FINISH, FINISH_PHRASES, Input, Stage};
use crate::speech::{self, Access, Ear, Heard, Settings, Sink};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long what was typed stays on the screen, and how long a trouble does.
const TYPED_SHOWN: Duration = Duration::from_millis(1600);
const TROUBLE_SHOWN: Duration = Duration::from_secs(4);
/// How many of the microphone's last levels the live chart over a Thread's field keeps: two seconds of them, as `speech` gives some fifteen a second.
const LEVELS: usize = 30;
/// From this loudness (of 1) the microphone is taken to hear a person talk and not a room: where the recognizer on this computer cuts its phrases (`speech::local::audio::Cut::speech_from`, 300 of the 8000
/// that a level is reckoned on), and a little over.
const SPEAKING: f32 = 0.04;

/// Starts listening: the ear, or why there is none.
pub type Listen = fn(&Settings, Sink) -> Result<Box<dyn Ear>, String>;

/// What it takes from the system: whether it may listen, to ask, and to listen.
/// (Tests put their own in.)
#[derive(Clone, Copy)]
pub struct Senses {
    pub access: fn() -> Access,
    pub ask: fn(Sink),
    pub listen: Listen,
}

impl Senses {
    pub fn system() -> Senses {
        Senses {
            access: speech::access,
            ask: speech::ask,
            listen: speech::listen,
        }
    }
}

/// What it takes from the system where the person chose the recognizer on this computer (`[voice] recognizer`): whether a talk in a language can begin (the recognizer is in place and the microphone is
/// allowed), to ask for the microphone, and to listen. The speech recognition of the system is none of it, and the system's recognizer is never asked in its place. (Tests put their own in.)
#[derive(Clone, Copy)]
pub struct LocalSenses {
    pub access: fn(&str) -> Access,
    pub ask: fn(Sink),
    pub listen: Listen,
}

impl LocalSenses {
    pub fn system() -> LocalSenses {
        LocalSenses { access: speech::local_access, ask: speech::ask_microphone, listen: speech::listen_local }
    }
}

pub struct Voice {
    config: VoiceConfig,
    senses: Senses,
    /// What it takes where the recognizer on this computer is the one chosen.
    own: LocalSenses,
    dictation: Dictation,
    ear: Option<Box<dyn Ear>>,
    // Permission answers outlive a press. Recognition callbacks belong to one ear only.
    sink: Sink,
    input: Option<UnboundedReceiver<Heard>>,
    caption: Option<Caption>,
    hide_at: Option<Instant>,
    /// The system's questions are on the screen.
    asking: bool,
    /// The last loudness of the microphone, newest last, for the live chart of the strip over a Thread's field (`bar`).
    levels: VecDeque<f32>,
    /// Why the dictation that was asked for could not begin, until what says it goes (`bar`: `Voice input unavailable`).
    unavailable: Option<String>,
    /// `Send voice input` was pressed for the talk that is going on: its words end with Return, whatever the setting says (`sends_now`).
    send_after: bool,
    /// How many talks have begun: the number that tells the words of one talk from the words of the next, and that a place is kept under until they come (`talks`).
    talks: u64,
    /// The sound of the talk that is going on, while the person has asked for the sound of a failed talk to be kept (`[voice] keep_failed`, `dictation::keep`). It is in memory and goes with the talk.
    tap: Option<Tap>,
    /// The language that the talk that is going on was begun in: the one its sound is heard again in.
    talk_language: String,
    /// The talk that is going on is heard by the recognizer on this computer, which answers a phrase at a time.
    talk_local: bool,
    /// The one failed talk whose sound is held for a second try, and the strip that offers it.
    failed: Option<Failed>,
    /// The number of the last second try that was begun, for whichever sound: the tries of a later sound are numbered on from it (`Failed::numbered_after`), so that an answer that comes late is for
    /// one try only, and never for the try of a talk that came after it.
    tries: u64,
    /// What hears the sound again: the recognizer that runs on this computer. (Tests put their own in.)
    local: Arc<dyn Local>,
    /// The two clocks that the time of the sound that is held is read by. (Tests put their own in.)
    clock: Box<dyn Fn() -> Moment>,
    /// Nothing outside the window is touched: there is no pill.
    #[cfg(target_os = "macos")]
    scripted: bool,
    #[cfg(target_os = "macos")]
    hud: Option<crate::hud::Hud>,
}

impl Voice {
    /// Permission answers use the window channel. Each recording has its own receiver.
    pub fn new(config: VoiceConfig, senses: Senses, scripted: bool) -> (Voice, UnboundedReceiver<Heard>) {
        if config.enabled && providers::input(&config) == Provider::Parakeet {
            speech::local::live::prewarm(config.model_idle_seconds);
        }
        let (sink, heard) = unbounded();
        let voice = Voice {
            dictation: Dictation::new(config.mode),
            config,
            senses,
            own: LocalSenses::system(),
            ear: None,
            sink,
            input: None,
            caption: None,
            hide_at: None,
            asking: false,
            levels: VecDeque::new(),
            unavailable: None,
            send_after: false,
            talks: 0,
            tap: None,
            talk_language: String::new(),
            talk_local: false,
            failed: None,
            tries: 0,
            local: Arc::new(System::default()),
            clock: Box::new(Moment::now),
            #[cfg(target_os = "macos")]
            scripted,
            #[cfg(target_os = "macos")]
            hud: None,
        };
        #[cfg(not(target_os = "macos"))]
        let _ = scripted;
        (voice, heard)
    }

    /// The config was changed: what it says is taken up at once, but for a
    /// way of keeping the key, which waits until the talk that is going on is
    /// over.
    pub fn reconfigure(&mut self, config: VoiceConfig) {
        let cloud_changed = matches!(providers::input(&self.config), Provider::External(_))
            && (self.config.cloud_input != config.cloud_input || self.config.recognizer != config.recognizer);
        if (!config.enabled || cloud_changed) && self.dictation.busy() {
            self.cancel(Instant::now());
        }
        if config.enabled && providers::input(&config) == Provider::Parakeet
            && (!self.chose_local() || !self.config.enabled || config.model_idle_seconds != self.config.model_idle_seconds) {
            speech::local::live::prewarm(config.model_idle_seconds);
        }
        self.config = config;
        // Turning off what keeps the sound of a failed talk, or dictation itself, lets go of the sound at once.
        if !self.config.keep_failed || !self.config.enabled {
            self.let_go();
        }
        if !self.dictation.busy() {
            self.dictation = Dictation::new(self.config.mode);
        }
    }

    /// Asks the system for what dictation needs now, as the first press of the
    /// key would, without anyone having to talk. Nothing is asked if it is
    /// decided already, or the question is on the screen.
    pub fn ask_access(&mut self, now: Instant) {
        if self.asking || self.dictation.busy() || self.access_now() != Access::Undecided {
            return;
        }
        self.asking = true;
        self.ask_now();
        self.show(Caption::Notice(self.allow_words()), now);
    }

    /// The key went down. The words that are done with, if this was the end
    /// of it, are returned: they are to be typed.
    pub fn pressed(&mut self, now: Instant) -> Option<String> {
        if !self.config.enabled {
            return None;
        }
        if !self.dictation.busy() {
            // To begin, what the person chose must have allowed it: the system's recognizer, or the one on this computer, which is never put in the system's place. Where it cannot be had, the press is refused
            // with the reason, before anything is asked of the system for it, and no sound is kept for it.
            match self.access_now() {
                Access::Ready => {}
                Access::Undecided => {
                    if !self.asking {
                        self.asking = true;
                        self.ask_now();
                    }
                    self.show(Caption::Notice(self.allow_words()), now);
                    return None;
                }
                Access::Refused(why) => {
                    self.unavailable = Some(why.clone());
                    self.show(Caption::Failed(why), now);
                    return None;
                }
            }
        }
        self.feed(Input::Down, now)
    }

    pub fn released(&mut self, now: Instant) -> Option<String> {
        self.feed(Input::Up, now)
    }

    /// Something the microphone or the recognizer said.
    pub fn heard(&mut self, heard: Heard, now: Instant) -> Option<String> {
        match heard {
            Heard::Words(words) => self.feed(Input::Heard(words), now),
            Heard::Said(words) => self.feed(Input::Said(words), now),
            Heard::Failed(why) => {
                // The sound of a talk that fails is taken out of its tap before the talk ends, which lets go of the tap.
                let sound = self.dictation.busy().then(|| self.tap.take().map(|tap| tap.take())).flatten();
                let typed = self.feed(Input::Failed(why.clone()), now);
                // Words that were heard were typed, and the talk did not fail for them: only a talk that ended with nothing to type has its sound kept.
                if let (None, Some(sound)) = (&typed, sound) {
                    self.keep_failed(sound, &why);
                }
                typed
            }
            Heard::Level(level) => {
                self.level(level);
                // A recognizer that answers a phrase at a time shows no word while one is being said: the sound is what says that the person is still talking.
                if self.talk_local && level >= SPEAKING {
                    let _ = self.dictation.step(Input::Sound, now);
                }
                None
            }
            Heard::Access(answer) => {
                self.asking = false;
                self.show(
                    match answer {
                        Ok(()) => Caption::Notice(tr!("Allowed. Press the key again, and talk").to_string()),
                        Err(why) => Caption::Failed(why),
                    },
                    now,
                );
                None
            }
        }
    }

    /// Time has passed.
    pub fn tick(&mut self, now: Instant) -> Option<String> {
        let typed = self.feed(Input::Tick, now);
        if !self.dictation.busy() && self.hide_at.is_some_and(|at| now >= at) {
            self.hide();
        }
        typed
    }

    /// How many talks have begun, counting the one that is going on: it goes up by one for each time the microphone is asked for, so a number that was taken when the key went down is the
    /// talk whose last words are being waited for, and not any later one.
    pub fn talks(&self) -> u64 {
        self.talks
    }

    /// Transfer the receiver once, after the window has reserved the destination.
    pub(crate) fn take_input(&mut self) -> Option<(u64, UnboundedReceiver<Heard>)> {
        self.input.take().map(|input| (self.talks, input))
    }

    pub(crate) fn accepts_input(&self, talk: u64) -> bool {
        self.talks == talk && self.dictation.busy()
    }

    /// Whether it is to be told about the passing of time.
    pub fn wants_ticks(&self) -> bool {
        self.dictation.busy() || self.hide_at.is_some() || self.failed.is_some()
    }

    /// Whether the microphone is open.
    pub fn listening(&self) -> bool {
        self.dictation.listening()
    }

    /// Whether dictation has the microphone or is waiting for its last words: a spoken conversation (`turns`) leaves it alone then, and dictation is not begun while one has it.
    pub fn has_the_microphone(&self) -> bool {
        self.dictation.busy()
    }

    /// Says something on the pill, which goes by itself: something done, or
    /// something that could not be. (Dictation need not be on.)
    pub fn notice(&mut self, text: String, now: Instant) {
        self.show(Caption::Notice(text), now);
    }

    pub fn trouble(&mut self, text: String, now: Instant) {
        // A trouble of something else (a picture that could not be taken) is no word on dictation.
        self.unavailable = None;
        self.show(Caption::Failed(text), now);
    }

    /// What the strip over the field of a Thread shows now (b3286), or nothing: the microphone is open (the words so far and the chart of its levels), the audio is over and the
    /// last words are awaited, or there was no way to listen and the reason is on the screen.
    pub fn bar(&self) -> Option<Bar> {
        // A talk that failed and whose sound is held has its own strip, for as long as it is held: no talk is going on then, since a new one lets go of it.
        if !self.dictation.busy()
            && let Some(failed) = &self.failed
        {
            let (stage, note) = failed.face();
            return Some(Bar { stage, words: note.to_string(), levels: Vec::new() });
        }
        match self.caption.as_ref()? {
            Caption::Listening(words) => Some(Bar { stage: Stage::Listening, words: words.clone(), levels: self.levels.iter().copied().collect() }),
            Caption::Finishing(words) => Some(Bar { stage: Stage::Processing, words: words.clone(), levels: Vec::new() }),
            Caption::Failed(_) => self.unavailable.as_ref().map(|why| Bar { stage: Stage::Unavailable, words: why.clone(), levels: Vec::new() }),
            Caption::Typed(_) | Caption::Notice(_) => None,
        }
    }

    /// `Cancel recording`, in the strip: the microphone is closed, nothing is typed and what was heard is let go. With no talk going on it puts away what was on the screen
    /// (the reason that there was no way to listen).
    pub fn cancel(&mut self, now: Instant) {
        if self.dictation.busy() {
            let _ = self.feed(Input::Cancel, now);
        }
        // `Discard`, in the strip of a talk that failed, is this too: the sound that is held goes at once.
        self.let_go();
        self.send_after = false;
        self.hide();
    }

    /// `Send voice input`, in the strip: the talk ends as at a second press of the key, and what was said goes with Return after it whatever the setting says of that. The
    /// words that are done with, if the talk ended on the spot, are returned: they are to be typed.
    pub fn send_voice_input(&mut self, now: Instant) -> Option<String> {
        if !self.dictation.busy() {
            return None;
        }
        self.send_after = true;
        self.feed(Input::Down, now)
    }

    /// Whether the words that were just done with go with Return after them: the setting says so, or `Send voice input` was pressed for this talk (which it is for, and no
    /// other).
    pub fn sends_now(&mut self) -> bool {
        std::mem::take(&mut self.send_after) || self.config.send
    }

    /// Whether dictation would start now, if it was asked to, without asking
    /// the user anything: it is on, and the recognizer that the person chose (the system's, or
    /// the one on this computer) has what it needs.
    pub fn ready(&self) -> bool {
        self.config.enabled && self.access_now() == Access::Ready
    }

    /// A strip must not dispatch a recovered partial as an instruction.
    pub(crate) fn draft_only(&self) -> bool {
        self.dictation.draft_only()
    }

    pub fn draft_typing(&self, words: &str, commands: &[String]) -> crate::dictation::Typing {
        self.dictation.delivery(words, false, commands)
    }

    /// What to type for the words that were said, and whether Return follows: it does when the setting says so or `Send voice input` was pressed for this talk (`sends_now`), and when one of
    /// the send words ends them (`dictation::typing`).
    pub fn typing(&mut self, words: &str) -> crate::dictation::Typing {
        let send = self.sends_now();
        self.dictation.delivery(words, send, &self.config.send_words)
    }

    /// What is on the screen, in words.
    pub fn describe(&self) -> Option<String> {
        let caption = self.caption.as_ref().map(|caption| match caption {
            Caption::Listening(words) => format!("listening \"{words}\""),
            Caption::Finishing(words) => format!("finishing \"{words}\""),
            Caption::Typed(words) => format!("typed \"{words}\""),
            Caption::Failed(why) => format!("failed: {why}"),
            Caption::Notice(words) => format!("notice: {words}"),
        });
        // Whether a failed talk's sound is held, and what the strip offers: never the sound, and never how much of it.
        let kept = self.failed.as_ref().map(|failed| match failed.face().0 {
            Stage::Retry => "kept=retry",
            Stage::Retrying => "kept=retrying",
            _ => "kept=unavailable",
        });
        match (caption, kept) {
            (Some(caption), Some(kept)) => Some(format!("{caption}\n{kept}")),
            (caption, kept) => caption.or(kept.map(str::to_string)),
        }
    }

    /// Whether the person chose the recognizer on this computer (`[voice] recognizer`): they get it, or the reason it is not there, and never the system's in its place (`VoiceConfig::recognizer`).
    /// The choice is read at each press, so a change of it is taken up by the next one, and a talk that is going on goes on as it began.
    fn chose_local(&self) -> bool {
        providers::input(&self.config) == Provider::Parakeet
    }

    /// The language that a talk begun now is in: the setting, and where that is `auto` the keyboard's. Only a Mac and a Windows PC have a recognizer to ask it of.
    fn language_now(&self) -> String {
        #[cfg(any(target_os = "macos", windows, test))]
        {
            language_for(&self.config.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()))
        }
        #[cfg(not(any(target_os = "macos", windows, test)))]
        {
            String::new()
        }
    }

    /// Whether a talk can begin now, as the recognizer that was chosen says it.
    fn access_now(&self) -> Access {
        if self.chose_local() { (self.own.access)(&self.language_now()) }
        else if let Some(cloud) = &self.config.cloud_input { providers::cloud_access(cloud) }
        else { (self.senses.access)() }
    }

    /// Asks the person for what the recognizer that was chosen needs: the microphone and the speech recognition for the system's, the microphone alone for the one on this computer.
    fn ask_now(&self) {
        if self.chose_local() || self.config.cloud_input.is_some() { (self.own.ask)(self.sink.clone()) } else { (self.senses.ask)(self.sink.clone()) }
    }

    /// What the pill says while the system asks.
    fn allow_words(&self) -> String {
        if self.chose_local() || self.config.cloud_input.is_some() {
            tr!("Allow the microphone when macOS asks").to_string()
        } else {
            tr!("Allow the microphone and speech recognition when macOS asks").to_string()
        }
    }

    fn feed(&mut self, input: Input, now: Instant) -> Option<String> {
        // A release may beat the next tick. Check before closing the input,
        // while the ear can still distinguish a lost device from a normal stop.
        if matches!(input, Input::Tick | Input::Down | Input::Up)
            && self.listening()
            && let Some(why) = self.ear.as_ref().and_then(|ear| ear.lost())
        {
            if let Some(ear) = self.ear.take() {
                ear.cancel();
            }
            self.unavailable = Some(why.clone());
            return self.heard(Heard::Failed(why), now);
        }
        let mut typed = None;
        let mut effects: VecDeque<Effect> = self.dictation.step(input, now).into();
        while let Some(effect) = effects.pop_front() {
            match effect {
                Effect::Listen => {
                    // A new talk begins with an empty chart and no reason of an earlier one, and the sound that an earlier talk's failure left is let go of.
                    self.talks += 1;
                    self.levels.clear();
                    self.unavailable = None;
                    self.let_go();
                    // The sound of this talk is kept in memory only when the person asked for that.
                    self.tap = self.config.keep_failed.then(Tap::default);
                    let language = self.language_now();
                    let settings = Settings {
                        #[cfg(any(target_os = "macos", windows, test))]
                        language: language.clone(),
                        #[cfg(any(target_os = "macos", windows, test))]
                        on_device: self.config.on_device,
                        keep: self.tap.clone(),
                    };
                    self.talk_language = language;
                    // The talk is heard by the recognizer that is chosen as the key goes down, and goes on as it began. One that answers a phrase at a time has its last phrase to hear when the audio ends.
                    self.talk_local = self.chose_local();
                    let cloud = self.config.cloud_input.as_ref().filter(|_| !self.talk_local);
                    self.dictation.wait_for_the_last_words(if self.talk_local || cloud.is_some() { FINISH_PHRASES } else { FINISH });
                    let listen = if self.talk_local { self.own.listen } else { self.senses.listen };
                    let (sink, input) = unbounded();
                    let opened = if let Some(config) = cloud {
                        providers::listen(config, &settings, sink)
                    } else {
                        if self.talk_local { speech::local::live::set_idle(self.config.model_idle_seconds); }
                        listen(&settings, sink)
                    };
                    match opened {
                        Ok(ear) => {
                            self.input = Some(input);
                            self.ear = Some(ear);
                        }
                        // Not a microphone to open: that is how it ends, with no sound to keep.
                        Err(why) => {
                            self.tap = None;
                            self.unavailable = Some(why.clone());
                            effects.extend(self.dictation.step(Input::Failed(why), now));
                        }
                    }
                }
                Effect::Stop => {
                    if let Some(ear) = &self.ear {
                        ear.stop();
                    }
                }
                Effect::Cancel => {
                    if let Some(ear) = self.ear.take() {
                        ear.cancel();
                    }
                }
                Effect::Show(caption) => self.show(caption, now),
                Effect::Type(words) => typed = Some(words),
            }
        }
        // The microphone is not kept for a dictation that is over, and `Send voice input` is for the talk that it was pressed in: one that ended with no words has nothing to send.
        if !self.dictation.busy() {
            self.input = None;
            self.ear = None;
            // The sound of a talk that is over goes with it (what failed was taken out of the tap by `heard` before it came to this).
            self.tap = None;
            if typed.is_none() {
                self.send_after = false;
            }
        }
        typed
    }

    /// The talk failed for `why` with nothing to type, and `sound` is what the microphone gave: it is held for a second try if the person asked for that and hearing it again could mend what failed.
    /// Where there is no recognizer on this computer to hear it, no sound is held and the strip says why.
    fn keep_failed(&mut self, sound: Sound, why: &str) {
        if !self.config.keep_failed || !self.config.enabled || sound.is_empty() || !retryable(why) {
            return;
        }
        let language = std::mem::take(&mut self.talk_language);
        self.failed = Some(Failed::new(sound, language, why, (self.clock)(), self.local.verified()).numbered_after(self.tries));
    }

    /// Lets go of the sound that is held for a second try, and ends the run that is hearing it: the sound is overwritten when it is dropped.
    fn let_go(&mut self) {
        if self.failed.take().is_some_and(|failed| failed.running()) {
            self.local.stop();
        }
    }

    /// Whether the sound of a failed talk is held (or the strip that says there is no way to hear it again), which is what keeps the place that the talk's words were for.
    pub fn holds_failed(&self) -> bool {
        self.failed.is_some()
    }

    /// Lets go of the sound that is held, for a reason of the window's (the place its words were for is gone): whether there was one.
    pub fn discard(&mut self) -> bool {
        let held = self.failed.is_some();
        self.let_go();
        held
    }

    /// The talk that is over is not one whose sound is held for a pane (the quick-entry bar had it): what its microphone gave is dropped, and it is not kept.
    pub fn forget_sound(&mut self) {
        self.tap = None;
    }

    /// Time has passed for the sound that is held: it is let go of when two minutes have passed since the talk first failed, asleep or not. Whether it was.
    pub fn tick_kept(&mut self) -> bool {
        let now = (self.clock)();
        if self.failed.as_ref().is_some_and(|failed| failed.expired(now)) {
            self.let_go();
            return true;
        }
        false
    }

    /// `Retry`, in the strip: the sound that is held is to be heard again. What is to be run, or none where there is nothing to hear: the time is up, it is being heard already, or the recognizer on this
    /// computer cannot be used now (the strip then says so, and the sound is let go of).
    pub fn retry(&mut self) -> Option<Run> {
        let now = (self.clock)();
        if self.failed.as_ref()?.expired(now) {
            self.let_go();
            return None;
        }
        let usable = self.local.verified();
        let run = self.failed.as_mut()?.begin(now, usable)?;
        self.tries = run.id;
        Some(run)
    }

    /// What a run said, for the run called `id`. The words, if it heard some: the sound has done what it was kept for and is let go of. Nothing for an answer that is not for the sound that is held (it was
    /// let go of, or another run took its place), that came after its time was up, or that had no words (the strip says so, and the sound can be tried again for as long as the time lasts).
    pub fn retried(&mut self, id: u64, outcome: Result<String, String>) -> Option<String> {
        let now = (self.clock)();
        let finish = self.failed.as_mut()?.finish(id, outcome, now);
        match finish {
            Finish::Words(words) => {
                self.failed = None;
                Some(words)
            }
            Finish::Again => None,
            Finish::Stale => {
                if self.failed.as_ref().is_some_and(|failed| failed.expired(now)) {
                    self.let_go();
                }
                None
            }
        }
    }

    /// What hears the sound again, for the thread that a run is given to.
    pub fn local(&self) -> Arc<dyn Local> {
        self.local.clone()
    }

    /// Puts in what hears the sound again and the clocks that its time is read by: for tests.
    #[cfg(test)]
    pub fn standing_in(&mut self, local: Arc<dyn Local>, clock: Box<dyn Fn() -> Moment>) {
        self.local = local;
        self.clock = clock;
    }

    /// Puts in what the recognizer on this computer takes from the system: for tests.
    #[cfg(test)]
    pub fn standing_in_local(&mut self, own: LocalSenses) {
        self.own = own;
    }

    fn show(&mut self, caption: Caption, now: Instant) {
        self.hide_at = match caption {
            Caption::Typed(_) => Some(now + TYPED_SHOWN),
            Caption::Failed(_) | Caption::Notice(_) => Some(now + TROUBLE_SHOWN),
            Caption::Listening(_) | Caption::Finishing(_) => None,
        };
        #[cfg(target_os = "macos")]
        if !self.scripted {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                if objc2_app_kit::NSApplication::sharedApplication(mtm).isActive() {
                    if let Some(hud) = &self.hud {
                        hud.hide();
                    }
                } else {
                    if self.hud.is_none() {
                        self.hud = Some(crate::hud::Hud::new(mtm));
                    }
                    if let Some(hud) = &self.hud {
                        hud.show(&caption);
                    }
                }
            }
        }
        self.caption = Some(caption);
    }

    fn hide(&mut self) {
        self.hide_at = None;
        self.caption = None;
        self.levels.clear();
        self.unavailable = None;
        #[cfg(target_os = "macos")]
        if let Some(hud) = &self.hud {
            hud.hide();
        }
    }

    fn level(&mut self, level: f32) {
        // The chart over a Thread's field keeps the last of them while the microphone is open, whatever the pill does with them.
        if self.dictation.listening() {
            if self.levels.len() == LEVELS {
                self.levels.pop_front();
            }
            self.levels.push_back(level.clamp(0.0, 1.0));
        }
        #[cfg(target_os = "macos")]
        if let Some(hud) = self.hud.as_ref().filter(|_| !self.scripted) {
            hud.level(level);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = level;
    }
}

/// The word of `[voice] language` that goes by the keyboard in use (the row `Language` of Dictation, `Automatic`).
pub const AUTO: &str = "auto";

/// The language that the recognizer is asked to listen in for a setting of `[voice] language` and the language of the keyboard that is in use (`Layout::typing_language`): the setting as it
/// is, except `auto`, which is the keyboard's. A keyboard that says nothing of its language gives the empty one, which is the system's (the recognizer has no way to tell a language from
/// the voice, so `auto` is as near to it as a person's own keyboard gets). Only a Mac and a Windows PC have a recognizer to ask.
#[cfg(any(target_os = "macos", windows, test))]
pub fn language_for(setting: &str, keyboard: Option<&str>) -> String {
    if setting.trim().eq_ignore_ascii_case(AUTO) {
        return keyboard.unwrap_or_default().to_string();
    }
    setting.to_string()
}

#[cfg(test)]
mod language_tests;

/// What the pill says of each failure that the recognizer gives once the microphone is open, and what none of them does.
#[cfg(test)]
mod trouble_tests;

/// The sound of a talk that failed, held for a second try: off until it is asked for, one, bounded, let go of at each end of its life, and bound to two minutes from the first failure.
#[cfg(test)]
mod keep_tests;

/// The recognizer that the person chose and the dictation of a Thread: `local` is never answered by the system's recognizer, and the system is asked for nothing where it is chosen.
#[cfg(test)]
mod choice_tests;

/// The recognizer on this computer, where it is chosen, through a dictation: what a talk takes from it from the key to the words, and what becomes of one that fails or is given up.
#[cfg(test)]
mod local_tests;

/// A spoken conversation with an agent, apart from dictation: the person's turns by voice, the agent's last reply read aloud. Its surface is wider than what the window takes of it
/// (the ways to pause, wake and name things that only its own tests and the stand-ins for its devices use), so the build says so for those parts.
#[cfg_attr(not(test), expect(dead_code, unused_imports, reason = "the conversation's surface is wider than what the window takes of it: the rest is read by its tests"))]
pub mod turns;

/// What the window decides around a spoken conversation: which Thread can have one, what the panel's main button does at each stage, where the panel stands.
pub mod call;

/// One saved reply of an agent read aloud from a chosen paragraph, which is no conversation and listens to nothing.
pub(crate) mod reader;

/// The sample of a voice that Settings plays.
pub(crate) mod sample;

/// What is left of a list of tasks when those that have ended are let go, in the order they had. The window starts a task each time dictation begins, to
/// tell it the time for as long as it goes on, and that task ends when dictation does; its handle stayed in the window's list for good, one for every press of the
/// key for as long as the window lived (`b1610`). A task that has not ended keeps its handle: letting go of it would cancel it.
pub fn unfinished<T>(tasks: Vec<T>, is_finished: impl Fn(&T) -> bool) -> Vec<T> {
    tasks.into_iter().filter(|task| !is_finished(task)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::VoiceMode;
    use std::cell::Cell;

    /// A microphone that records what it is asked.
    struct Mic;

    std::thread_local! {
        static OPENED: Cell<usize> = const { Cell::new(0) };
        static STOPPED: Cell<usize> = const { Cell::new(0) };
        static CANCELLED: Cell<usize> = const { Cell::new(0) };
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    impl Ear for Mic {
        fn stop(&self) {
            STOPPED.with(|c| c.set(c.get() + 1));
        }
        fn cancel(&self) {
            CANCELLED.with(|c| c.set(c.get() + 1));
        }
    }

    fn open(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
        OPENED.with(|c| c.set(c.get() + 1));
        Ok(Box::new(Mic))
    }

    fn broken(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
        Err("The microphone would not open".to_string())
    }

    fn allowed() -> Access {
        Access::Ready
    }

    fn undecided() -> Access {
        Access::Undecided
    }

    fn refused() -> Access {
        Access::Refused("The microphone is off for Cursio".to_string())
    }

    fn ask(_: Sink) {
        ASKED.with(|c| c.set(c.get() + 1));
    }

    fn voice(access: fn() -> Access, listen: Listen) -> Voice {
        OPENED.with(|c| c.set(0));
        STOPPED.with(|c| c.set(0));
        CANCELLED.with(|c| c.set(0));
        ASKED.with(|c| c.set(0));
        let config = VoiceConfig { mode: VoiceMode::Hold, ..VoiceConfig::default() };
        Voice::new(config, Senses { access, ask, listen }, true).0
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// What would be typed for these words, and whether Return follows.
    fn typed(voice: &mut Voice, words: &str) -> (String, bool) {
        let typing = voice.typing(words);
        (typing.text, typing.send)
    }

    #[test]
    fn cancelled_and_completed_ears_cannot_finish_the_next_recording() {
        thread_local! {
            static CALLBACK: std::cell::RefCell<Option<Sink>> = const { std::cell::RefCell::new(None) };
        }
        let mut v = voice(allowed, |settings, sink| {
            CALLBACK.with(|slot| slot.replace(Some(sink.clone())));
            open(settings, sink)
        });
        let now = Instant::now();
        v.pressed(now);
        let (first, mut old) = v.take_input().unwrap();
        let previous = CALLBACK.with(|slot| slot.take().unwrap());
        v.heard(Heard::Words("old".into()), now);
        v.send_voice_input(now);
        v.cancel(now);
        assert_eq!(CANCELLED.with(Cell::get), 1);
        assert!(!v.accepts_input(first));

        v.pressed(now);
        let (second, mut current) = v.take_input().unwrap();
        previous.unbounded_send(Heard::Said("obsolete".into())).unwrap();
        assert!(old.try_recv().is_ok());
        assert!(current.try_recv().is_err());
        assert!(!v.accepts_input(first));
        assert!(v.accepts_input(second));
        assert!(v.take_input().is_none());
        let active = CALLBACK.with(|slot| slot.take().unwrap());
        active.unbounded_send(Heard::Said("fresh".into())).unwrap();
        let words = v.heard(current.try_recv().unwrap(), now).unwrap();
        assert!(!v.typing(&words).send);
        assert!(!v.accepts_input(second));
        v.pressed(now);
        assert!(!v.accepts_input(second));
        v.reconfigure(VoiceConfig { enabled: false, ..v.config.clone() });
        assert_eq!(CANCELLED.with(Cell::get), 2);
        v.pressed(now);
        assert!(!v.has_the_microphone());
        assert_eq!(OPENED.with(Cell::get), 3);
    }

    #[test]
    fn a_lost_input_recovers_only_a_draft_and_the_next_press_opens_another_ear() {
        struct Lost;
        impl Ear for Lost {
            fn stop(&self) {}
            fn cancel(&self) {
                CANCELLED.with(|count| count.set(count.get() + 1));
            }
            fn lost(&self) -> Option<String> {
                Some("input changed".into())
            }
        }
        let mut v = voice(allowed, |_, _| Ok(Box::new(Lost)));
        let now = Instant::now();
        v.reconfigure(VoiceConfig { send: true, send_words: vec!["dispatch".into()], ..v.config.clone() });
        v.pressed(now);
        v.heard(Heard::Words("Δ dispatch".into()), now);
        let recovered = v.tick(now).unwrap();
        assert_eq!(typed(&mut v, &recovered), ("Δ dispatch".into(), false));
        assert_eq!(CANCELLED.with(Cell::get), 1);
        assert!(!v.has_the_microphone());
        assert!(v.tick(now).is_none());
        v.pressed(now);
        assert!(v.released(now + secs(2)).is_none());
        assert_eq!(v.bar().unwrap().stage, Stage::Unavailable);
        v.senses.listen = open;
        v.pressed(now);
        assert!(v.tick(now).is_none());
        assert_eq!(v.heard(Heard::Said("reconnected".into()), now).as_deref(), Some("reconnected"));
        assert!(v.heard(Heard::Said("duplicate".into()), now).is_none());
    }

    #[test]
    fn a_send_word_that_ends_the_words_sends_them_and_the_switch_sends_everything() {
        let mut voice = voice(allowed, open);
        assert_eq!(typed(&mut voice, "run it send"), ("run it send".to_string(), false), "no send word and no switch: every word is typed");
        voice.reconfigure(VoiceConfig { send_words: vec!["send".to_string()], ..voice.config.clone() });
        assert_eq!(typed(&mut voice, "run it. Send"), ("run it.".to_string(), true), "the send word is not typed and Return follows");
        assert_eq!(typed(&mut voice, "run it"), ("run it".to_string(), false));
        voice.reconfigure(VoiceConfig { send: true, ..voice.config.clone() });
        assert_eq!(typed(&mut voice, "run it"), ("run it".to_string(), true), "the switch still presses Return after every dictation");
        assert_eq!(typed(&mut voice, "run it send"), ("run it".to_string(), true));
    }

    #[test]
    fn what_is_said_while_the_key_is_held_is_given_back_to_be_typed() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(OPENED.with(Cell::get), 1);
        assert!(voice.listening());
        assert_eq!(voice.describe().as_deref(), Some("listening \"\""));
        voice.heard(Heard::Words("fix the".into()), t0 + secs(1));
        voice.heard(Heard::Words("fix the login".into()), t0 + secs(2));
        assert_eq!(voice.describe().as_deref(), Some("listening \"fix the login\""));
        assert_eq!(voice.released(t0 + secs(3)), None);
        assert_eq!(STOPPED.with(Cell::get), 1);
        assert_eq!(voice.describe().as_deref(), Some("finishing \"fix the login\""));
        let typed = voice.heard(Heard::Said("Fix the login.".into()), t0 + secs(3));
        assert_eq!(typed.as_deref(), Some("Fix the login."));
        assert_eq!(voice.describe().as_deref(), Some("typed \"Fix the login.\""));
        // The words stay a moment, and are gone.
        assert!(voice.wants_ticks());
        assert_eq!(voice.tick(t0 + secs(4)), None);
        assert!(voice.describe().is_some());
        assert_eq!(voice.tick(t0 + secs(6)), None);
        assert_eq!(voice.describe(), None);
        assert!(!voice.wants_ticks());
    }

    #[test]
    fn each_talk_that_begins_has_a_number_of_its_own_and_a_press_that_began_none_has_none() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.talks(), 0);
        voice.pressed(t0);
        assert_eq!(voice.talks(), 1, "the microphone was asked for once");
        voice.released(t0 + secs(1));
        voice.heard(Heard::Said("one".into()), t0 + secs(2));
        assert_eq!(voice.talks(), 1, "the end of a talk is not a new one");
        voice.pressed(t0 + secs(5));
        assert_eq!(voice.talks(), 2, "the next press that opens the microphone is the next talk");
        let mut shut = self::voice(refused, open);
        shut.pressed(t0);
        assert_eq!(shut.talks(), 0, "a press that the system did not allow began no talk");
    }

    #[test]
    fn nothing_is_opened_without_the_systems_leave() {
        let mut voice = voice(refused, open);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(OPENED.with(Cell::get), 0);
        assert_eq!(voice.describe().as_deref(), Some("failed: The microphone is off for Cursio"));
        assert!(!voice.listening());
        // It says so for a while, and then it is gone.
        voice.tick(t0 + secs(5));
        assert_eq!(voice.describe(), None);
    }

    #[test]
    fn the_user_is_asked_once_and_told_to_try_again() {
        let mut voice = voice(undecided, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.released(t0 + Duration::from_millis(100));
        voice.pressed(t0 + secs(1));
        // The second press, with the system's dialog still up, asks nothing.
        assert_eq!(ASKED.with(Cell::get), 1);
        assert_eq!(OPENED.with(Cell::get), 0);
        assert!(voice.describe().unwrap().starts_with("notice: Allow the microphone"));
        voice.heard(Heard::Access(Ok(())), t0 + secs(5));
        assert!(voice.describe().unwrap().starts_with("notice: Allowed"));
        voice.heard(Heard::Access(Err("Speech Recognition is off for Cursio".into())), t0 + secs(6));
        assert_eq!(voice.describe().as_deref(), Some("failed: Speech Recognition is off for Cursio"));
    }

    #[test]
    fn the_user_can_be_asked_without_the_key() {
        let mut voice = voice(undecided, open);
        let t0 = Instant::now();
        voice.ask_access(t0);
        assert_eq!(ASKED.with(Cell::get), 1);
        assert!(voice.describe().unwrap().starts_with("notice: Allow the microphone"));
        // The question is on the screen: asking again asks nothing more.
        voice.ask_access(t0 + secs(1));
        assert_eq!(ASKED.with(Cell::get), 1);
        // Answered, it can be asked again (the system decides if it shows anything).
        voice.heard(Heard::Access(Ok(())), t0 + secs(3));
        voice.ask_access(t0 + secs(4));
        assert_eq!(ASKED.with(Cell::get), 2);
        // Nothing is asked of what is decided already, either way.
        for access in [allowed as fn() -> Access, refused] {
            let mut decided = self::voice(access, open);
            decided.ask_access(t0);
            assert_eq!(ASKED.with(Cell::get), 0, "{:?}", access());
            assert_eq!(decided.describe(), None);
        }
    }

    #[test]
    fn a_microphone_that_will_not_open_is_reported_and_not_kept() {
        let mut voice = voice(allowed, broken);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(voice.describe().as_deref(), Some("failed: The microphone would not open"));
        assert!(!voice.listening());
        assert!(!voice.dictation.busy());
        // The key coming up afterwards starts nothing.
        assert_eq!(voice.released(t0 + secs(1)), None);
        assert_eq!(OPENED.with(Cell::get), 0);
    }

    #[test]
    fn a_dictation_that_ends_without_words_leaves_nothing_to_type() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.released(t0 + secs(2));
        assert_eq!(voice.heard(Heard::Said(String::new()), t0 + secs(2)), None);
        assert_eq!(voice.describe().as_deref(), Some("failed: Heard nothing"));
    }

    #[test]
    fn the_microphone_is_given_up_when_the_recognizer_does_not_answer() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.heard(Heard::Words("run it".into()), t0 + secs(1));
        voice.released(t0 + secs(2));
        // It never gives its last words: what was heard is used.
        let typed = voice.tick(t0 + secs(6));
        assert_eq!(typed.as_deref(), Some("run it"));
        assert_eq!(CANCELLED.with(Cell::get), 1);
        assert!(!voice.dictation.busy());
    }

    #[test]
    fn levels_and_news_that_comes_late_do_no_harm() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.heard(Heard::Level(0.5), t0), None);
        assert_eq!(voice.heard(Heard::Words("late".into()), t0), None);
        assert_eq!(voice.describe(), None);
        assert!(!voice.wants_ticks());
    }

    #[test]
    fn the_tasks_that_ended_are_let_go_and_those_that_go_on_are_kept_in_their_order() {
        // (name, ended): the listener that lives as long as the window, the clocks of three presses of the key, the last of which still goes.
        let tasks = vec![("listener", false), ("press 1", true), ("press 2", true), ("press 3", false)];
        assert_eq!(unfinished(tasks, |&(_, ended)| ended), [("listener", false), ("press 3", false)]);
        assert!(unfinished(vec![("a", true), ("b", true)], |&(_, ended)| ended).is_empty(), "every task ended");
        assert_eq!(unfinished(vec![("a", false), ("b", false)], |&(_, ended)| ended), [("a", false), ("b", false)], "none ended");
        assert!(unfinished(Vec::<(&str, bool)>::new(), |&(_, ended)| ended).is_empty());
        // A window that is dictated into a thousand times holds the listener and the clock that goes now, and not a thousand clocks.
        let mut held: Vec<(u32, bool)> = vec![(0, false)];
        for press in 1..=1_000 {
            for clock in held.iter_mut().skip(1) {
                clock.1 = true;
            }
            held = unfinished(held, |&(_, ended)| ended);
            held.push((press, false));
        }
        assert_eq!(held, [(0, false), (1_000, false)]);
    }

    #[test]
    fn the_strip_over_the_field_follows_the_talk_from_its_chart_to_its_last_words() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.bar(), None, "nothing to show while nothing is said");
        voice.pressed(t0);
        voice.released(t0 + Duration::from_millis(100));
        let begun = voice.bar().expect("the microphone is open");
        assert_eq!((begun.stage, begun.words.as_str(), begun.levels.len()), (Stage::Listening, "", 0));
        for level in [0.1, 0.9, 3.0, -1.0] {
            voice.heard(Heard::Level(level), t0 + secs(1));
        }
        voice.heard(Heard::Words("fix the login".into()), t0 + secs(1));
        let listening = voice.bar().expect("listening");
        assert_eq!(listening.levels, [0.1, 0.9, 1.0, 0.0], "newest last, each between nothing and the most");
        assert_eq!(listening.words, "fix the login");
        // The chart keeps the last of them and no more.
        for step in 0..100u32 {
            voice.heard(Heard::Level(step as f32 / 100.0), t0 + secs(1));
        }
        let kept = voice.bar().expect("listening").levels;
        assert_eq!((kept.len(), kept.last().copied()), (LEVELS, Some(0.99)));
        // A second press ends the audio: the strip says the last words are awaited, and has no chart now.
        voice.pressed(t0 + secs(2));
        let finishing = voice.bar().expect("finishing");
        assert_eq!((finishing.stage, finishing.words.as_str(), finishing.levels.is_empty()), (Stage::Processing, "fix the login", true));
        // Levels that arrive late are not kept for a talk that is over; the words come, and the strip goes with the pill's caption of them.
        voice.heard(Heard::Level(0.5), t0 + secs(2));
        assert_eq!(voice.heard(Heard::Said("Fix the login.".into()), t0 + secs(3)).as_deref(), Some("Fix the login."));
        assert_eq!(voice.bar(), None, "what was typed is not a strip");
        // The next talk begins with an empty chart.
        voice.tick(t0 + secs(6));
        voice.pressed(t0 + secs(7));
        assert!(voice.bar().expect("listening again").levels.is_empty());
    }

    #[test]
    fn cancel_closes_the_microphone_types_nothing_and_takes_the_strip_away() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.released(t0 + Duration::from_millis(100));
        voice.heard(Heard::Words("delete everything".into()), t0 + secs(1));
        voice.heard(Heard::Level(0.4), t0 + secs(1));
        voice.cancel(t0 + secs(2));
        assert_eq!(CANCELLED.with(Cell::get), 1, "the recognizer is told to let go");
        assert_eq!(STOPPED.with(Cell::get), 0, "and is not asked for its last words");
        assert!(!voice.dictation.busy() && !voice.listening());
        assert_eq!((voice.bar(), voice.describe()), (None, None), "no strip and no pill");
        assert_eq!(voice.heard(Heard::Said("delete everything".into()), t0 + secs(2)), None, "words that come late are not typed");
        // The same while the last words are awaited.
        voice.pressed(t0 + secs(10));
        voice.pressed(t0 + secs(11));
        assert!(voice.bar().is_some_and(|bar| bar.stage == Stage::Processing));
        voice.cancel(t0 + secs(11));
        assert_eq!((voice.bar(), voice.heard(Heard::Said("late".into()), t0 + secs(12))), (None, None));
        assert_eq!(CANCELLED.with(Cell::get), 2);
        // With nothing going on it changes nothing.
        voice.cancel(t0 + secs(13));
        assert_eq!(CANCELLED.with(Cell::get), 2);
    }

    #[test]
    fn send_voice_input_ends_the_talk_and_sends_its_words_once_whatever_the_setting_says() {
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert!(!voice.config.send, "the setting does not press Return");
        assert_eq!(voice.send_voice_input(t0), None, "nothing is said: nothing to send");
        assert!(!voice.sends_now());
        voice.pressed(t0);
        voice.released(t0 + Duration::from_millis(100));
        voice.heard(Heard::Words("run the tests".into()), t0 + secs(1));
        assert_eq!(voice.send_voice_input(t0 + secs(2)), None, "the last words are awaited");
        assert_eq!(STOPPED.with(Cell::get), 1);
        assert_eq!(voice.heard(Heard::Said("Run the tests.".into()), t0 + secs(2)).as_deref(), Some("Run the tests."));
        assert!(voice.sends_now(), "Return follows the words of this talk");
        assert!(!voice.sends_now(), "and of no other");
        // A talk that ends with no words has nothing to send, and the next one is not sent for it.
        voice.tick(t0 + secs(6));
        voice.pressed(t0 + secs(7));
        voice.released(t0 + secs(7) + Duration::from_millis(100));
        voice.send_voice_input(t0 + secs(8));
        assert_eq!(voice.heard(Heard::Said(String::new()), t0 + secs(8)), None);
        voice.pressed(t0 + secs(20));
        voice.heard(Heard::Words("hello".into()), t0 + secs(21));
        voice.pressed(t0 + secs(22));
        assert_eq!(voice.heard(Heard::Said("Hello.".into()), t0 + secs(22)).as_deref(), Some("Hello."));
        assert!(!voice.sends_now(), "a talk that the key ended is sent as the setting says, and it says not to");
        // Where the setting presses Return, every talk is sent.
        voice.config.send = true;
        assert!(voice.sends_now());
    }

    #[test]
    fn the_strip_says_why_there_was_no_way_to_listen_and_only_for_that() {
        let t0 = Instant::now();
        for (access, listen) in [(refused as fn() -> Access, open as Listen), (allowed, broken)] {
            let mut voice = voice(access, listen);
            assert_eq!(voice.pressed(t0), None);
            let bar = voice.bar().expect("the reason is on the screen");
            assert_eq!((bar.stage, bar.levels.is_empty()), (Stage::Unavailable, true));
            assert!(bar.words.starts_with("The microphone"), "{}", bar.words);
            // It goes by itself with the caption, and at a press of Cancel.
            voice.tick(t0 + secs(5));
            assert_eq!(voice.bar(), None);
            voice.pressed(t0 + secs(6));
            assert!(voice.bar().is_some());
            voice.cancel(t0 + secs(7));
            assert_eq!(voice.bar(), None);
        }
        // A trouble of something else says nothing of dictation, even when it comes while the reason is up.
        let mut voice = voice(refused, open);
        voice.pressed(t0);
        voice.trouble("The picture could not be taken".into(), t0 + secs(1));
        assert_eq!(voice.bar(), None);
        // Heard nothing is not that there was no way to listen.
        let mut voice = self::voice(allowed, open);
        voice.pressed(t0);
        voice.released(t0 + secs(2));
        voice.heard(Heard::Said(String::new()), t0 + secs(2));
        assert_eq!(voice.describe().as_deref(), Some("failed: Heard nothing"));
        assert_eq!(voice.bar(), None);
    }
}
