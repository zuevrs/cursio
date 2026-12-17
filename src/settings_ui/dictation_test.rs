//! The test of Dictation: a card of the Dictation page where a person tries the microphone, the language and the recognizer before trusting them in a Thread.
//!
//! It is its own thing. It has its own phase, its own channel for what the microphone and the recognizer say, its own words and its own levels, and it holds them for as long as the
//! page is open. What is heard is shown in the field of the card and goes nowhere else: it is not typed into a pane, not sent, not put on the clipboard, not written to a file, a
//! log, a history or a draft, and the window is told nothing of it (the page emits no event for it, and `Dictation` of the window is never given a word). The microphone is opened by the
//! press of `Start` and by nothing else, never by a page that opens or a window that comes back, and what macOS asks of the person is asked by that press and no other.
//!
//! `Test` is the order of things, so that it can be tried without a microphone: what the world tells it comes in as calls, and what is to be done comes back as `Do`. The page
//! (this file below it) does what it asks for, with what the Mac gives it (`permissions_page::System`), and draws it.

use super::*;
use crate::speech::{Access, DICTATION_OFF, Ear, Heard, INTERRUPTED, Path, Settings, Sink, Trouble};
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use futures::future::{Either, select};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A test ends by itself after this long, whatever goes on: a microphone is not left open by a person who walked away.
pub(super) const LONGEST: Duration = Duration::from_secs(30);
/// With no word heard in this long the test gives up and says so.
pub(super) const NOTHING: Duration = Duration::from_secs(8);
/// After the audio has ended, the last words are awaited this long.
pub(super) const FINISH: Duration = Duration::from_secs(3);
/// How often the page looks at the clock, at what the Mac says of the microphone and at the input it listens to, while a test goes on.
const TICK: Duration = Duration::from_millis(250);
/// How many of the microphone's last levels are kept: one for each bar that the widest card draws.
pub(super) const LEVELS: usize = 160;
/// The name of the one stop of the Tab key that the button of the test keeps while it is Start, Stop or the way to the pane (what a script says to `ctlfocus`, and the line of the keyboard in the dump).
pub(super) const MAIN_STOP: &str = "dictation-test-main";
/// A bar of the chart, its gap, and how high the least and the most of them are.
const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 2.0;
const BAR_LEAST: f32 = 2.0;
const BAR_MOST: f32 = 26.0;
/// The room of the field of words: it holds three lines before it grows.
const FIELD_LEAST: f32 = 72.0;

/// The title of the card, the line under it, and the words that find it in a search.
pub(super) const TITLE: &str = tr_const!("Test dictation");
const ABOUT: &str = tr_const!("Try your voice here. What you say stays in this field: nothing is typed, sent or saved");
const WORDS: &str = "dictation test try voice microphone mic speech recognition record listen level hear sample safe";

/// Whether the page offers the test: the Mac's own recognizer hears the words, and so do the recognizers that a Windows PC lists (`pc_voice`); no other system here has one. A test draws the pages
/// as a Mac does on every system (`mac_only::windows_here`), and the card is there for it as the table of rows and the doors to them say it is.
pub(super) fn offered() -> bool {
    cfg!(any(target_os = "macos", windows, test))
}

/// The pane of the system's settings where the leave to listen is given: the Privacy settings of Windows for the microphone, and on a Mac the Microphone pane, or the Speech Recognition pane where that is what is off.
fn voice_pane(voice: &speech::Standing) -> &'static str {
    #[cfg(any(windows, test))]
    {
        if mac_only::windows_here() {
            return crate::voice::call::WINDOWS_MICROPHONE_PANE;
        }
    }
    permissions_page::Standings::pane_for_voice(voice)
}

/// What the button that opens that pane says: the Mac's System Settings, and the Settings of Windows.
fn open_settings_words() -> &'static str {
    if mac_only::windows_here() { tr!("Open Windows settings") } else { permissions_page::open_system_settings() }
}

/// The row of the table of the search that goes with the card: its name and its words, as the page's card has them (the line under the heading is drawn by the page and is no part of the card).
pub(super) fn searchable() -> (&'static str, String, &'static str, Option<&'static str>) {
    (tr!(TITLE), String::new(), WORDS, None)
}

/// Where a test is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    /// Nothing goes on.
    Idle,
    /// macOS asked, and its question is on the screen.
    Asking,
    /// The microphone is open.
    Listening,
    /// The audio is over, and the last words are awaited.
    Finishing,
}

/// Why a test that was going on is ended from outside, by what the page sees and the person did not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Leave {
    /// The page was left or the window is closing: nothing is kept.
    Gone,
    /// The Mac listens to another input now.
    Device,
    /// What the test hears in (the language, or whether the voice stays on the Mac) was changed.
    Setting,
}

/// What the card says under the field when something ended or could not begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Note {
    /// macOS asked and the person said yes: nothing is opened for the answer; `Start` is pressed again.
    Allowed,
    /// macOS does not let Cursio listen, and why, in its words.
    Refused(String),
    /// Nothing was heard.
    Nothing,
    /// It could not go on, and why.
    Failed(String),
    /// It was ended from outside.
    Stopped(Leave),
    /// Siri and Dictation are switched off on this Mac. That is no refusal of the microphone or of speech recognition, and nothing in Privacy & Security mends it: the switch is in the Keyboard
    /// settings, which the card offers, and the next try is the person's own press of `Start`.
    DictationOff,
    /// The recognizer was cut off while it listened. Nothing is wrong with what the Mac allows, and another press of `Start` is the try.
    Interrupted,
}

/// What is to be done about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Do {
    /// Have macOS ask (its own questions).
    Ask,
    /// Open the microphone.
    Listen,
    /// Close it, and have the recognizer give its last words.
    Stop,
    /// Close it and let go of everything of this run: nothing it says after this is heard by anyone.
    Drop,
}

/// The order of a test, with no microphone in it.
#[derive(Debug)]
pub(super) struct Test {
    phase: Phase,
    /// Which run what comes belongs to: each press that begins something is a new one, and news of an older one is late.
    run: u64,
    words: String,
    /// The microphone's last levels, newest last, each from 0 to 1.
    levels: VecDeque<f32>,
    note: Option<Note>,
    began: Instant,
    stopped: Instant,
}

