//! Dictation as the window has it: the key, the microphone, the pill on the
//! screen, and the words that are to go to a pane. The order of things is
//! [`Dictation`]'s; this does what it asks for.

use crate::config::VoiceConfig;
use crate::dictation::{Caption, Dictation, Effect, Input};
use crate::speech::{self, Access, Ear, Heard, Settings, Sink};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long what was typed stays on the screen, and how long a trouble does.
const TYPED_SHOWN: Duration = Duration::from_millis(1600);
const TROUBLE_SHOWN: Duration = Duration::from_secs(4);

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

pub struct Voice {
    config: VoiceConfig,
    senses: Senses,
    dictation: Dictation,
    ear: Option<Box<dyn Ear>>,
    sink: Sink,
    caption: Option<Caption>,
    hide_at: Option<Instant>,
    /// The system's questions are on the screen.
    asking: bool,
    /// Nothing outside the window is touched: there is no pill.
    scripted: bool,
    #[cfg(target_os = "macos")]
    hud: Option<crate::hud::Hud>,
}

impl Voice {
    /// The receiver is where everything the microphone and the recognizer say
    /// comes to: it is to be read, and handed to [`Voice::heard`].
    pub fn new(config: VoiceConfig, senses: Senses, scripted: bool) -> (Voice, UnboundedReceiver<Heard>) {
        let (sink, heard) = unbounded();
        let voice = Voice {
            dictation: Dictation::new(config.mode),
            config,
            senses,
            ear: None,
            sink,
            caption: None,
            hide_at: None,
            asking: false,
            scripted,
            #[cfg(target_os = "macos")]
            hud: None,
        };
        (voice, heard)
    }

    /// The config was changed: what it says is taken up at once, but for a
    /// way of keeping the key, which waits until the talk that is going on is
    /// over.
    pub fn reconfigure(&mut self, config: VoiceConfig) {
        self.config = config;
        if !self.dictation.busy() {
            self.dictation = Dictation::new(self.config.mode);
        }
    }

    /// Asks the system for what dictation needs now, as the first press of the
    /// key would, without anyone having to talk. Nothing is asked if it is
    /// decided already, or the question is on the screen.
    pub fn ask_access(&mut self, now: Instant) {
        if self.asking || self.dictation.busy() || (self.senses.access)() != Access::Undecided {
            return;
        }
        self.asking = true;
        (self.senses.ask)(self.sink.clone());
        self.show(Caption::Notice("Allow the microphone and speech recognition when macOS asks".to_string()), now);
    }

