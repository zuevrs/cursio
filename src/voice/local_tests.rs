//! The recognizer on this computer, where the person chose it (`[voice] recognizer = "local"`), through a dictation: what a talk takes from it, from the key going down to the words being typed, and what
//! becomes of a talk that fails or is given up. The system, the microphone and the recognizer are stand-ins that count what they are asked and told: nothing here listens and nobody is asked for anything.
//! `choice_tests` holds the other half: where the recognizer on this computer cannot be had, the system's is never put in its place.

use super::*;
use crate::config::{VoiceMode, VoiceRecognizer};
use std::cell::{Cell, RefCell};

/// A microphone that counts what it is told.
struct Mic;

std::thread_local! {
    /// How often the stand-in system was asked whether it lets dictation listen, was asked to ask the person, and was asked to listen.
    static LOOKED: Cell<usize> = const { Cell::new(0) };
    static SYSTEM_ASKED: Cell<usize> = const { Cell::new(0) };
    static SYSTEM_OPENED: Cell<usize> = const { Cell::new(0) };
    /// What the recognizer on this computer was asked: the languages it was asked about, how often to ask the person for the microphone and how often to open it.
    static LANGUAGES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
    static OPENED: Cell<usize> = const { Cell::new(0) };
    /// What the recognizer on this computer says of whether a talk can begin.
    static ANSWER: RefCell<Access> = const { RefCell::new(Access::Ready) };
    /// The language that the last talk was opened for, and whether it was given a place to put its sound.
    static OPENED_FOR: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
    static STOPPED: Cell<usize> = const { Cell::new(0) };
    static CANCELLED: Cell<usize> = const { Cell::new(0) };
}

fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    counter.with(|count| count.set(count.get() + 1));
}

fn count(counter: &'static std::thread::LocalKey<Cell<usize>>) -> usize {
    counter.with(Cell::get)
}

/// What the system was asked, in all: (whether it lets, to ask the person, to listen).
fn asked_of_the_system() -> (usize, usize, usize) {
    (count(&LOOKED), count(&SYSTEM_ASKED), count(&SYSTEM_OPENED))
}

impl Ear for Mic {
    fn stop(&self) {
        bump(&STOPPED);
    }

    fn cancel(&self) {
        bump(&CANCELLED);
    }
}

fn system_allows() -> Access {
    bump(&LOOKED);
    Access::Ready
}

fn system_asks(_: Sink) {
    bump(&SYSTEM_ASKED);
}

fn system_listens(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    bump(&SYSTEM_OPENED);
    Ok(Box::new(Mic))
}

fn own_answers(language: &str) -> Access {
    LANGUAGES.with(|asked| asked.borrow_mut().push(language.to_string()));
    ANSWER.with(|answer| answer.borrow().clone())
}

fn own_asks(_: Sink) {
    bump(&ASKED);
}

/// A microphone that opens, and puts a second of a tone in the place for the sound where the talk was given one.
fn own_listens(settings: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    bump(&OPENED);
    OPENED_FOR.with(|opened| *opened.borrow_mut() = Some((settings.language.clone(), settings.keep.is_some())));
    if let Some(keep) = &settings.keep {
        keep.push(16_000.0, &[0.5; 16_000]);
    }
    Ok(Box::new(Mic))
}

fn own_cannot_listen(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    bump(&OPENED);
    Err("The microphone is used by another program".to_string())
}

/// What the recognizer on this computer takes from the system, with the microphone that it opens put in.
fn own(listen: Listen) -> LocalSenses {
    LocalSenses { access: own_answers, ask: own_asks, listen }
}

/// The recognizer on this computer, as far as hearing a sound again goes.
struct Engine;

impl Local for Engine {
    fn verified(&self) -> Result<(), String> {
        Ok(())
    }

    fn hear(&self, _: &[i16], _: &str) -> Result<String, String> {
        Ok("fix the login".to_string())
    }

    fn stop(&self) {}
}

/// A window's dictation, with the system, the recognizer on this computer and the microphone put in. Talks are in Russian, and the sound of one that fails is kept.
struct Room {
    voice: Voice,
    at: Instant,
}

