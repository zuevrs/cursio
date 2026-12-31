//! Dictation: the key, the words that are heard, and what comes of them.
//!
//! This is only the order of things, so that it can be tried without a
//! microphone: the system's recognizer says what it hears through
//! [`Input`], and what is to be done (listen, say something on the screen,
//! type) comes back as [`Effect`]s.

use crate::config::VoiceMode as Mode;
use crate::speech::mic_priority::{HoldOrToggle, Recording};
use std::time::{Duration, Instant};

// The words that send: a word said last that presses Return in place of being typed (`voice.send_words`, b3379).
mod send_words;
pub use send_words::{parse_words, typing, words_line, Typing};
// What a person's corrected words (`[[voice_term]]`) do to the words that were heard, and the offer to keep a correction that was made by hand (`chat_ui/dictation_terms.rs`).
pub mod terms;
// Where the words of a talk go in the draft of a Thread, kept true while the person writes on (`chat_ui/dictation_seat.rs`).
mod place;
pub use place::Place;
// Where the words that a talk wrote stand in the draft, kept true the same way, so that a word that was put right by hand there is found (`chat_ui/dictation_terms.rs`).
mod span;
pub use span::Span;
// The sound of one failed talk, held in memory for a short while when the person asked for that (`[voice] keep_failed`), and what hears it again on this computer.
pub mod again;
pub mod cleanup;
pub mod keep;

/// The one physical shortcut in flight. A late release can only finish the
/// original talk, even if a call arrived or the recognizer ended meanwhile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owner {
    Call,
    Dictation(u64),
    Retired,
}

#[derive(Default)]
pub(crate) struct TalkKey {
    held: Option<Owner>,
}

impl TalkKey {
    pub(crate) fn down(&mut self, owner: Owner) -> bool {
        if self.held.is_some() { return false }
        self.held = Some(owner);
        true
    }

    /// Device loss or cancellation ends ownership. Keep suppressing repeats
    /// until this physical key is released.
    pub(crate) fn retire(&mut self, id: u64) {
        if self.held == Some(Owner::Dictation(id)) { self.held = Some(Owner::Retired); }
    }

    pub(crate) fn release(&mut self) -> Option<Owner> { self.held.take() }

    pub(crate) fn active(&self) -> bool { self.held.is_some() }
}

// Voice also receives synthetic taps from the menu and the recording strip.
// Pass the physical gesture and cached settings only through the synchronous
// press dispatch. A permission prompt may consume it without opening a talk.
pub(crate) struct Shortcut {
    mode: Mode,
    options: TranscriptOptions,
}

thread_local! {
    static SHORTCUT: std::cell::RefCell<Option<Shortcut>> = const { std::cell::RefCell::new(None) };
}

impl Shortcut {
    pub(crate) fn new(voice: &crate::config::VoiceConfig, reports_release: bool) -> Self {
        let mode = if reports_release { voice.mode } else { Mode::Toggle };
        Self { mode, options: TranscriptOptions::from_voice(voice) }
    }

    pub(crate) fn press<R>(self, press: impl FnOnce() -> R) -> R {
        let previous = SHORTCUT.replace(Some(self));
        let result = press();
        SHORTCUT.set(previous);
        result
    }
}

/// The legacy synthetic tap gesture. A physical Hold has no minimum duration.
pub const HOLD: Duration = Duration::from_millis(400);
/// Without the key held, this long without a new word is the end of it.
pub const PAUSE: Duration = Duration::from_millis(2500);
/// Without the key held, this long with not a word is given up on.
pub const NOTHING: Duration = Duration::from_secs(8);
/// The recognizer takes about a minute of speech at the most.
pub const LONGEST: Duration = Duration::from_secs(55);
/// After the audio has ended, the last words are waited for this long.
pub const FINISH: Duration = Duration::from_secs(3);
/// The same where the recognizer answers a phrase at a time, as the one on this computer does: the last phrase is heard when the audio ends, and the program that hears it may have to start first. It
/// answers or fails by its own limits (`speech::local::engine::Limits`: thirty seconds and the length of the sound), so this is the end of what is waited for, not what it takes; the words that
/// were heard are typed if it comes to it.
pub const FINISH_PHRASES: Duration = Duration::from_secs(45);