impl Default for Test {
    fn default() -> Test {
        let now = Instant::now();
        Test { phase: Phase::Idle, run: 0, words: String::new(), levels: VecDeque::new(), note: None, began: now, stopped: now }
    }
}

impl Test {
    pub(super) fn phase(&self) -> Phase {
        self.phase
    }

    /// Which run is the one that counts: what comes with another number is late.
    pub(super) fn run(&self) -> u64 {
        self.run
    }

    /// The words heard so far, or all that was said in the last test.
    pub(super) fn words(&self) -> &str {
        &self.words
    }

    /// The last levels of the microphone, newest last.
    pub(super) fn levels(&self) -> impl Iterator<Item = f32> + '_ {
        self.levels.iter().copied()
    }

    pub(super) fn note(&self) -> Option<&Note> {
        self.note.as_ref()
    }

    /// Whether anything goes on: a question, the microphone, or the last words that are awaited.
    pub(super) fn busy(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Whether the microphone may be open: while it listens and while the last words are awaited.
    pub(super) fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Listening | Phase::Finishing)
    }

    /// The word of the phase for the dump that scripts read.
    pub(super) fn word(&self) -> &'static str {
        match self.phase {
            Phase::Idle => "idle",
            Phase::Asking => "asking",
            Phase::Listening => "listening",
            Phase::Finishing => "finishing",
        }
    }

    /// `Start` was pressed, and macOS says `access` of the microphone and the speech recognition. Where it lets Cursio listen the microphone is opened; where it has not been asked it
    /// is asked (once: a press while the question is on the screen is no press), and nothing is opened for the answer; where it refused nothing is asked again and nothing is opened.
    pub(super) fn start(&mut self, access: &Access, now: Instant) -> Vec<Do> {
        if self.phase != Phase::Idle {
            return Vec::new();
        }
        match access {
            Access::Ready => {
                self.begin(Phase::Listening, now);
                vec![Do::Listen]
            }
            Access::Undecided => {
                self.begin(Phase::Asking, now);
                vec![Do::Ask]
            }
            Access::Refused(why) => {
                self.note = Some(Note::Refused(why.clone()));
                Vec::new()
            }
        }
    }

    fn begin(&mut self, phase: Phase, now: Instant) {
        self.run += 1;
        self.phase = phase;
        self.words.clear();
        self.levels.clear();
        self.note = None;
        self.began = now;
    }

    /// `Stop` was pressed: the audio ends, and the last words are awaited.
    pub(super) fn stop(&mut self, now: Instant) -> Vec<Do> {
        if self.phase != Phase::Listening {
            return Vec::new();
        }
        self.phase = Phase::Finishing;
        self.stopped = now;
        vec![Do::Stop]
    }

    /// `Clear` was pressed: the words and the note go. Nothing is cleared under a test that goes on.
    pub(super) fn clear(&mut self) {
        if self.phase == Phase::Idle {
            self.forget();
        }
    }

    fn forget(&mut self) {
        self.words.clear();
        self.levels.clear();
        self.note = None;
    }

    /// What the microphone or the recognizer said, in run number `run`. News of another run, and news when nothing goes on, is late and is let go of.
    pub(super) fn heard(&mut self, run: u64, news: Heard) -> Vec<Do> {
        if run != self.run || self.phase == Phase::Idle {
            return Vec::new();
        }
        match (news, self.phase) {
            (Heard::Level(level), Phase::Listening) => {
                if self.levels.len() == LEVELS {
                    self.levels.pop_front();
                }
                self.levels.push_back(if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 });
                Vec::new()
            }
            (Heard::Words(words), Phase::Listening | Phase::Finishing) => {
                self.words = crate::dictation::tidy(&words);
                Vec::new()
            }
            (Heard::Said(words), Phase::Listening | Phase::Finishing) => self.conclude(&words, None),
            (Heard::Failed(why), Phase::Listening | Phase::Finishing) => self.failed(why),
            // The question was answered: nothing is opened for the answer, so that a person who said yes has the microphone open only by pressing `Start`.
            (Heard::Access(Ok(())), Phase::Asking) => self.end(Some(Note::Allowed)),
            (Heard::Access(Err(why)), Phase::Asking) => self.end(Some(Note::Refused(why))),
            _ => Vec::new(),
        }
    }

    /// The recognizer or the microphone could not go on, and said why. Three of the recognizer's reasons are told as what they are (`Trouble`): that nobody said anything is no fault, and ends as
    /// any end with nothing heard; Dictation that is off, and a recognizer that was cut off, each have a note of their own. Nothing is tried again: the next try is a press of `Start`, in a run
    /// of its own. What was heard before the failure stays in the field.
    fn failed(&mut self, why: String) -> Vec<Do> {
        match Trouble::told(&why) {
            Trouble::NoSpeech => self.conclude("", None),
            Trouble::DictationOff => self.end(Some(Note::DictationOff)),
            Trouble::Interrupted => self.end(Some(Note::Interrupted)),
            Trouble::Other => self.conclude("", Some(why)),
        }
    }

    /// It is over: what was said stays in the field (what was heard on the way when the recognizer ends with nothing), and the person is told why it did not go well.
    fn conclude(&mut self, said: &str, why: Option<String>) -> Vec<Do> {
        let said = crate::dictation::tidy(said);
        if !said.is_empty() {
            self.words = said;
        }
        let note = match (why, self.words.is_empty()) {
            (Some(why), _) => Some(Note::Failed(why)),
            (None, true) => Some(Note::Nothing),
            (None, false) => None,
        };
        self.end(note)
    }

    fn end(&mut self, note: Option<Note>) -> Vec<Do> {
        self.phase = Phase::Idle;
        self.levels.clear();
        self.note = note;
        vec![Do::Drop]
    }

    /// Time has passed: a test that has gone on for the longest is ended, one that has heard nothing for a while is given up, and the last words are not awaited for ever.
    pub(super) fn tick(&mut self, now: Instant) -> Vec<Do> {
        match self.phase {
            Phase::Listening => {
                let age = now.saturating_duration_since(self.began);
                if age >= LONGEST {
                    self.phase = Phase::Finishing;
                    self.stopped = now;
                    vec![Do::Stop]
                } else if self.words.is_empty() && age >= NOTHING {
                    self.end(Some(Note::Nothing))
                } else {
                    Vec::new()
                }
            }
            Phase::Finishing if now.saturating_duration_since(self.stopped) >= FINISH => self.conclude("", None),
            _ => Vec::new(),
        }
    }

    /// What macOS says of the microphone and the speech recognition, read again. A test that goes on stops where Cursio may not listen any more, and says macOS's words for it; a question that
    /// was answered in the meantime (in System Settings, or by a click on its own card that this page did not see) is over with what was answered.
    pub(super) fn access_is(&mut self, access: &Access) -> Vec<Do> {
        match (self.phase, access) {
            (Phase::Listening | Phase::Finishing, Access::Ready) | (Phase::Asking, Access::Undecided) => Vec::new(),
            (Phase::Listening | Phase::Finishing, Access::Refused(why)) => self.revoked(why.clone()),
            (Phase::Listening | Phase::Finishing, Access::Undecided) => self.revoked(tr!("macOS does not let Cursio listen any more").to_string()),
            (Phase::Asking, Access::Ready) => {
                self.run += 1;
                self.end(Some(Note::Allowed))
            }
            (Phase::Asking, Access::Refused(why)) => {
                self.run += 1;
                self.end(Some(Note::Refused(why.clone())))
            }
            (Phase::Idle, _) => Vec::new(),
        }
    }

    fn revoked(&mut self, why: String) -> Vec<Do> {
        self.run += 1;
        self.end(Some(Note::Refused(why)))
    }

    /// The test is ended from outside. Whatever the microphone and the recognizer still say is of a run that is over and is not heard.
    pub(super) fn leave(&mut self, why: Leave) -> Vec<Do> {
        if self.phase == Phase::Idle {
            if why == Leave::Gone {
                self.forget();
            }
            return Vec::new();
        }
        self.run += 1;
        if why == Leave::Gone {
            self.forget();
            self.phase = Phase::Idle;
            return vec![Do::Drop];
        }
        self.end(Some(Note::Stopped(why)))
    }
}