impl Room {
    fn new(recognizer: VoiceRecognizer, own: LocalSenses) -> Room {
        for counter in [&LOOKED, &SYSTEM_ASKED, &SYSTEM_OPENED, &ASKED, &OPENED, &STOPPED, &CANCELLED] {
            counter.with(|count| count.set(0));
        }
        LANGUAGES.with(|asked| asked.borrow_mut().clear());
        ANSWER.with(|answer| *answer.borrow_mut() = Access::Ready);
        OPENED_FOR.with(|opened| *opened.borrow_mut() = None);
        let config = VoiceConfig { mode: VoiceMode::Hold, recognizer, keep_failed: true, language: "ru-RU".to_string(), ..VoiceConfig::default() };
        let mut voice = Voice::new(config, Senses { access: system_allows, ask: system_asks, listen: system_listens }, true).0;
        voice.standing_in(Arc::new(Engine), Box::new(Moment::now));
        voice.standing_in_local(own);
        Room { voice, at: Instant::now() }
    }

    /// The recognizer on this computer is the one chosen, and it is there.
    fn local() -> Room {
        Room::new(VoiceRecognizer::Local, own(own_listens))
    }

    /// The system's recognizer is the one chosen, as it is for everyone until they choose otherwise.
    fn system() -> Room {
        Room::new(VoiceRecognizer::System, own(own_listens))
    }

    /// What the recognizer on this computer says from now on of whether a talk can begin.
    fn says(&self, access: Access) {
        ANSWER.with(|answer| *answer.borrow_mut() = access);
    }

    /// The person changes a setting.
    fn change(&mut self, edit: impl FnOnce(&mut VoiceConfig)) {
        let mut config = self.voice.config.clone();
        edit(&mut config);
        self.voice.reconfigure(config);
    }