/// What the user is shown while it goes on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Caption {
    /// The microphone is open; these are the words so far.
    Listening(String),
    /// The audio is over, and the last of the words is awaited.
    Finishing(String),
    /// These words were typed.
    Typed(String),
    /// It did not work, and why.
    Failed(String),
    /// A word about something else: what the user is to do.
    Notice(String),
}

/// What the world tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// The key went down.
    Down,
    /// The key came up.
    Up,
    /// The words recognized so far, which may still change.
    Heard(String),
    /// The recognizer is done, and these are the words.
    Said(String),
    /// The recognizer could not go on.
    Failed(String),
    /// Time has passed.
    Tick,
    /// The person gave it up (`Cancel recording` in the strip over a Thread's field): nothing is typed, and what was heard is let go.
    Cancel,
    /// Speech is in the sound, with no word to show for it yet: a recognizer that answers a phrase at a time (`FINISH_PHRASES`) changes its words only when a phrase is over, so while one is being
    /// said a tap that listens on is not over for the silence of the words.
    Sound,
}

/// What the strip over a Thread's field shows of a dictation that is on (b3286): where it is, the words heard so far or the reason it could not begin, and the last
/// loudness of the microphone, newest last, each from 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub stage: Stage,
    pub words: String,
    pub levels: Vec<f32>,
}

/// Where a dictation is, for the strip over the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The microphone is open.
    Listening,
    /// The audio is over, and the last of the words is awaited.
    Processing,
    /// There was no way to listen, and why.
    Unavailable,
    /// The talk failed and its sound is kept for a second try on this computer: `Retry` and `Discard`, and why it failed.
    Retry,
    /// The kept sound is being heard again.
    Retrying,
    /// The talk failed and there is no way to hear it again here, and why: `Discard` puts the strip away.
    NoRetry,
}

/// What is to be done about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Open the microphone.
    Listen,
    /// Close it, and have the recognizer give its last words.
    Stop,
    /// Close it, and forget the rest.
    Cancel,
    /// Show this.
    Show(Caption),
    /// Type these words into the pane.
    Type(String),
}

enum Phase {
    Idle,
    Listening {
        since: Instant,
        /// The key is down.
        held: bool,
        text: String,
        /// When something was last heard: the words changed, or there was speech in the sound (`Input::Sound`).
        heard_at: Instant,
    },
    Finishing {
        since: Instant,
        text: String,
    },
}

// There is one live dictation per UI thread. The strip follows that talk across
// panes and needs only its language, never the transcript or the full config.
thread_local! {
    pub(crate) static FILLER_LANGUAGE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[derive(Default)]
pub(crate) struct TranscriptOptions {
    pub(crate) filler_language: Option<String>,
    cleanup_enabled: bool,
}

impl TranscriptOptions {
    pub(crate) fn from_voice(voice: &crate::config::VoiceConfig) -> Self {
        let filler_language = voice.strip_fillers.then(|| {
            #[cfg(any(target_os = "macos", windows, test))]
            let language = crate::voice::language_for(&voice.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()));
            #[cfg(not(any(target_os = "macos", windows, test)))]
            let language = voice.language.clone();
            if language.is_empty() { crate::host::system_languages().into_iter().next().unwrap_or_default() } else { language }
        });
        Self { filler_language, cleanup_enabled: voice.cleanup_enabled }
    }

    fn finish(&self, mut typed: Typing) -> Typing {
        if let Some(language) = &self.filler_language && !typed.text.is_empty() {
            typed.text = cleanup::strip_fillers(&typed.text, language);
            if typed.text.is_empty() { typed.send = false; }
        }
        let options = cleanup::CleanupOptions { enabled: self.cleanup_enabled };
        if let Some(request) = options.request(&typed.text, "") {
            // No cleanup service is configured here. Keep the local transcript without sending context.
            typed.text = request.skip();
        }
        typed
    }
}