/// What the page reads of the Mac for the card, and holds until it looks again (when the window comes back, a setting changes, or something was pressed): a frame draws what was read and
/// does not ask the system in the middle of it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Facts {
    pub(super) access: Access,
    /// The microphone and the speech recognition, each by itself: which of the two is off says which pane is opened.
    pub(super) voice: speech::Standing,
    pub(super) path: Path,
    /// The name of the input that the Mac listens to, where it says it (only where the microphone is allowed: nothing is looked at that could ask).
    pub(super) input: Option<String>,
    /// The language the recognizer is asked for, in the words of the Language row.
    pub(super) language: String,
    /// Where what the voice lacks is mended, where the system has such a place for it (a PC's: the language that Windows has no recognizer for is added in its own settings).
    pub(super) door: Option<permissions_page::Door>,
}

/// What the page holds of a test: the order of things, the microphone that is open and the task that reads what it says. The two are let go of together, so that what the
/// microphone says after that is said to nobody.
#[derive(Default)]
pub(super) struct Live {
    pub(super) test: Test,
    ear: Option<Box<dyn Ear>>,
    reading: Option<Task<()>>,
    /// The input that the Mac listened to when the microphone was opened.
    input: Option<String>,
    facts: RefCell<Option<Facts>>,
}

impl SettingsView {
    /// What the Mac says, for the card: read when it is first drawn and again after `test_look`.
    fn test_facts(&self) -> Facts {
        self.voice_test.facts.borrow_mut().get_or_insert_with(|| self.test_read()).clone()
    }

    /// Reads the Mac for the card. Nothing here opens a microphone or asks the person anything: the standing, the path of the voice and the name of the input are all reads.
    fn test_read(&self) -> Facts {
        let voice = &self.config.voice;
        let access = self.permissions_system.microphone();
        let code = self.test_language_code();
        let input = if access == Access::Ready { self.permissions_system.input_name() } else { None };
        Facts {
            path: self.permissions_system.path(&code, voice.on_device),
            language: self.test_language_name(&code),
            voice: self.permissions_system.voice(),
            input,
            door: self.permissions_system.door(&code, voice.on_device),
            access,
        }
    }