    /// A tap: the key goes down and comes up at once, so that the talk listens on, and the words so far are heard at the second.
    fn taps_and_says(&mut self, words: &str) {
        self.voice.pressed(self.at);
        self.voice.released(self.at + Duration::from_millis(100));
        self.voice.heard(Heard::Words(words.to_string()), self.at + secs(2));
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn a_talk_is_heard_by_the_recognizer_on_this_computer_alone_and_its_words_are_typed() {
    let mut room = Room::local();
    assert!(room.voice.ready(), "dictation is ready where the recognizer on this computer says it can begin");
    assert_eq!(room.voice.pressed(room.at), None);
    assert!(room.voice.listening() && room.voice.talks() == 1);
    // It was asked about the language of the talk, and the microphone was opened for the same one, with a place for the sound.
    let asked = LANGUAGES.with(|asked| asked.borrow().clone());
    assert!(!asked.is_empty() && asked.iter().all(|language| language == "ru-RU"), "{asked:?}");
    assert_eq!(OPENED_FOR.with(|opened| opened.borrow().clone()), Some(("ru-RU".to_string(), true)));
    assert_eq!(count(&OPENED), 1);
    assert_eq!(asked_of_the_system(), (0, 0, 0), "the system was asked for none of it");
    // The key comes up: the microphone is closed and the last words are awaited.
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    assert_eq!(room.voice.released(room.at + secs(2)), None);
    assert_eq!((count(&STOPPED), room.voice.listening(), room.voice.has_the_microphone()), (1, false, true));
    let typed = room.voice.heard(Heard::Said("Fix the login.".to_string()), room.at + secs(4));
    assert_eq!(typed.as_deref(), Some("Fix the login."));
    assert!(!room.voice.has_the_microphone());
    assert_eq!(asked_of_the_system(), (0, 0, 0));
}

#[test]
fn the_last_phrase_is_waited_for_longer_than_the_systems_and_never_for_ever() {
    // The last phrase is heard when the audio ends, and the program that hears it may have to start first: three seconds are not given.
    let mut room = Room::local();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    room.voice.released(room.at + secs(2));
    assert_eq!(room.voice.tick(room.at + secs(6)), None);
    assert_eq!(room.voice.tick(room.at + secs(30)), None);
    assert!(room.voice.has_the_microphone() && count(&CANCELLED) == 0, "it is waited for");
    let typed = room.voice.heard(Heard::Said("fix the login".to_string()), room.at + secs(31));
    assert_eq!(typed.as_deref(), Some("fix the login"), "its last phrase is typed with the rest");
    assert!(!room.voice.has_the_microphone());

    // Not for ever: the program is let go of, and the words that were heard are typed, not lost.
    room.voice.pressed(room.at + secs(100));
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(101));
    room.voice.released(room.at + secs(102));
    assert_eq!(room.voice.tick(room.at + secs(146)), None);
    assert_eq!(room.voice.tick(room.at + secs(147)).as_deref(), Some("fix the"));
    assert_eq!(count(&CANCELLED), 1);
    assert!(!room.voice.has_the_microphone());

    // Where the system's recognizer is chosen it is as it always was.
    let mut room = Room::system();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    room.voice.released(room.at + secs(2));
    assert_eq!(room.voice.tick(room.at + secs(4)), None);
    assert_eq!(room.voice.tick(room.at + secs(5)).as_deref(), Some("fix the"));
    assert_eq!(count(&CANCELLED), 1);
}

#[test]
fn a_talk_that_is_being_said_goes_on_while_the_recognizer_on_this_computer_has_no_word_to_show() {
    // A tap listens on until a pause in the words, and this recognizer shows no word while a phrase is being said: the sound says that the person is still talking.
    let mut room = Room::local();
    room.taps_and_says("fix the login");
    for at in 3..=8 {
        room.voice.heard(Heard::Level(0.3), room.at + secs(at));
        assert_eq!(room.voice.tick(room.at + secs(at)), None);
        assert!(room.voice.listening(), "{at} s into the talk");
    }
    assert_eq!(room.voice.tick(room.at + secs(10)), None);
    assert!(room.voice.listening());
    // The sound stops: the pause is counted from there, and the talk ends as that of a tap does.
    assert_eq!(room.voice.tick(room.at + secs(11)), None);
    assert!(!room.voice.listening() && room.voice.has_the_microphone());
    assert_eq!(count(&STOPPED), 1);

    // A room that is only noisy is no talk: its quiet levels keep nothing open.
    let mut room = Room::local();
    room.taps_and_says("fix the login");
    for at in 3..=4 {
        room.voice.heard(Heard::Level(0.01), room.at + secs(at));
    }
    room.voice.tick(room.at + secs(5));
    assert!(!room.voice.listening());

    // The system's recognizer shows its words as they come, and what the microphone hears of the room is no word of it.
    let mut room = Room::system();
    room.taps_and_says("fix the login");
    for at in 3..=4 {
        room.voice.heard(Heard::Level(0.3), room.at + secs(at));
    }
    room.voice.tick(room.at + secs(5));
    assert!(!room.voice.listening());
}

#[test]
fn where_the_microphone_is_not_allowed_yet_the_person_is_asked_for_it_alone() {
    let mut room = Room::local();
    room.says(Access::Undecided);
    assert!(!room.voice.ready());
    assert_eq!(room.voice.pressed(room.at), None);
    assert_eq!((count(&ASKED), count(&OPENED)), (1, 0), "the microphone is asked for, and not opened");
    assert_eq!(asked_of_the_system(), (0, 0, 0), "the speech recognition of the system is not asked for");
    assert_eq!(room.voice.describe().as_deref(), Some("notice: Allow the microphone when macOS asks"));
    assert!(!room.voice.has_the_microphone() && room.voice.talks() == 0);
    // The question is on the screen: the key again does not ask it twice.
    room.voice.pressed(room.at + secs(1));
    assert_eq!(count(&ASKED), 1);
    // The person allowed it: the next press listens.
    assert_eq!(room.voice.heard(Heard::Access(Ok(())), room.at + secs(3)), None);
    assert_eq!(room.voice.describe().as_deref(), Some("notice: Allowed. Press the key again, and talk"));
    room.says(Access::Ready);
    room.voice.pressed(room.at + secs(4));
    assert!(room.voice.listening());
    assert_eq!((count(&OPENED), asked_of_the_system()), (1, (0, 0, 0)));

    // The window asks as it opens, without the key.
    let mut room = Room::local();
    room.says(Access::Undecided);
    room.voice.ask_access(room.at);
    assert_eq!((count(&ASKED), asked_of_the_system()), (1, (0, 0, 0)));
    assert_eq!(room.voice.describe().as_deref(), Some("notice: Allow the microphone when macOS asks"));
}

#[test]
fn where_the_recognizer_cannot_be_had_the_strip_says_why_in_its_words_and_nothing_is_opened() {
    let why = "The speech model is not on this computer yet";
    let mut room = Room::local();
    room.says(Access::Refused(why.to_string()));
    assert!(!room.voice.ready());
    for press in 0..2 {
        assert_eq!(room.voice.pressed(room.at + secs(press)), None);
        let bar = room.voice.bar().expect("the strip says why");
        assert_eq!((bar.stage, bar.words.as_str()), (Stage::Unavailable, why));
    }
    assert_eq!(room.voice.describe(), Some(format!("failed: {why}")));
    assert_eq!((count(&OPENED), count(&ASKED), room.voice.talks()), (0, 0, 0));
    assert_eq!(asked_of_the_system(), (0, 0, 0), "the system's recognizer is not put in its place");
    assert!(!room.voice.holds_failed() && room.voice.tap.is_none());
}

#[test]
fn a_microphone_that_will_not_open_ends_the_talk_with_its_reason_and_keeps_no_sound() {
    let mut room = Room::new(VoiceRecognizer::Local, own(own_cannot_listen));
    assert_eq!(room.voice.pressed(room.at), None);
    let bar = room.voice.bar().expect("the strip says why");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::Unavailable, "The microphone is used by another program"));
    assert!(!room.voice.has_the_microphone() && !room.voice.holds_failed() && room.voice.tap.is_none());
    assert_eq!((count(&OPENED), asked_of_the_system()), (1, (0, 0, 0)), "the system's microphone was not tried in its place");
}