pub struct Dictation {
    gesture: HoldOrToggle,
    transcript: TranscriptOptions,
    mode: Mode,
    shortcut: Option<Mode>,
    draft_only: bool,
    phase: Phase,
    /// How long the last words are waited for after the audio has ended: `FINISH`, or `FINISH_PHRASES` for the talk that a recognizer of phrases hears.
    finish_wait: Duration,
}

/// Words as they are typed: one line, single spaces, nothing that would be
/// taken for a key.
pub fn tidy(words: &str) -> String {
    words
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Dictation {
    pub fn new(mode: Mode) -> Dictation {
        Dictation { gesture: HoldOrToggle::default(), transcript: TranscriptOptions::default(), mode, shortcut: None, draft_only: false, phase: Phase::Idle, finish_wait: FINISH }
    }

    /// How long the last words are waited for after the audio has ended, from the next time it does: the recognizer that hears the talk that is about to begin says how long it takes.
    pub fn wait_for_the_last_words(&mut self, wait: Duration) {
        self.finish_wait = wait;
    }

    /// A timeout, failure or empty final can salvage partial words for review only.
    pub(crate) fn draft_only(&self) -> bool {
        self.draft_only
    }

    /// Recovered words stay literal, even if the last word usually submits the draft.
    pub fn delivery(&self, words: &str, send: bool, commands: &[String]) -> Typing {
        if self.draft_only {
            typing(words, false, &[])
        } else {
            // Resolve send commands before removing fillers so cleanup can never create a command.
            self.transcript.finish(typing(words, send, commands))
        }
    }

    /// The microphone is open or its last words are awaited.
    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    /// Whether the microphone is open.
    pub fn listening(&self) -> bool {
        matches!(self.phase, Phase::Listening { .. })
    }

    pub fn step(&mut self, input: Input, now: Instant) -> Vec<Effect> {
        match (input, &mut self.phase) {
            (Input::Down, Phase::Idle) => {
                self.shortcut = SHORTCUT.take().map(|shortcut| {
                    self.transcript = shortcut.options;
                    shortcut.mode
                });
                #[cfg(not(test))]
                if self.shortcut.is_none() {
                    self.transcript = TranscriptOptions::from_voice(&crate::config::Config::load().0.voice);
                }
                FILLER_LANGUAGE.set(self.transcript.filler_language.clone());
                if self.shortcut.unwrap_or(self.mode) == Mode::Auto {
                    self.gesture.reset();
                    let _ = self.gesture.down(now);
                }
                self.draft_only = false;
                self.phase = Phase::Listening {
                    since: now,
                    held: true,
                    text: String::new(),
                    heard_at: now,
                };
                vec![Effect::Listen, Effect::Show(Caption::Listening(String::new()))]
            }
            (Input::Down, Phase::Listening { .. }) if self.shortcut == Some(Mode::Hold) && SHORTCUT.with(|s| s.borrow().is_some()) => Vec::new(),
            (Input::Down, Phase::Listening { held, .. }) if self.shortcut.unwrap_or(self.mode) == Mode::Auto => {
                let _ = self.gesture.down(now);
                *held = true;
                Vec::new()
            }
            // The key again: that was enough.
            (Input::Down, Phase::Listening { text, .. }) => {
                let text = std::mem::take(text);
                self.finish(text, now)
            }
            (Input::Up, Phase::Listening { since, held, text, .. }) if *held => {
                *held = false;
                let elapsed = now.saturating_duration_since(*since);
                if self.shortcut == Some(Mode::Hold) || (self.shortcut.is_none() && self.mode == Mode::Hold && elapsed >= HOLD)
                    || (self.shortcut.unwrap_or(self.mode) == Mode::Auto && self.gesture.up(now) == Some(Recording::Stop)) {
                    let text = std::mem::take(text);
                    self.finish(text, now)
                } else {
                    // A tap: it listens on.
                    Vec::new()
                }
            }
            (Input::Heard(words), Phase::Listening { text, heard_at, .. }) => {
                if *text == words {
                    return Vec::new();
                }
                *text = words.clone();
                *heard_at = now;
                vec![Effect::Show(Caption::Listening(words))]
            }
            (Input::Sound, Phase::Listening { heard_at, .. }) => {
                *heard_at = now;
                Vec::new()
            }
            (Input::Heard(words), Phase::Finishing { text, .. }) => {
                if *text == words {
                    return Vec::new();
                }
                *text = words.clone();
                vec![Effect::Show(Caption::Finishing(words))]
            }
            (Input::Said(words), Phase::Listening { text, .. } | Phase::Finishing { text, .. }) => {
                // The recognizer ended on its own, or when asked. An empty
                // end keeps what was heard on the way.
                self.draft_only = tidy(&words).is_empty();
                let words = if self.draft_only { std::mem::take(text) } else { words };
                self.conclude(&words, None)
            }
            (Input::Failed(why), Phase::Listening { text, .. } | Phase::Finishing { text, .. }) => {
                // Words that were heard are not thrown away for what went
                // wrong after them.
                let heard = std::mem::take(text);
                self.draft_only = true;
                self.conclude(&heard, Some(why))
            }
            (Input::Tick, Phase::Listening { since, held, text, heard_at }) => {
                let age = now.saturating_duration_since(*since);
                let quiet = now.saturating_duration_since(*heard_at);
                let words = tidy(text);
                if age >= LONGEST || (!*held && !words.is_empty() && quiet >= PAUSE) {
                    let text = std::mem::take(text);
                    self.finish(text, now)
                } else if !*held && words.is_empty() && quiet >= NOTHING {
                    self.phase = Phase::Idle;
                    vec![Effect::Cancel, Effect::Show(Caption::Failed(tr!("Heard nothing").to_string()))]
                } else {
                    Vec::new()
                }
            }
            (Input::Tick, Phase::Finishing { since, text }) => {
                if now.saturating_duration_since(*since) < self.finish_wait {
                    return Vec::new();
                }
                let heard = std::mem::take(text);
                let mut effects = vec![Effect::Cancel];
                self.draft_only = true;
                effects.extend(self.conclude(&heard, None));
                effects
            }
            // Cancel in the strip over the field: the microphone is closed and nothing is typed, whether the audio is still on or its last words are awaited.
            (Input::Cancel, Phase::Listening { .. } | Phase::Finishing { .. }) => {
                self.phase = Phase::Idle;
                vec![Effect::Cancel]
            }
            // Anything else is late news, or a key pressed at a bad time.
            _ => Vec::new(),
        }
    }

    /// The audio ends; the last words are awaited.
    fn finish(&mut self, text: String, now: Instant) -> Vec<Effect> {
        self.phase = Phase::Finishing { since: now, text: text.clone() };
        vec![Effect::Stop, Effect::Show(Caption::Finishing(text))]
    }

    /// It is over: what was said is typed, or the user is told why not.
    fn conclude(&mut self, words: &str, why: Option<String>) -> Vec<Effect> {
        self.phase = Phase::Idle;
        let words = tidy(words);
        match (words.is_empty(), why) {
            (false, _) => vec![Effect::Type(words.clone()), Effect::Show(Caption::Typed(words))],
            (true, Some(why)) => vec![Effect::Cancel, Effect::Show(Caption::Failed(why))],
            (true, None) => vec![Effect::Show(Caption::Failed(tr!("Heard nothing").to_string()))],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_survives_repeat_and_releases_once_on_loss_or_up() {
        let mut key = TalkKey::default();
        for owner in [Owner::Dictation(1), Owner::Call, Owner::Dictation(2)] {
            assert!(key.down(owner));
            assert!(!key.down(Owner::Call));
            assert_eq!(key.release(), Some(owner));
            assert_eq!(key.release(), None);
            assert!(!key.active());
        }
        assert!(key.down(Owner::Dictation(3)));
        key.retire(3);
        assert!(!key.down(Owner::Dictation(4)));
        assert_eq!(key.release(), Some(Owner::Retired));
        assert!(key.down(Owner::Dictation(4)));
        key.retire(3);
        assert_eq!(key.release(), Some(Owner::Dictation(4)));
    }

    #[test]
    fn physical_hold_finishes_even_a_short_press_and_windows_can_toggle() {
        let voice = crate::config::VoiceConfig::default();
        let now = Instant::now();
        for release in [true, false] {
            let mut d = Dictation::new(Mode::Hold);
            let down = |d: &mut Dictation| Shortcut::new(&voice, release).press(|| d.step(Input::Down, now));
            assert!(down(&mut d).contains(&Effect::Listen));
            if release {
                assert!(down(&mut d).is_empty());
                assert!(d.step(Input::Up, now).contains(&Effect::Stop));
            } else {
                assert!(down(&mut d).contains(&Effect::Stop));
            }
            assert!(d.step(Input::Up, now).is_empty());
            assert!(!d.listening());
        }
    }

    #[test]
    fn auto_ignores_repeat_and_resets_after_cancellation() {
        let mut d = Dictation::new(Mode::Auto);
        let now = Instant::now();
        d.step(Input::Down, now);
        assert!(d.step(Input::Down, now).is_empty());
        assert!(d.step(Input::Up, now).is_empty());
        d.step(Input::Down, now);
        assert!(d.step(Input::Up, now).contains(&Effect::Stop));
        d.step(Input::Cancel, now);
        d.step(Input::Down, now);
        assert!(d.step(Input::Up, now + secs(1)).contains(&Effect::Stop));
    }

    #[test]
    fn fillers_cannot_authorize_return_or_change_recovered_words() {
        let mut d = Dictation::new(Mode::Auto);
        d.transcript = TranscriptOptions { filler_language: Some("en".into()), cleanup_enabled: true };
        let commands = ["send".to_string()];
        assert_eq!(d.delivery("um edit send", false, &commands), Typing { text: "edit".into(), send: true });
        assert_eq!(d.delivery("edit send uh", false, &commands), Typing { text: "edit send".into(), send: false });
        assert_eq!(d.delivery("uh", true, &commands), Typing { text: String::new(), send: false });
        d.draft_only = true;
        assert_eq!(d.delivery("um send", true, &commands), Typing { text: "um send".into(), send: false });
    }

    #[test]
    fn only_a_nonempty_final_can_authorize_return() {
        let mut d = Dictation::new(Mode::Toggle);
        let now = Instant::now();
        for end in [Input::Failed("offline".into()), Input::Said(" ".into()), Input::Tick] {
            d.step(Input::Down, now);
            d.step(Input::Heard("draft send".into()), now);
            d.step(Input::Down, now);
            let result = d.step(end, now + FINISH);
            assert_eq!(typed(&result), Some("draft send"));
            let draft = d.delivery(typed(&result).unwrap(), true, &["send".into()]);
            assert!(!draft.send);
            assert_eq!(draft.text, "draft send");
            assert!(d.step(Input::Said("late".into()), now).is_empty());
            d.step(Input::Down, now);
            d.step(Input::Said("final".into()), now);
            assert!(d.delivery("final send", false, &["send".into()]).send);
        }
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn typed(effects: &[Effect]) -> Option<&str> {
        effects.iter().find_map(|effect| match effect {
            Effect::Type(words) => Some(words.as_str()),
            _ => None,
        })
    }

    #[test]
    fn words_are_typed_one_line_with_single_spaces() {
        assert_eq!(tidy("  hello \n there\tworld  "), "hello there world");
        assert_eq!(tidy("rm\u{1b}[31m -rf"), "rm [31m -rf");
        assert_eq!(tidy("\n\r "), "");
        assert_eq!(tidy("привет  мир"), "привет мир");
    }

    #[test]
    fn what_is_said_while_the_key_is_held_is_typed_when_it_is_let_go() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        assert_eq!(
            d.step(Input::Down, t0),
            vec![Effect::Listen, Effect::Show(Caption::Listening(String::new()))]
        );
        assert!(d.listening());
        assert_eq!(
            d.step(Input::Heard("hello".into()), t0 + secs(1)),
            vec![Effect::Show(Caption::Listening("hello".into()))]
        );
        // The same words again are not news.
        assert!(d.step(Input::Heard("hello".into()), t0 + secs(1)).is_empty());
        d.step(Input::Heard("hello world".into()), t0 + secs(2));
        assert_eq!(
            d.step(Input::Up, t0 + secs(3)),
            vec![Effect::Stop, Effect::Show(Caption::Finishing("hello world".into()))]
        );
        assert!(!d.listening());
        assert!(d.busy());
        let end = d.step(Input::Said("Hello world.".into()), t0 + secs(3));
        assert_eq!(typed(&end), Some("Hello world."));
        assert_eq!(end.last(), Some(&Effect::Show(Caption::Typed("Hello world.".into()))));
        assert!(!d.busy());
    }

    #[test]
    fn a_tap_listens_until_a_pause_in_the_words() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        // Let go at once: it is not push to talk, it listens on.
        assert!(d.step(Input::Up, t0 + Duration::from_millis(120)).is_empty());
        assert!(d.listening());
        d.step(Input::Heard("fix the login".into()), t0 + secs(2));
        // Not yet a pause.
        assert!(d.step(Input::Tick, t0 + secs(3)).is_empty());
        let end = d.step(Input::Tick, t0 + secs(5));
        assert_eq!(end[0], Effect::Stop);
        assert!(!d.listening() && d.busy());
        let end = d.step(Input::Said("fix the login".into()), t0 + secs(5));
        assert_eq!(typed(&end), Some("fix the login"));
    }

    #[test]
    fn a_tap_and_then_the_key_again_ends_it() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + Duration::from_millis(100));
        d.step(Input::Heard("one two".into()), t0 + secs(1));
        let effects = d.step(Input::Down, t0 + secs(2));
        assert_eq!(effects[0], Effect::Stop);
        // The key coming up after it is nothing.
        assert!(d.step(Input::Up, t0 + secs(2)).is_empty());
        assert_eq!(typed(&d.step(Input::Said("one two".into()), t0 + secs(2))), Some("one two"));
    }

    #[test]
    fn with_the_key_held_a_pause_is_not_the_end() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Heard("let me think".into()), t0 + secs(1));
        // Ten seconds of silence while the key is down: it still listens.
        assert!(d.step(Input::Tick, t0 + secs(11)).is_empty());
        assert!(d.listening());
        // But not for ever: the recognizer takes a minute at the most.
        assert_eq!(d.step(Input::Tick, t0 + LONGEST + secs(1))[0], Effect::Stop);
    }

    #[test]
    fn in_toggle_mode_letting_go_of_the_key_changes_nothing() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Toggle);
        d.step(Input::Down, t0);
        d.step(Input::Heard("hello".into()), t0 + secs(1));
        assert!(d.step(Input::Up, t0 + secs(2)).is_empty());
        assert!(d.listening());
        assert_eq!(d.step(Input::Down, t0 + secs(4))[0], Effect::Stop);
    }

    #[test]
    fn nothing_heard_is_said_so_and_nothing_is_typed() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + Duration::from_millis(100));
        assert_eq!(d.step(Input::Up, t0 + Duration::from_millis(100)), vec![]);
        // Hands free, and not a word: it gives up.
        assert!(d.step(Input::Tick, t0 + secs(5)).is_empty());
        assert_eq!(
            d.step(Input::Tick, t0 + secs(9)),
            vec![Effect::Cancel, Effect::Show(Caption::Failed("Heard nothing".into()))]
        );
        assert!(!d.busy());

        // Held, let go, and the recognizer has nothing to say.
        d.step(Input::Down, t0 + secs(20));
        d.step(Input::Up, t0 + secs(23));
        let end = d.step(Input::Said(String::new()), t0 + secs(23));
        assert_eq!(typed(&end), None);
        assert_eq!(end, vec![Effect::Show(Caption::Failed("Heard nothing".into()))]);
    }

    #[test]
    fn an_end_without_words_keeps_what_was_heard_on_the_way() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Heard("open the file".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        assert_eq!(typed(&d.step(Input::Said("  ".into()), t0 + secs(2))), Some("open the file"));
    }

    #[test]
    fn a_recognizer_that_does_not_answer_is_given_up_on_with_what_it_had() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Heard("run the tests".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        assert!(d.step(Input::Tick, t0 + secs(3)).is_empty());
        let end = d.step(Input::Tick, t0 + secs(6));
        assert_eq!(end[0], Effect::Cancel);
        assert_eq!(typed(&end), Some("run the tests"));
        assert!(!d.busy());
    }

    #[test]
    fn a_failure_says_why_and_a_failure_after_words_keeps_the_words() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        let end = d.step(Input::Failed("The microphone is off".into()), t0);
        assert_eq!(
            end,
            vec![Effect::Cancel, Effect::Show(Caption::Failed("The microphone is off".into()))]
        );
        // The key coming up afterwards is nothing.
        assert!(d.step(Input::Up, t0 + secs(1)).is_empty());

        d.step(Input::Down, t0 + secs(2));
        d.step(Input::Heard("half a sentence".into()), t0 + secs(3));
        let end = d.step(Input::Failed("network".into()), t0 + secs(4));
        assert_eq!(typed(&end), Some("half a sentence"));
        assert!(!d.busy());
    }

    #[test]
    fn news_that_comes_late_is_ignored() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        assert!(d.step(Input::Heard("late".into()), t0).is_empty());
        assert!(d.step(Input::Said("late".into()), t0).is_empty());
        assert!(d.step(Input::Failed("late".into()), t0).is_empty());
        assert!(d.step(Input::Up, t0).is_empty());
        assert!(d.step(Input::Tick, t0).is_empty());
        // A key pressed while the last words are awaited waits its turn.
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + secs(2));
        assert!(d.busy() && !d.listening());
        assert!(d.step(Input::Down, t0 + secs(2)).is_empty());
        assert!(d.busy());
    }

    #[test]
    fn cancel_closes_the_microphone_while_it_is_open_and_while_the_last_words_are_awaited_and_types_nothing() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + Duration::from_millis(100));
        d.step(Input::Heard("delete everything".into()), t0 + secs(1));
        let end = d.step(Input::Cancel, t0 + secs(2));
        assert_eq!(end, vec![Effect::Cancel], "the microphone is closed, nothing is shown and nothing is typed");
        assert!(!d.busy());
        // The words that were being heard arrive late: they are news of a talk that is over.
        assert!(d.step(Input::Said("delete everything".into()), t0 + secs(2)).is_empty());
        // The same while the audio is over and its last words are awaited.
        d.step(Input::Down, t0 + secs(10));
        d.step(Input::Heard("run it".into()), t0 + secs(11));
        d.step(Input::Down, t0 + secs(12));
        assert!(d.busy() && !d.listening());
        assert_eq!(d.step(Input::Cancel, t0 + secs(12)), vec![Effect::Cancel]);
        assert!(!d.busy());
        assert!(d.step(Input::Said("run it".into()), t0 + secs(13)).is_empty(), "late words are not typed");
        // Nothing is going on: nothing to give up.
        assert!(d.step(Input::Cancel, t0 + secs(14)).is_empty());
    }

    #[test]
    fn the_last_phrase_of_a_recognizer_of_phrases_is_waited_for_as_long_as_it_says() {
        let t0 = Instant::now();
        // As it always was: three seconds, and then the words that were heard are typed.
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Heard("run the".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        assert!(d.step(Input::Tick, t0 + secs(4)).is_empty());
        let end = d.step(Input::Tick, t0 + secs(5));
        assert_eq!(end[0], Effect::Cancel);
        assert_eq!(typed(&end), Some("run the"));

        // The recognizer that answers a phrase at a time is waited for longer, and its last phrase is typed with the rest.
        let mut d = Dictation::new(Mode::Hold);
        d.wait_for_the_last_words(FINISH_PHRASES);
        d.step(Input::Down, t0);
        d.step(Input::Heard("run the".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        assert!(d.step(Input::Tick, t0 + secs(12)).is_empty());
        assert!(d.busy() && !d.listening());
        let end = d.step(Input::Said("run the tests".into()), t0 + secs(22));
        assert_eq!(typed(&end), Some("run the tests"));
        assert!(!d.busy());

        // Not for ever: when the wait is over the program is let go, and the words that were heard are typed, not lost.
        let mut d = Dictation::new(Mode::Hold);
        d.wait_for_the_last_words(FINISH_PHRASES);
        d.step(Input::Down, t0);
        d.step(Input::Heard("run the".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        assert!(d.step(Input::Tick, t0 + secs(2) + FINISH_PHRASES - secs(1)).is_empty());
        let end = d.step(Input::Tick, t0 + secs(2) + FINISH_PHRASES);
        assert_eq!(end[0], Effect::Cancel);
        assert_eq!(typed(&end), Some("run the"));
        assert!(!d.busy());
    }

    #[test]
    fn speech_in_the_sound_is_not_a_pause_in_the_words() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + Duration::from_millis(100));
        d.step(Input::Heard("fix the login".into()), t0 + secs(2));
        // A phrase is being said that has not been answered yet: the words stay as they are while the sound goes on.
        for at in 3..=8 {
            assert!(d.step(Input::Sound, t0 + secs(at)).is_empty());
            assert!(d.step(Input::Tick, t0 + secs(at)).is_empty(), "{at} s into the talk");
        }
        assert!(d.listening());
        // When the sound stops the pause is counted from there.
        assert!(d.step(Input::Tick, t0 + secs(10)).is_empty());
        assert_eq!(d.step(Input::Tick, t0 + secs(11))[0], Effect::Stop);
    }

    #[test]
    fn speech_in_the_sound_is_not_nothing_either() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        d.step(Input::Down, t0);
        d.step(Input::Up, t0 + Duration::from_millis(100));
        // A first phrase that takes ten seconds to say is not given up on for having no words yet.
        for at in 1..=10 {
            d.step(Input::Sound, t0 + secs(at));
        }
        assert!(d.step(Input::Tick, t0 + secs(11)).is_empty());
        assert!(d.listening());
        // Sound that stops is nothing again, from where it stopped.
        assert_eq!(
            d.step(Input::Tick, t0 + secs(18)),
            vec![Effect::Cancel, Effect::Show(Caption::Failed("Heard nothing".into()))]
        );
    }

    #[test]
    fn sound_is_no_news_to_a_dictation_that_is_not_listening() {
        let t0 = Instant::now();
        let mut d = Dictation::new(Mode::Hold);
        assert!(d.step(Input::Sound, t0).is_empty());
        assert!(!d.busy());
        d.step(Input::Down, t0);
        d.step(Input::Heard("run it".into()), t0 + secs(1));
        d.step(Input::Up, t0 + secs(2));
        // The last words are waited for from where the audio ended, not from sound that comes after it.
        assert!(d.step(Input::Sound, t0 + secs(4)).is_empty());
        let end = d.step(Input::Tick, t0 + secs(5));
        assert_eq!(end[0], Effect::Cancel);
        assert_eq!(typed(&end), Some("run it"));
    }
}
