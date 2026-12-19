//! The recognizer that the person chose (`[voice] recognizer`) and the dictation of a Thread: a person who chose `local` gets it, or the reason it is not there, and never the system's recognizer,
//! which may use a network, in its place (`VoiceConfig::recognizer`). Nothing here listens with the one that runs on this computer, so the press is refused with the reason, and the system is asked for
//! nothing: not whether it lets dictation listen, not to ask the person, and not to listen. Where the system is chosen, and for the sound of a failed talk that is held, everything is as it was. The
//! system, the microphone and the recognizer on this computer are stand-ins that count what they are asked: nothing here listens, and nobody is asked for anything.

use super::*;
use crate::config::{VoiceMode, VoiceRecognizer};
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A microphone that counts what it is told.
struct Mic;

std::thread_local! {
    /// How often the stand-in system was asked whether it lets dictation listen, was asked to ask the person, and was asked to listen.
    static LOOKED: Cell<usize> = const { Cell::new(0) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
    static OPENED: Cell<usize> = const { Cell::new(0) };
    static STOPPED: Cell<usize> = const { Cell::new(0) };
    static CANCELLED: Cell<usize> = const { Cell::new(0) };
    /// Whether the last talk that opened the microphone was given a place to put its sound.
    static GIVEN: Cell<Option<bool>> = const { Cell::new(None) };
}

fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    counter.with(|count| count.set(count.get() + 1));
}

fn count(counter: &'static std::thread::LocalKey<Cell<usize>>) -> usize {
    counter.with(Cell::get)
}

/// What the system was asked, in all: (whether it lets, to ask the person, to listen).
fn asked_of_the_system() -> (usize, usize, usize) {
    (count(&LOOKED), count(&ASKED), count(&OPENED))
}

impl Ear for Mic {
    fn stop(&self) {
        bump(&STOPPED);
    }

    fn cancel(&self) {
        bump(&CANCELLED);
    }
}

/// A system that lets dictation listen, one that has not asked the person yet, and one that was refused.
fn allowed() -> Access {
    bump(&LOOKED);
    Access::Ready
}

fn undecided() -> Access {
    bump(&LOOKED);
    Access::Undecided
}

fn refused() -> Access {
    bump(&LOOKED);
    Access::Refused("The microphone is off for Cursio".to_string())
}

fn ask(_: Sink) {
    bump(&ASKED);
}

/// A microphone that opens, and puts a second of a tone in the place for the sound where the talk was given one.
fn open(settings: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    bump(&OPENED);
    GIVEN.with(|given| given.set(Some(settings.keep.is_some())));
    if let Some(keep) = &settings.keep {
        keep.push(16_000.0, &[0.5; 16_000]);
    }
    Ok(Box::new(Mic))
}

/// The recognizer on this computer: whether it can be used, how often it was asked to hear a sound and how often it was told to stop.
struct Engine {
    usable: Mutex<Result<(), String>>,
    heard: AtomicUsize,
    stopped: AtomicUsize,
}

impl Local for Engine {
    fn verified(&self) -> Result<(), String> {
        self.usable.lock().unwrap().clone()
    }

    fn hear(&self, _: &[i16], _: &str) -> Result<String, String> {
        self.heard.fetch_add(1, Ordering::SeqCst);
        Ok("fix the login".to_string())
    }