    /// The key went down. The words that are done with, if this was the end
    /// of it, are returned: they are to be typed.
    pub fn pressed(&mut self, now: Instant) -> Option<String> {
        if !self.dictation.busy() {
            // To begin, the system must have allowed it.
            match (self.senses.access)() {
                Access::Ready => {}
                Access::Undecided => {
                    if !self.asking {
                        self.asking = true;
                        (self.senses.ask)(self.sink.clone());
                    }
                    self.show(
                        Caption::Notice("Allow the microphone and speech recognition when macOS asks".to_string()),
                        now,
                    );
                    return None;
                }
                Access::Refused(why) => {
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
            Heard::Failed(why) => self.feed(Input::Failed(why), now),
            Heard::Level(level) => {
                self.level(level);
                None
            }
            Heard::Access(answer) => {
                self.asking = false;
                self.show(
                    match answer {
                        Ok(()) => Caption::Notice("Allowed. Press the key again, and talk".to_string()),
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

    /// Whether it is to be told about the passing of time.
    pub fn wants_ticks(&self) -> bool {
        self.dictation.busy() || self.hide_at.is_some()
    }

    /// Whether the microphone is open.
    pub fn listening(&self) -> bool {
        self.dictation.listening()
    }

    /// Says something on the pill, which goes by itself: something done, or
    /// something that could not be. (Dictation need not be on.)
    pub fn notice(&mut self, text: String, now: Instant) {
        self.show(Caption::Notice(text), now);
    }

    pub fn trouble(&mut self, text: String, now: Instant) {
        self.show(Caption::Failed(text), now);
    }

    /// Whether dictation would start now, if it was asked to, without asking
    /// the user anything: it is on, and the system has let it.
    pub fn ready(&self) -> bool {
        self.config.enabled && (self.senses.access)() == Access::Ready
    }

    /// Whether to type what was said, with Return after it.
    pub fn sends(&self) -> bool {
        self.config.send
    }

    /// What is on the screen, in words.
    pub fn describe(&self) -> Option<String> {
        Some(match self.caption.as_ref()? {
            Caption::Listening(words) => format!("listening \"{words}\""),
            Caption::Finishing(words) => format!("finishing \"{words}\""),
            Caption::Typed(words) => format!("typed \"{words}\""),
            Caption::Failed(why) => format!("failed: {why}"),
            Caption::Notice(words) => format!("notice: {words}"),
        })
    }

    fn feed(&mut self, input: Input, now: Instant) -> Option<String> {
        let mut typed = None;
        let mut effects: VecDeque<Effect> = self.dictation.step(input, now).into();
        while let Some(effect) = effects.pop_front() {
            match effect {
                Effect::Listen => {
                    let settings = Settings {
                        language: self.config.language.clone(),
                        on_device: self.config.on_device,
                    };
                    match (self.senses.listen)(&settings, self.sink.clone()) {
                        Ok(ear) => self.ear = Some(ear),
                        // Not a microphone to open: that is how it ends.
                        Err(why) => effects.extend(self.dictation.step(Input::Failed(why), now)),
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
        // The microphone is not kept for a dictation that is over.
        if !self.dictation.busy() {
            self.ear = None;
        }
        typed
    }

    fn show(&mut self, caption: Caption, now: Instant) {
        self.hide_at = match caption {
            Caption::Typed(_) => Some(now + TYPED_SHOWN),
            Caption::Failed(_) | Caption::Notice(_) => Some(now + TROUBLE_SHOWN),
            Caption::Listening(_) | Caption::Finishing(_) => None,
        };
        #[cfg(target_os = "macos")]
        if !self.scripted {
            if self.hud.is_none() {
                self.hud = objc2::MainThreadMarker::new().map(crate::hud::Hud::new);
            }
            if let Some(hud) = &self.hud {
                hud.show(&caption);
            }
        }
        self.caption = Some(caption);
    }

    fn hide(&mut self) {
        self.hide_at = None;
        self.caption = None;
        #[cfg(target_os = "macos")]
        if let Some(hud) = &self.hud {
            hud.hide();
        }
    }

    fn level(&mut self, level: f32) {
        #[cfg(target_os = "macos")]
        if let Some(hud) = self.hud.as_ref().filter(|_| !self.scripted) {
            hud.level(level);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::VoiceMode;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A microphone that records what it is asked.
    struct Mic;

    static OPENED: AtomicUsize = AtomicUsize::new(0);
    static STOPPED: AtomicUsize = AtomicUsize::new(0);
    static CANCELLED: AtomicUsize = AtomicUsize::new(0);
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    /// The tests share the counters above, one at a time.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    impl Ear for Mic {
        fn stop(&self) {
            STOPPED.fetch_add(1, Ordering::SeqCst);
        }
        fn cancel(&self) {
            CANCELLED.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn open(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
        OPENED.fetch_add(1, Ordering::SeqCst);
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
        ASKED.fetch_add(1, Ordering::SeqCst);
    }

    fn voice(access: fn() -> Access, listen: Listen) -> Voice {
        OPENED.store(0, Ordering::SeqCst);
        STOPPED.store(0, Ordering::SeqCst);
        CANCELLED.store(0, Ordering::SeqCst);
        ASKED.store(0, Ordering::SeqCst);
        let config = VoiceConfig { mode: VoiceMode::Hold, ..VoiceConfig::default() };
        Voice::new(config, Senses { access, ask, listen }, true).0
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn what_is_said_while_the_key_is_held_is_given_back_to_be_typed() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(OPENED.load(Ordering::SeqCst), 1);
        assert!(voice.listening());
        assert_eq!(voice.describe().as_deref(), Some("listening \"\""));
        voice.heard(Heard::Words("fix the".into()), t0 + secs(1));
        voice.heard(Heard::Words("fix the login".into()), t0 + secs(2));
        assert_eq!(voice.describe().as_deref(), Some("listening \"fix the login\""));
        assert_eq!(voice.released(t0 + secs(3)), None);
        assert_eq!(STOPPED.load(Ordering::SeqCst), 1);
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
    fn nothing_is_opened_without_the_systems_leave() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(refused, open);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(OPENED.load(Ordering::SeqCst), 0);
        assert_eq!(voice.describe().as_deref(), Some("failed: The microphone is off for Cursio"));
        assert!(!voice.listening());
        // It says so for a while, and then it is gone.
        voice.tick(t0 + secs(5));
        assert_eq!(voice.describe(), None);
    }

    #[test]
    fn the_user_is_asked_once_and_told_to_try_again() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(undecided, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.released(t0 + Duration::from_millis(100));
        voice.pressed(t0 + secs(1));
        // The second press, with the system's dialog still up, asks nothing.
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);
        assert_eq!(OPENED.load(Ordering::SeqCst), 0);
        assert!(voice.describe().unwrap().starts_with("notice: Allow the microphone"));
        voice.heard(Heard::Access(Ok(())), t0 + secs(5));
        assert!(voice.describe().unwrap().starts_with("notice: Allowed"));
        voice.heard(Heard::Access(Err("Speech Recognition is off for Cursio".into())), t0 + secs(6));
        assert_eq!(voice.describe().as_deref(), Some("failed: Speech Recognition is off for Cursio"));
    }

    #[test]
    fn the_user_can_be_asked_without_the_key() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(undecided, open);
        let t0 = Instant::now();
        voice.ask_access(t0);
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);
        assert!(voice.describe().unwrap().starts_with("notice: Allow the microphone"));
        // The question is on the screen: asking again asks nothing more.
        voice.ask_access(t0 + secs(1));
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);
        // Answered, it can be asked again (the system decides if it shows anything).
        voice.heard(Heard::Access(Ok(())), t0 + secs(3));
        voice.ask_access(t0 + secs(4));
        assert_eq!(ASKED.load(Ordering::SeqCst), 2);
        // Nothing is asked of what is decided already, either way.
        for access in [allowed as fn() -> Access, refused] {
            let mut decided = self::voice(access, open);
            decided.ask_access(t0);
            assert_eq!(ASKED.load(Ordering::SeqCst), 0, "{:?}", access());
            assert_eq!(decided.describe(), None);
        }
    }

    #[test]
    fn a_microphone_that_will_not_open_is_reported_and_not_kept() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(allowed, broken);
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        assert_eq!(voice.describe().as_deref(), Some("failed: The microphone would not open"));
        assert!(!voice.listening());
        assert!(!voice.dictation.busy());
        // The key coming up afterwards starts nothing.
        assert_eq!(voice.released(t0 + secs(1)), None);
        assert_eq!(OPENED.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_dictation_that_ends_without_words_leaves_nothing_to_type() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.released(t0 + secs(2));
        assert_eq!(voice.heard(Heard::Said(String::new()), t0 + secs(2)), None);
        assert_eq!(voice.describe().as_deref(), Some("failed: Heard nothing"));
    }

    #[test]
    fn the_microphone_is_given_up_when_the_recognizer_does_not_answer() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.heard(Heard::Words("run it".into()), t0 + secs(1));
        voice.released(t0 + secs(2));
        // It never gives its last words: what was heard is used.
        let typed = voice.tick(t0 + secs(6));
        assert_eq!(typed.as_deref(), Some("run it"));
        assert_eq!(CANCELLED.load(Ordering::SeqCst), 1);
        assert!(!voice.dictation.busy());
    }

    #[test]
    fn levels_and_news_that_comes_late_do_no_harm() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut voice = voice(allowed, open);
        let t0 = Instant::now();
        assert_eq!(voice.heard(Heard::Level(0.5), t0), None);
        assert_eq!(voice.heard(Heard::Words("late".into()), t0), None);
        assert_eq!(voice.describe(), None);
        assert!(!voice.wants_ticks());
    }
}