    /// The language that the recognizer is asked for: the setting, and for `Auto` the one of the keyboard in use (empty is the system's own).
    #[cfg(any(target_os = "macos", windows, test))]
    pub(super) fn test_language_code(&self) -> String {
        crate::voice::language_for(&self.config.voice.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()))
    }

    #[cfg(not(any(target_os = "macos", windows, test)))]
    pub(super) fn test_language_code(&self) -> String {
        self.config.voice.language.clone()
    }

    /// The language as a person names it, as the row `Language` does: `Auto` says which it went by.
    fn test_language_name(&self, code: &str) -> String {
        let named = |code: &str| {
            LANGUAGES.iter().find(|(_, known)| *known == code).map(|(label, _)| tr!(*label).to_string()).unwrap_or_else(|| code.to_string())
        };
        if self.config.voice.language == crate::voice::AUTO {
            let went_by = if code.is_empty() { tr!("System").to_string() } else { named(code) };
            format!("{} ({went_by})", tr!("Auto"))
        } else {
            named(code)
        }
    }

    /// What the Mac says is read again at the next frame, and a test that goes on is held to it: it ends where Cursio may not listen any more and where the Mac listens to another input.
    pub(super) fn test_look(&mut self, cx: &mut Context<Self>) {
        self.voice_test.facts.replace(None);
        if !self.voice_test.test.busy() {
            return;
        }
        let access = self.permissions_system.microphone();
        let mut effects = self.voice_test.test.access_is(&access);
        if self.voice_test.test.is_open() && self.permissions_system.input_name() != self.voice_test.input {
            effects.extend(self.voice_test.test.leave(Leave::Device));
        }
        self.test_do(effects, cx);
        cx.notify();
    }

    /// The page is left for `page`, or the voice settings that the test hears in changed: a test that goes on is ended, and a page that is left keeps no words.
    pub(super) fn test_page_changes(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == Page::Dictation && page != Page::Dictation {
            self.test_leave(Leave::Gone, cx);
            self.speech_leave(cx);
        }
    }

    /// The test is ended from outside (`Leave`).
    pub(super) fn test_leave(&mut self, why: Leave, cx: &mut Context<Self>) {
        let effects = self.voice_test.test.leave(why);
        self.test_do(effects, cx);
        self.voice_test.facts.replace(None);
        cx.notify();
    }

    /// `Start`: macOS is asked what it says of the microphone now (a read), and the test begins or asks, or says that it cannot.
    pub(super) fn test_start(&mut self, cx: &mut Context<Self>) {
        let access = self.permissions_system.microphone();
        let effects = self.voice_test.test.start(&access, Instant::now());
        self.voice_test.facts.replace(None);
        self.test_do(effects, cx);
        cx.notify();
    }

    /// `Stop`: the audio ends and the last words are awaited.
    pub(super) fn test_stop(&mut self, cx: &mut Context<Self>) {
        let effects = self.voice_test.test.stop(Instant::now());
        self.test_do(effects, cx);
        cx.notify();
    }

    /// `Clear`: the words and the note go.
    pub(super) fn test_clear(&mut self, cx: &mut Context<Self>) {
        self.voice_test.test.clear();
        cx.notify();
    }

    /// News from the microphone or the recognizer of run `run`: the order of things takes it, or lets it go if it is late.
    fn test_heard(&mut self, run: u64, news: Heard, cx: &mut Context<Self>) {
        let effects = self.voice_test.test.heard(run, news);
        self.voice_test.facts.replace(None);
        self.test_do(effects, cx);
        cx.notify();
    }

    /// The clock, and the looks that go with it, for run `run`.
    fn test_tick(&mut self, run: u64, now: Instant, cx: &mut Context<Self>) {
        if run != self.voice_test.test.run() {
            return;
        }
        let effects = self.voice_test.test.tick(now);
        self.test_do(effects, cx);
        self.test_look(cx);
        cx.notify();
    }

    /// The clock of the test, as a test of the window sets it.
    #[cfg(test)]
    pub(super) fn test_clock(&mut self, now: Instant, cx: &mut Context<Self>) {
        let run = self.voice_test.test.run();
        self.test_tick(run, now, cx);
    }

    /// Does what the order of things asks for.
    fn test_do(&mut self, effects: Vec<Do>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Do::Ask => {
                    let sink = self.test_channel(cx);
                    self.permissions_system.ask_voice(sink);
                }
                Do::Listen => {
                    // Dictation or a conversation has a microphone open: the test opens no second one, and says so as it says any microphone that cannot be opened.
                    if self.permissions_system.mic_busy() {
                        let run = self.voice_test.test.run();
                        let more = self.voice_test.test.heard(run, Heard::Failed(tr!("The microphone is in use right now").to_string()));
                        self.test_do(more, cx);
                        continue;
                    }
                    let sink = self.test_channel(cx);
                    self.voice_test.input = self.permissions_system.input_name();
                    let settings = self.test_settings();
                    match self.permissions_system.listen(&settings, sink) {
                        Ok(ear) => self.voice_test.ear = Some(ear),
                        // Not a microphone to open: that is how the test ends.
                        Err(why) => {
                            let run = self.voice_test.test.run();
                            let more = self.voice_test.test.heard(run, Heard::Failed(why));
                            self.test_do(more, cx);
                        }
                    }
                }
                Do::Stop => {
                    if let Some(ear) = &self.voice_test.ear {
                        ear.stop();
                    }
                }
                Do::Drop => {
                    if let Some(ear) = self.voice_test.ear.take() {
                        ear.cancel();
                    }
                    // The task and the channel go with it: a callback that comes after this finds nobody to tell.
                    self.voice_test.reading = None;
                }
            }
        }
    }

    /// What the recognizer is told: the language and whether the voice stays on the Mac (the same that the Dictation of the window is told).
    fn test_settings(&self) -> Settings {
        Settings {
            #[cfg(any(target_os = "macos", windows, test))]
            language: self.test_language_code(),
            #[cfg(any(target_os = "macos", windows, test))]
            on_device: self.config.voice.on_device,
            // The test of the voice keeps no sound.
            keep: None,
        }
    }

    /// A channel for run `run` and the task that reads it: what it says is handed to the order of things, and the clock is read on the same task. The task is the page's own and is dropped
    /// with the run (`Do::Drop`) or the page.
    fn test_channel(&mut self, cx: &mut Context<Self>) -> Sink {
        let (sink, mut heard) = unbounded();
        let run = self.voice_test.test.run();
        self.voice_test.reading = Some(cx.spawn(async move |this, cx| {
            loop {
                let next = select(heard.next(), cx.background_executor().timer(TICK)).await;
                let alive = match next {
                    Either::Left((Some(news), _)) => this.update(cx, |this, cx| this.test_heard(run, news, cx)),
                    // Everything that could say something has let go of the channel.
                    Either::Left((None, _)) => return,
                    Either::Right(_) => this.update(cx, |this, cx| this.test_tick(run, Instant::now(), cx)),
                };
                if alive.is_err() {
                    return;
                }
            }
        }));
        sink
    }

    // ---- the card -------------------------------------------------------------

    /// The card: heading, the line under it and the card of what the test hears in, the levels, the field and the buttons.
    pub(super) fn dictation_test_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        vec![
            Item::Heading(tr!(TITLE)),
            Item::About(tr!(ABOUT)),
            Item::Card { label: tr!(TITLE), #[cfg(test)] words: WORDS, body: self.dictation_test_card(cx).into_any_element() },
        ]
    }

    fn dictation_test_card(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let facts = self.test_facts();
        let inner = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .p(px(controls::MD))
            .child(self.test_facts_lines(&facts))
            .child(self.test_chart())
            .child(self.test_field())
            .child(self.test_foot(&facts, cx));
        named(controls::settings_card(&theme).child(inner), || "dictation-test".to_string())
    }

    /// What the test hears in, before anything is opened: where the voice goes, the language and the input.
    fn test_facts_lines(&self, facts: &Facts) -> Div {
        let theme = self.theme;
        let (path, path_ink) = match &facts.path {
            Path::OnThisMac => (tr!(dictation_page::DEVICE_TITLE).to_string(), theme.text),
            Path::Servers { local_wanted: false } => (tr!("Apple's servers").to_string(), theme.warn),
            Path::Servers { local_wanted: true } => (tr!("Apple's servers: no on-device model for this language").to_string(), theme.warn),
            #[cfg(any(windows, test))]
            Path::OnThisPc => (tr!(crate::os_words::system_words_as(true, dictation_page::DEVICE_TITLE)).to_string(), theme.text),
            #[cfg(any(windows, test))]
            Path::Microsoft => (tr!("Microsoft's online recognition").to_string(), theme.warn),
            Path::Unavailable(why) => (why.clone(), theme.danger),
        };
        let line = |word: &'static str, title: &'static str, value: String, ink: Hsla| {
            named(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(controls::MD))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .child(div().w(px(110.0)).flex_none().text_color(theme.text_dim).child(title))
                    .child(div().flex_1().min_w(px(0.0)).text_color(ink).child(value)),
                move || format!("dictation-test-fact-{word}"),
            )
        };
        let mut lines = div().w_full().flex().flex_col().gap(px(controls::XS));
        lines = lines.child(line("recognition", tr!("Recognition"), path, path_ink));
        lines = lines.child(line("language", tr!(dictation_page::LANGUAGE_TITLE), facts.language.clone(), theme.text));
        if let Some(input) = &facts.input {
            lines = lines.child(line("microphone", tr!("Microphone"), input.clone(), theme.text));
        }
        lines
    }

    /// The levels of the microphone, newest last: a flat line of the least bars while nothing is open, and the last of what the microphone made while it is. As many bars as the card holds,
    /// standing against its right edge where the newest is; where the room was reckoned a little wide (a larger text, a narrow window) the oldest are cut, never the newest and never over the edge.
    fn test_chart(&self) -> Div {
        let theme = self.theme;
        let open = self.voice_test.test.is_open();
        let room = (self.page_line.get() - 2.0 * controls::MD).max(0.0);
        let bars = (((room + BAR_GAP) / (BAR_WIDTH + BAR_GAP)) as usize).clamp(8, LEVELS);
        let levels: Vec<f32> = self.voice_test.test.levels().collect();
        let kept = &levels[levels.len().saturating_sub(bars)..];
        let mut high = vec![BAR_LEAST; bars - kept.len()];
        high.extend(kept.iter().map(|level| BAR_LEAST + (BAR_MOST - BAR_LEAST) * level));
        let ink = if open { theme.accent } else { theme.text_faint };
        named(
            div()
                .w_full()
                .h(px(BAR_MOST + 2.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_end()
                .overflow_hidden()
                .gap(px(BAR_GAP))
                .children(high.into_iter().map(|bar| div().w(px(BAR_WIDTH)).h(px(bar)).flex_none().rounded(px(1.0)).bg(ink))),
            || "dictation-test-level".to_string(),
        )
    }

    /// The field: what was heard, as the recognizer says it, or what it is for. It is words on a card and no more: nothing in it is typed, sent or kept.
    fn test_field(&self) -> Div {
        let theme = self.theme;
        let words = self.voice_test.test.words();
        let shown = if words.is_empty() {
            div().text_color(theme.text_faint).child(tr!("What you say appears here"))
        } else {
            div().text_color(theme.text).child(words.to_string())
        };
        named(
            div()
                .w_full()
                .min_h(px(FIELD_LEAST))
                .flex_none()
                .px(px(controls::MD))
                .py(px(controls::SM))
                .shaped(Form::Card)
                .tone(&theme, Tone::Well)
                .edge(&theme, Tone::Well)
                .text_size(px(13.0))
                .line_height(px(18.0))
                .child(shown),
            || "dictation-test-words".to_string(),
        )
    }

    /// The line under the field, which says how it stands, and the buttons at its end.
    fn test_foot(&self, facts: &Facts, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let test = &self.voice_test.test;
        let (said, ink) = self.test_said(facts);
        let phase = test.phase();
        let kind = widgets::Kind::Secondary;
        // Two stops of the Tab key. The main button keeps ONE stop while it is Start, then Stop, then the way to the pane, so that a hand that stays on the keyboard ends the test with the key that started it.
        let clear_stop = self.stop("dictation-test-clear", cx).tab_stop(true);
        let main_stop = self.stop(MAIN_STOP, cx).tab_stop(true);
        let clear = named(
            widgets::button("dictation-test-clear", tr!("Clear"), widgets::Kind::Quiet, theme)
                .track_focus(&clear_stop)
                .key_context(controls::stop_context("dictation-test-clear"))
                .disabled(phase != Phase::Idle || (test.words().is_empty() && test.note().is_none()))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.test_clear(cx))),
            || "dictation-test-clear".to_string(),
        );
        // What the button is: it starts a test, ends the one that goes on, or - where macOS has refused - is the way to the pane where it is switched on.
        let main = match (&facts.access, phase) {
            (_, Phase::Listening) => named(
                widgets::button("dictation-test-stop", tr!("Stop"), kind, theme)
                    .track_focus(&main_stop)
                    .key_context(controls::stop_context(MAIN_STOP))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.test_stop(cx))),
                || "dictation-test-stop".to_string(),
            ),
            (_, Phase::Asking | Phase::Finishing) => named(
                widgets::button("dictation-test-stop", if phase == Phase::Asking { tr!("Waiting") } else { tr!("Finishing") }, kind, theme).disabled(true),
                || "dictation-test-wait".to_string(),
            ),
            // Where cursio may not ask at all (a run that is not the app) there is nothing in System Settings to switch, and the line under the field says why.
            (Access::Refused(_), Phase::Idle) if !facts.voice.can_ask => named(
                widgets::button("dictation-test-start", tr!("Start"), kind, theme).disabled(true),
                || "dictation-test-start".to_string(),
            ),
            (Access::Refused(_), Phase::Idle) => {
                // A PC says which pane mends what is missing (the microphone is refused, or there is none: Pc::door); the Mac's is by which of its two leaves is off.
                let (label, pane) = match facts.door {
                    Some(door) => (tr!(door.label), door.pane),
                    None => (open_settings_words(), voice_pane(&facts.voice)),
                };
                named(
                    widgets::button("dictation-test-open", label, kind, theme)
                        .track_focus(&main_stop)
                        .key_context(controls::stop_context(MAIN_STOP))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_pane(pane, cx))),
                    || "dictation-test-open".to_string(),
                )
            }
            _ => named(
                widgets::button("dictation-test-start", tr!("Start"), kind, theme)
                    .track_focus(&main_stop)
                    .key_context(controls::stop_context(MAIN_STOP))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.test_start(cx))),
                || "dictation-test-start".to_string(),
            ),
        };
        // Where the Mac says that Dictation is switched off, the way to the switch stands beside `Start`, which is the person's own way to try again: nothing is opened, turned on or tried by itself.
        let keyboard = (phase == Phase::Idle && test.note() == Some(&Note::DictationOff)).then(|| {
            let stop = self.stop("dictation-test-keyboard", cx).tab_stop(true);
            named(
                widgets::button("dictation-test-keyboard", tr!("Open keyboard settings"), kind, theme)
                    .track_focus(&stop)
                    .key_context(controls::stop_context("dictation-test-keyboard"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_pane(crate::screen::KEYBOARD_PANE, cx))),
                || "dictation-test-keyboard".to_string(),
            )
        });
        // Where this PC lacks a recognizer for the language (or Windows has the online recognition switched off), the way to where Windows mends it stands beside Start: nothing is changed by itself.
        // Where the microphone is refused the main button is that way already.
        let door = (phase == Phase::Idle && !matches!(facts.access, Access::Refused(_))).then_some(facts.door).flatten().map(|door| {
            let stop = self.stop("dictation-test-door", cx).tab_stop(true);
            let pane = door.pane;
            named(
                widgets::button("dictation-test-door", tr!(door.label), kind, theme)
                    .track_focus(&stop)
                    .key_context(controls::stop_context("dictation-test-door"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_pane(pane, cx))),
                || "dictation-test-door".to_string(),
            )
        });
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(controls::SM))
            .child(named(
                div().flex_1().min_w(px(120.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(ink).child(said),
                || "dictation-test-note".to_string(),
            ))
            .child(div().flex_none().flex().items_center().gap(px(controls::SM)).child(clear).children(keyboard).children(door).child(main))
    }

    /// The words of the line under the field and their ink: what goes on, or how the last test ended, or how macOS stands towards the microphone when nothing else is to be said.
    fn test_said(&self, facts: &Facts) -> (String, Hsla) {
        let theme = self.theme;
        let test = &self.voice_test.test;
        match (test.phase(), test.note()) {
            (Phase::Asking, _) => (tr!("Allow the microphone and speech recognition when macOS asks").to_string(), theme.text_dim),
            (Phase::Listening, _) => (tr!("Listening\u{2026}").to_string(), theme.text),
            (Phase::Finishing, _) => (tr!("Finishing\u{2026}").to_string(), theme.text_dim),
            (Phase::Idle, Some(note)) => match note {
                Note::Allowed => (tr!("Allowed. Press Start, and talk").to_string(), theme.ok),
                Note::Refused(why) => (why.clone(), theme.danger),
                Note::Nothing => (tr!("Heard nothing").to_string(), theme.warn),
                Note::Failed(why) => (why.clone(), theme.danger),
                Note::DictationOff => (tr!(DICTATION_OFF).to_string(), theme.danger),
                Note::Interrupted => (tr!(INTERRUPTED).to_string(), theme.warn),
                Note::Stopped(Leave::Device) => (tr!("Stopped: the microphone changed").to_string(), theme.warn),
                Note::Stopped(_) => (tr!("Stopped: the language or the place of the voice changed").to_string(), theme.warn),
            },
            (Phase::Idle, None) => match &facts.access {
                Access::Refused(why) => (why.clone(), theme.danger),
                Access::Undecided => (tr!("macOS asks for the microphone when you press Start").to_string(), theme.text_dim),
                Access::Ready => (String::new(), theme.text_dim),
            },
        }
    }

    /// The lines of the dump that scripts read, only while the page is open: how the test stands, what it hears in, and what is in the field.
    pub(super) fn test_describe(&self) -> String {
        if self.page != Page::Dictation || !offered() {
            return String::new();
        }
        let test = &self.voice_test.test;
        let facts = self.test_facts();
        let path = match &facts.path {
            Path::OnThisMac => "on-this-mac",
            Path::Servers { local_wanted: false } => "servers",
            Path::Servers { local_wanted: true } => "servers-not-installed",
            #[cfg(any(windows, test))]
            Path::OnThisPc => "on-this-pc",
            #[cfg(any(windows, test))]
            Path::Microsoft => "microsoft",
            Path::Unavailable(_) => "unavailable",
        };
        let note = match test.note() {
            None => "-",
            Some(Note::Allowed) => "allowed",
            Some(Note::Refused(_)) => "refused",
            Some(Note::Nothing) => "nothing",
            Some(Note::Failed(_)) => "failed",
            Some(Note::DictationOff) => "dictation-off",
            Some(Note::Interrupted) => "interrupted",
            Some(Note::Stopped(Leave::Device)) => "device",
            Some(Note::Stopped(_)) => "setting",
        };
        let mut lines = format!(
            "  dictation test: {}; note {note}; words \"{}\"; levels {}; path {path}; language {}; input {}\n",
            test.word(),
            test.words(),
            test.levels().count(),
            facts.language,
            facts.input.as_deref().unwrap_or("-"),
        );
        // The pane that mends what is missing, where the system has one, ends the same line (a PC says it; a Mac's lines are as they were).
        if let Some(door) = facts.door {
            lines.truncate(lines.trim_end().len());
            lines.push_str(&format!("; door {}\n", door.pane));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// A test that listens, in run `run` of its own count.
    fn listening() -> (Test, Instant) {
        let t0 = Instant::now();
        let mut test = Test::default();
        assert_eq!(test.start(&Access::Ready, t0), [Do::Listen]);
        (test, t0)
    }

    #[test]
    fn a_press_opens_the_microphone_only_where_macos_lets_cursio_listen() {
        let t0 = Instant::now();
        let mut test = Test::default();
        assert_eq!(test.start(&Access::Ready, t0), [Do::Listen]);
        assert_eq!(test.phase(), Phase::Listening);
        let mut refused = Test::default();
        assert_eq!(refused.start(&Access::Refused("The microphone is off for Cursio".into()), t0), Vec::<Do>::new(), "nothing is opened and nothing is asked");
        assert_eq!((refused.phase(), refused.note()), (Phase::Idle, Some(&Note::Refused("The microphone is off for Cursio".into()))));
        let mut asked = Test::default();
        assert_eq!(asked.start(&Access::Undecided, t0), [Do::Ask]);
        assert_eq!(asked.phase(), Phase::Asking);
        assert_eq!(asked.start(&Access::Undecided, t0 + secs(1)), Vec::<Do>::new(), "a press while the question is on the screen asks nothing more");
        assert_eq!(asked.start(&Access::Ready, t0 + secs(1)), Vec::<Do>::new(), "and opens nothing");
    }

    #[test]
    fn an_answer_to_the_question_opens_nothing_and_a_refusal_is_not_asked_again() {
        let t0 = Instant::now();
        let mut test = Test::default();
        test.start(&Access::Undecided, t0);
        let run = test.run();
        assert_eq!(test.heard(run, Heard::Access(Ok(()))), [Do::Drop], "the run is over, with no microphone to open");
        assert_eq!((test.phase(), test.note()), (Phase::Idle, Some(&Note::Allowed)));
        // The next press is the one that listens.
        assert_eq!(test.start(&Access::Ready, t0 + secs(5)), [Do::Listen]);
        let mut no = Test::default();
        no.start(&Access::Undecided, t0);
        let run = no.run();
        no.heard(run, Heard::Access(Err("Speech Recognition is off for Cursio".into())));
        assert_eq!(no.note(), Some(&Note::Refused("Speech Recognition is off for Cursio".into())));
        assert_eq!(no.start(&Access::Refused("Speech Recognition is off for Cursio".into()), t0 + secs(1)), Vec::<Do>::new(), "macOS is not asked again");
    }

    #[test]
    fn what_is_heard_is_kept_in_the_field_and_the_levels_in_the_chart_and_a_stop_gives_the_last_words() {
        let (mut test, t0) = listening();
        let run = test.run();
        for level in [0.2, 1.7, -3.0, f32::NAN, 0.5] {
            test.heard(run, Heard::Level(level));
        }
        assert_eq!(test.levels().collect::<Vec<_>>(), [0.2, 1.0, 0.0, 0.0, 0.5], "each between nothing and the most, newest last, and what is no number is none");
        test.heard(run, Heard::Words("fix the".into()));
        test.heard(run, Heard::Words("fix the  login\n".into()));
        assert_eq!(test.words(), "fix the login", "one line, single spaces");
        assert_eq!(test.stop(t0 + secs(2)), [Do::Stop]);
        assert_eq!(test.phase(), Phase::Finishing);
        test.heard(run, Heard::Level(0.9));
        assert_eq!(test.levels().count(), 5, "levels that come after the audio ended are not kept");
        assert_eq!(test.heard(run, Heard::Said("Fix the login.".into())), [Do::Drop]);
        assert_eq!((test.phase(), test.words(), test.note(), test.levels().count()), (Phase::Idle, "Fix the login.", None, 0));
    }

    #[test]
    fn the_chart_keeps_the_last_levels_and_no_more() {
        let (mut test, _) = listening();
        let run = test.run();
        for step in 0..LEVELS * 2 {
            test.heard(run, Heard::Level(step as f32 / (LEVELS * 2) as f32));
        }
        assert_eq!(test.levels().count(), LEVELS);
        assert_eq!(test.levels().last(), Some((LEVELS * 2 - 1) as f32 / (LEVELS * 2) as f32), "the newest is last");
    }

    #[test]
    fn news_of_an_older_run_or_of_no_run_is_late_and_changes_nothing() {
        let (mut test, t0) = listening();
        let old = test.run();
        test.heard(old, Heard::Words("one two".into()));
        test.stop(t0 + secs(1));
        test.heard(old, Heard::Said("one two".into()));
        assert_eq!(test.phase(), Phase::Idle);
        // A new run: what the old one still says is let go of.
        assert_eq!(test.start(&Access::Ready, t0 + secs(2)), [Do::Listen]);
        let new = test.run();
        assert_ne!(old, new);
        for news in [Heard::Words("late".into()), Heard::Said("later".into()), Heard::Failed("late failure".into()), Heard::Level(0.9), Heard::Access(Ok(()))] {
            assert_eq!(test.heard(old, news), Vec::<Do>::new());
        }
        assert_eq!((test.phase(), test.words(), test.note(), test.levels().count()), (Phase::Listening, "", None, 0));
        // And with nothing going on nothing is heard at all.
        test.heard(new, Heard::Said("done".into()));
        let after = test.run();
        for news in [Heard::Words("x".into()), Heard::Said("y".into()), Heard::Level(0.5), Heard::Failed("z".into())] {
            assert_eq!(test.heard(after, news), Vec::<Do>::new());
        }
        assert_eq!(test.words(), "done");
    }

    #[test]
    fn a_failure_says_why_and_keeps_the_words_heard_before_it() {
        let (mut test, _) = listening();
        let run = test.run();
        test.heard(run, Heard::Words("run the".into()));
        assert_eq!(test.heard(run, Heard::Failed("The microphone would not open".into())), [Do::Drop]);
        assert_eq!((test.phase(), test.words(), test.note()), (Phase::Idle, "run the", Some(&Note::Failed("The microphone would not open".into()))));
        let (mut empty, _) = listening();
        let run = empty.run();
        assert_eq!(empty.heard(run, Heard::Said(String::new())), [Do::Drop]);
        assert_eq!(empty.note(), Some(&Note::Nothing), "an end with no words says nothing was heard");
    }

    #[test]
    fn a_test_that_hears_nothing_is_given_up_one_that_goes_on_is_ended_and_the_last_words_are_not_awaited_for_ever() {
        let (mut quiet, t0) = listening();
        assert_eq!(quiet.tick(t0 + NOTHING - Duration::from_millis(1)), Vec::<Do>::new());
        assert_eq!(quiet.tick(t0 + NOTHING), [Do::Drop]);
        assert_eq!((quiet.phase(), quiet.note()), (Phase::Idle, Some(&Note::Nothing)));
        let (mut long, t0) = listening();
        let run = long.run();
        long.heard(run, Heard::Words("still talking".into()));
        assert_eq!(long.tick(t0 + NOTHING + secs(1)), Vec::<Do>::new(), "words were heard: no giving up");
        assert_eq!(long.tick(t0 + LONGEST), [Do::Stop], "the longest a test goes on, the audio ends");
        assert_eq!(long.phase(), Phase::Finishing);
        assert_eq!(long.tick(t0 + LONGEST + FINISH - Duration::from_millis(1)), Vec::<Do>::new());
        assert_eq!(long.tick(t0 + LONGEST + FINISH), [Do::Drop], "the recognizer never answered: what was heard stays");
        assert_eq!((long.phase(), long.words(), long.note()), (Phase::Idle, "still talking", None));
    }

    #[test]
    fn a_test_ended_from_outside_lets_go_of_everything_and_what_comes_after_is_late() {
        for (why, kept, note) in [
            (Leave::Gone, "", None),
            (Leave::Device, "some words", Some(Note::Stopped(Leave::Device))),
            (Leave::Setting, "some words", Some(Note::Stopped(Leave::Setting))),
        ] {
            let (mut test, _) = listening();
            let run = test.run();
            test.heard(run, Heard::Words("some words".into()));
            test.heard(run, Heard::Level(0.4));
            assert_eq!(test.leave(why), [Do::Drop], "{why:?}: the microphone and the channel are let go of");
            assert_eq!((test.phase(), test.words(), test.note().cloned(), test.levels().count()), (Phase::Idle, kept, note, 0), "{why:?}");
            assert_ne!(test.run(), run, "{why:?}: what the old run still says is late");
            for news in [Heard::Words("late".into()), Heard::Said("late".into()), Heard::Level(0.9), Heard::Failed("late".into())] {
                assert_eq!(test.heard(run, news), Vec::<Do>::new(), "{why:?}");
            }
            assert_eq!(test.words(), kept, "{why:?}: nothing late reached the field");
        }
        // With nothing going on only a page that is left forgets the words; and nothing is dropped, for nothing is held.
        let mut idle = Test::default();
        let (mut done, _) = listening();
        let run = done.run();
        done.heard(run, Heard::Said("said".into()));
        assert_eq!(done.leave(Leave::Device), Vec::<Do>::new());
        assert_eq!(done.words(), "said");
        assert_eq!(done.leave(Leave::Gone), Vec::<Do>::new());
        assert_eq!(done.words(), "");
        assert_eq!(idle.leave(Leave::Gone), Vec::<Do>::new());
    }

    #[test]
    fn access_that_goes_while_a_test_goes_on_ends_it_with_macoss_words_and_a_question_answered_elsewhere_is_over() {
        let (mut test, _) = listening();
        let run = test.run();
        assert_eq!(test.access_is(&Access::Ready), Vec::<Do>::new());
        assert_eq!(test.access_is(&Access::Refused("The microphone is off for Cursio".into())), [Do::Drop]);
        assert_eq!((test.phase(), test.note()), (Phase::Idle, Some(&Note::Refused("The microphone is off for Cursio".into()))));
        assert_ne!(test.run(), run);
        let (mut reset, _) = listening();
        assert_eq!(reset.access_is(&Access::Undecided), [Do::Drop], "access that was taken back to not asked is gone too");
        assert!(matches!(reset.note(), Some(Note::Refused(_))));
        let mut asking = Test::default();
        asking.start(&Access::Undecided, Instant::now());
        assert_eq!(asking.access_is(&Access::Undecided), Vec::<Do>::new(), "still on the screen");
        assert_eq!(asking.access_is(&Access::Ready), [Do::Drop]);
        assert_eq!((asking.phase(), asking.note()), (Phase::Idle, Some(&Note::Allowed)), "answered in the meantime: nothing is opened for it");
        assert_eq!(Test::default().access_is(&Access::Refused("x".into())), Vec::<Do>::new(), "nothing goes on, nothing is said");
    }

    #[test]
    fn clear_empties_the_field_only_when_nothing_goes_on() {
        let (mut test, t0) = listening();
        let run = test.run();
        test.heard(run, Heard::Words("keep me".into()));
        test.clear();
        assert_eq!(test.words(), "keep me", "a test that goes on is not cleared");
        test.stop(t0 + secs(1));
        test.heard(run, Heard::Said("keep me".into()));
        test.clear();
        assert_eq!((test.words(), test.note()), ("", None));
    }

    #[test]
    fn every_ending_is_one_drop_so_that_a_run_is_never_held_after_it_is_over() {
        // The page holds a task and a microphone for as long as a run goes on and lets go at `Drop`: each way a run ends says so once.
        let endings: Vec<Box<dyn Fn(&mut Test, u64) -> Vec<Do>>> = vec![
            Box::new(|test: &mut Test, run: u64| test.heard(run, Heard::Said("x".into()))),
            Box::new(|test: &mut Test, run: u64| test.heard(run, Heard::Failed("x".into()))),
            Box::new(|test: &mut Test, _: u64| test.leave(Leave::Gone)),
            Box::new(|test: &mut Test, _: u64| test.leave(Leave::Device)),
            Box::new(|test: &mut Test, _: u64| test.leave(Leave::Setting)),
            Box::new(|test: &mut Test, _: u64| test.access_is(&Access::Refused("x".into()))),
            Box::new(|test: &mut Test, _: u64| test.tick(Instant::now() + NOTHING)),
        ];
        for (number, ending) in endings.iter().enumerate() {
            let mut test = Test::default();
            test.start(&Access::Ready, Instant::now());
            let run = test.run();
            assert_eq!(ending(&mut test, run), [Do::Drop], "ending {number}");
            assert_eq!(test.phase(), Phase::Idle, "ending {number}");
        }
    }
}