    fn stop(&self) {
        self.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

/// A window's dictation for the recognizer that was chosen, with the system, the microphone and the recognizer on this computer put in.
struct Room {
    voice: Voice,
    engine: Arc<Engine>,
    at: Instant,
}

impl Room {
    fn new(recognizer: VoiceRecognizer, keep_failed: bool, access: fn() -> Access) -> Room {
        for counter in [&LOOKED, &ASKED, &OPENED, &STOPPED, &CANCELLED] {
            counter.with(|count| count.set(0));
        }
        GIVEN.with(|given| given.set(None));
        let config = VoiceConfig { mode: VoiceMode::Hold, recognizer, keep_failed, ..VoiceConfig::default() };
        let mut voice = Voice::new(config, Senses { access, ask, listen: open }, true).0;
        let engine = Arc::new(Engine { usable: Mutex::new(Ok(())), heard: AtomicUsize::new(0), stopped: AtomicUsize::new(0) });
        voice.standing_in(engine.clone(), Box::new(Moment::now));
        Room { voice, engine, at: Instant::now() }
    }

    /// The recognizer on this computer can be used, or cannot and says why.
    fn usable(&self, usable: Result<(), String>) {
        *self.engine.usable.lock().unwrap() = usable;
    }

    /// The person changes a setting.
    fn change(&mut self, edit: impl FnOnce(&mut VoiceConfig)) {
        let mut config = self.voice.config.clone();
        edit(&mut config);
        self.voice.reconfigure(config);
    }

    /// A talk begins and fails, and says that the recognizer stopped.
    fn fails(&mut self) {
        self.voice.pressed(self.at);
        self.voice.heard(Heard::Failed("The recognizer stopped".to_string()), self.at + secs(1));
    }

    fn stage(&self) -> Option<Stage> {
        self.voice.bar().map(|bar| bar.stage)
    }

    /// The press was refused for the choice: the strip says why, in our words and not the system's; there is no talk, no microphone and no sound; and the system was asked for nothing.
    fn assert_refused(&self, what: &str) {
        assert_eq!(asked_of_the_system(), (0, 0, 0), "{what}: the system was not asked whether it lets, was not asked to ask the person and was not asked to listen");
        let bar = self.voice.bar().unwrap_or_else(|| panic!("{what}: the strip says why there is no dictation"));
        assert_eq!(bar.stage, Stage::Unavailable, "{what}");
        assert!(!bar.words.is_empty(), "{what}: explain the refusal");
        assert_eq!(self.voice.describe(), Some(format!("failed: {}", bar.words)), "{what}: the pill says it too");
        assert!(!self.voice.listening() && !self.voice.has_the_microphone() && self.voice.talks() == 0, "{what}: no talk began");
        assert!(self.voice.tap.is_none() && !self.voice.holds_failed(), "{what}: there is no place for a sound, and no sound is held");
        assert_eq!(GIVEN.with(Cell::get), None, "{what}: no microphone was opened for a talk to be given a place");
        assert_eq!(self.engine.heard.load(Ordering::SeqCst), 0, "{what}: the recognizer on this computer was given nothing to hear");
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A person who chose `local` is refused where the system would have been asked, whatever the recognizer on this computer says of itself: it is not used in the system's place where it is checked either.
fn refused_where_the_system_says(access: fn() -> Access) {
    for usable in [Ok(()), Err("The speech model is not downloaded yet".to_string())] {
        let mut room = Room::new(VoiceRecognizer::Local, true, access);
        room.usable(usable.clone());
        for press in 0..3 {
            assert_eq!(room.voice.pressed(room.at + secs(press)), None);
            room.assert_refused(&format!("press {press} with the recognizer on this computer {usable:?}"));
        }
        // Nothing is typed or sent for it: there is no talk to take words from.
        assert_eq!(room.voice.heard(Heard::Said("fix the login".to_string()), room.at + secs(4)), None);
        assert_eq!(room.voice.send_voice_input(room.at + secs(5)), None);
        room.assert_refused("words that came from nowhere, and Send voice input");
    }
}

#[test]
fn where_local_is_chosen_a_press_is_refused_and_the_system_that_would_have_let_it_listen_is_not_asked() {
    refused_where_the_system_says(allowed);
    // A key that is pressed to begin and pressed to end is refused to begin, and the second press has no talk to end.
    let mut room = Room::new(VoiceRecognizer::System, false, allowed);
    room.change(|config| {
        config.recognizer = VoiceRecognizer::Local;
        config.mode = VoiceMode::Toggle;
    });
    assert_eq!((room.voice.pressed(room.at), room.voice.pressed(room.at + secs(1))), (None, None));
    room.assert_refused("toggle");
}

#[test]
fn where_local_is_chosen_the_person_is_not_asked_to_allow_the_systems_recognizer() {
    refused_where_the_system_says(undecided);
}

#[test]
fn where_local_is_chosen_the_reason_is_ours_and_not_the_one_the_system_gives_for_itself() {
    refused_where_the_system_says(refused);
}

#[test]
fn where_local_is_chosen_the_person_is_not_asked_without_the_key_either() {
    let mut room = Room::new(VoiceRecognizer::Local, false, undecided);
    room.voice.ask_access(room.at);
    assert_eq!(asked_of_the_system(), (0, 0, 0), "the person is not asked, with or without the key");
    assert_eq!(room.voice.describe(), None, "and nothing says that they were");
    // The system, where it is chosen, is asked once, as it was.
    let mut room = Room::new(VoiceRecognizer::System, false, undecided);
    room.voice.ask_access(room.at);
    assert_eq!(asked_of_the_system(), (1, 1, 0));
    assert_eq!(room.voice.describe().as_deref(), Some("notice: Allow the microphone and speech recognition when macOS asks"));
}

#[test]
fn where_local_is_chosen_dictation_is_not_ready_and_the_system_is_not_even_looked_at() {
    let room = Room::new(VoiceRecognizer::Local, false, allowed);
    assert!(!room.voice.ready(), "dictation would not start now: the press is refused");
    assert_eq!(asked_of_the_system(), (0, 0, 0), "the system was not even looked at");
    // The system, where it is chosen, lets dictation be ready where it lets it, as it did.
    assert!(Room::new(VoiceRecognizer::System, false, allowed).voice.ready());
    assert!(!Room::new(VoiceRecognizer::System, false, refused).voice.ready());
}

#[test]
fn where_the_system_is_chosen_it_is_asked_and_answers_as_it_always_did() {
    let mut room = Room::new(VoiceRecognizer::System, false, allowed);
    assert_eq!(room.voice.pressed(room.at), None);
    assert_eq!(asked_of_the_system(), (1, 0, 1), "it lets, and the microphone opens");
    assert!(room.voice.listening() && room.voice.talks() == 1);
    let mut room = Room::new(VoiceRecognizer::System, false, undecided);
    assert_eq!(room.voice.pressed(room.at), None);
    assert_eq!(asked_of_the_system(), (1, 1, 0), "the person is asked, once");
    assert_eq!(room.voice.describe().as_deref(), Some("notice: Allow the microphone and speech recognition when macOS asks"));
    let mut room = Room::new(VoiceRecognizer::System, false, refused);
    assert_eq!(room.voice.pressed(room.at), None);
    assert_eq!(asked_of_the_system(), (1, 0, 0), "it refuses, and nothing is opened");
    let bar = room.voice.bar().expect("the strip says why, in the system's words");
    assert_eq!((bar.stage, bar.words.as_str()), (Stage::Unavailable, "The microphone is off for Cursio"));
    assert_eq!(VoiceConfig::default().recognizer, VoiceRecognizer::System, "the system's is what everyone has until they choose otherwise");
}

#[test]
fn a_refusal_is_put_away_by_cancel_and_by_time_and_there_was_no_microphone_to_close() {
    let mut room = Room::new(VoiceRecognizer::Local, true, allowed);
    room.voice.pressed(room.at);
    assert_eq!(room.stage(), Some(Stage::Unavailable));
    room.voice.cancel(room.at + secs(1));
    assert_eq!((room.voice.bar(), room.voice.describe()), (None, None), "Cancel puts the reason away");
    assert_eq!((count(&STOPPED), count(&CANCELLED)), (0, 0), "no microphone was open, so none was closed");
    // It goes by itself, as any trouble does.
    room.voice.pressed(room.at + secs(2));
    assert_eq!(room.stage(), Some(Stage::Unavailable));
    assert!(room.voice.wants_ticks());
    room.voice.tick(room.at + secs(10));
    assert_eq!((room.voice.bar(), room.voice.describe()), (None, None));
    assert!(!room.voice.wants_ticks());
    assert_eq!(asked_of_the_system(), (0, 0, 0));
}

#[test]
fn a_change_of_the_choice_is_taken_up_by_the_next_press_and_the_talk_that_is_going_on_goes_on() {
    let mut room = Room::new(VoiceRecognizer::System, false, allowed);
    room.voice.pressed(room.at);
    assert_eq!(asked_of_the_system(), (1, 0, 1));
    // `local` is chosen while the talk goes on: it ends as it began, with its words, and no other begins by it.
    room.change(|config| config.recognizer = VoiceRecognizer::Local);
    assert!(room.voice.listening(), "the talk that is going on was begun by the choice of its time");
    room.voice.heard(Heard::Words("fix the".to_string()), room.at + secs(1));
    assert_eq!(room.voice.released(room.at + secs(2)), None);
    assert_eq!(count(&STOPPED), 1);
    let typed = room.voice.heard(Heard::Said("Fix the login.".to_string()), room.at + secs(3));
    assert_eq!(typed.as_deref(), Some("Fix the login."));
    // The next press is refused, and the system is asked for nothing more.
    assert_eq!(room.voice.pressed(room.at + secs(10)), None);
    assert_eq!(asked_of_the_system(), (1, 0, 1));
    assert_eq!((room.stage(), room.voice.talks()), (Some(Stage::Unavailable), 1));
    // `system` is chosen again: the next press begins a talk, and Cancel closes it.
    room.change(|config| config.recognizer = VoiceRecognizer::System);
    assert_eq!(room.voice.pressed(room.at + secs(20)), None);
    assert_eq!(asked_of_the_system(), (2, 0, 2));
    assert!(room.voice.listening() && room.voice.talks() == 2);
    room.voice.cancel(room.at + secs(21));
    assert_eq!((count(&CANCELLED), room.voice.listening()), (1, false));
    // And `local` once more, with a talk that was cancelled: refused again.
    room.change(|config| config.recognizer = VoiceRecognizer::Local);
    room.voice.pressed(room.at + secs(30));
    assert_eq!(asked_of_the_system(), (2, 0, 2));
}

#[test]
fn a_sound_that_is_held_is_heard_again_on_this_computer_whatever_is_chosen_and_a_refused_press_does_not_take_it() {
    let mut room = Room::new(VoiceRecognizer::System, true, allowed);
    room.fails();
    assert_eq!(room.stage(), Some(Stage::Retry));
    assert_eq!(GIVEN.with(Cell::get), Some(true));
    room.change(|config| config.recognizer = VoiceRecognizer::Local);
    assert!(room.voice.holds_failed(), "the choice lets go of nothing");
    // The press is refused, which is no new talk: the sound that an earlier talk left is still offered a second try.
    assert_eq!(room.voice.pressed(room.at + secs(5)), None);
    assert_eq!(asked_of_the_system(), (1, 0, 1), "nothing of the system was asked for it");
    assert!(room.voice.holds_failed() && room.voice.talks() == 1);
    assert_eq!(room.stage(), Some(Stage::Retry));
    // The try is the recognizer on this computer's, which is what the person chose.
    let run = room.voice.retry().expect("the recognizer on this computer is usable");
    assert_eq!((run.id, run.sound.len()), (1, 16_000));
    assert_eq!(room.stage(), Some(Stage::Retrying));
    let words = room.voice.retried(run.id, Ok("fix the login".to_string()));
    assert_eq!(words.as_deref(), Some("fix the login"));
    assert!(!room.voice.holds_failed(), "the sound has done what it was kept for");
    // What is left on the screen is the reason for the press that was refused, which the strip of the sound had stood in front of, until its time is up.
    assert_eq!(room.stage(), Some(Stage::Unavailable));
    room.voice.tick(room.at + secs(10));
    assert_eq!(room.voice.bar(), None);
    // Where it cannot be used when the try is asked for, no sound is kept and the strip says why, as it always did.
    let mut room = Room::new(VoiceRecognizer::System, true, allowed);
    room.fails();
    room.change(|config| config.recognizer = VoiceRecognizer::Local);
    room.usable(Err("the model was removed".to_string()));
    assert!(room.voice.retry().is_none());
    let bar = room.voice.bar().expect("the strip says why it cannot be heard again");
    assert_eq!(bar.stage, Stage::NoRetry);
    assert!(bar.words.contains("the model was removed"));
    assert_eq!(format!("{:?}", room.voice.failed.as_ref().expect("held")), "Failed { state: cannot, samples: 0 }", "there is no sound in it");
    assert_eq!(room.engine.heard.load(Ordering::SeqCst), 0);
}

#[test]
fn turning_the_choice_does_not_end_a_try_that_is_going_on_and_turning_the_setting_off_still_lets_go_of_the_sound() {
    let mut room = Room::new(VoiceRecognizer::System, true, allowed);
    room.fails();
    let run = room.voice.retry().expect("kept");
    room.change(|config| config.recognizer = VoiceRecognizer::Local);
    assert_eq!(room.engine.stopped.load(Ordering::SeqCst), 0, "the try goes on");
    assert_eq!(room.stage(), Some(Stage::Retrying));
    room.change(|config| config.keep_failed = false);
    assert!(!room.voice.holds_failed(), "the switch of the sound is turned off");
    assert_eq!(room.engine.stopped.load(Ordering::SeqCst), 1, "and the try that was going on is ended with it");
    assert_eq!(room.voice.retried(run.id, Ok("fix the login".to_string())), None, "its answer is dropped");
}