#[test]
fn a_talk_that_fails_after_words_types_them_and_one_that_fails_before_any_keeps_its_sound_for_a_second_try() {
    let mut room = Room::local();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    let typed = room.voice.heard(Heard::Failed("The recognizer stopped".to_string()), room.at + secs(2));
    assert_eq!(typed.as_deref(), Some("fix the"), "what was heard is not thrown away for what went wrong after it");
    assert!(!room.voice.has_the_microphone() && !room.voice.holds_failed());

    // With no word to show for it, the sound that the microphone gave is held, and the recognizer on this computer is asked to hear it again.
    room.voice.pressed(room.at + secs(10));
    assert_eq!(room.voice.heard(Heard::Failed("The recognizer stopped".to_string()), room.at + secs(11)), None);
    assert_eq!(room.voice.bar().map(|bar| bar.stage), Some(Stage::Retry));
    let run = room.voice.retry().expect("the recognizer on this computer can be used");
    assert_eq!(run.sound.len(), 16_000);
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".to_string())).as_deref(), Some("fix the login"));
    assert!(!room.voice.holds_failed(), "the sound has done what it was kept for");
    assert_eq!(asked_of_the_system(), (0, 0, 0));
}

#[test]
fn giving_a_talk_up_closes_the_microphone_and_types_nothing() {
    let mut room = Room::local();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("delete everything".to_string()), room.at + secs(1));
    room.voice.cancel(room.at + secs(2));
    assert_eq!((count(&CANCELLED), room.voice.has_the_microphone()), (1, false));
    // What it was still saying comes late: it is of a talk that is over.
    assert_eq!(room.voice.heard(Heard::Said("delete everything".to_string()), room.at + secs(3)), None);
    // The same while the last words are awaited.
    room.voice.pressed(room.at + secs(10));
    room.voice.heard(Heard::Words("run it".to_string()), room.at + secs(11));
    room.voice.released(room.at + secs(12));
    assert!(room.voice.has_the_microphone() && !room.voice.listening());
    room.voice.cancel(room.at + secs(13));
    assert_eq!(count(&CANCELLED), 2);
    assert_eq!(room.voice.heard(Heard::Said("run it".to_string()), room.at + secs(14)), None);
    assert!(room.voice.bar().is_none() && !room.voice.holds_failed());
}

#[test]
fn a_talk_goes_on_as_it_began_when_the_choice_is_changed_and_the_next_one_is_heard_by_the_new_choice() {
    let mut room = Room::local();
    room.voice.pressed(room.at);
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    // The system's recognizer is chosen while the talk goes on.
    room.change(|config| config.recognizer = VoiceRecognizer::System);
    room.voice.released(room.at + secs(2));
    assert_eq!(room.voice.tick(room.at + secs(10)), None);
    assert!(room.voice.has_the_microphone(), "the last phrase is still waited for, as it was when the talk began");
    let typed = room.voice.heard(Heard::Said("fix the login".to_string()), room.at + secs(11));
    assert_eq!(typed.as_deref(), Some("fix the login"));
    assert_eq!(asked_of_the_system(), (0, 0, 0));
    // The next talk is the system's: it is asked for what it needs, the recognizer on this computer is not, and its last words are waited for three seconds.
    let asked = LANGUAGES.with(|asked| asked.borrow().len());
    room.voice.pressed(room.at + secs(20));
    assert_eq!((asked_of_the_system(), count(&OPENED)), ((1, 0, 1), 1));
    assert_eq!(LANGUAGES.with(|asked| asked.borrow().len()), asked, "the recognizer on this computer was not asked about it");
    room.voice.heard(Heard::Words("fix".to_string()), room.at + secs(21));
    room.voice.released(room.at + secs(22));
    assert_eq!(room.voice.tick(room.at + secs(24)), None);
    assert_eq!(room.voice.tick(room.at + secs(25)).as_deref(), Some("fix"));
}
