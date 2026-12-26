//! The adapter of the system's microphone when it is opened for its level alone, over a stand-in for the system: what a watch gives and what it does not, when it is let go of, what is said of it
//! when the system takes the microphone away, and how it is handed on to a talk. A stand-in is no device: nothing here says that a real Mac does this with a real microphone or a real headset, and
//! the conversation itself never opens a watch until a way was tried on real equipment (`barge::PROVEN`).

use super::super::*;
use crate::speech::{Access, Ear, Eye, Heard, Settings, Sink};
use crate::voice::Senses;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// What the stand-in for the system saw, and what it is told to do next: one for each test, kept on the thread that runs it.
#[derive(Default)]
struct Eyes {
    processing: Cell<Option<bool>>,
    /// How many watches were opened.
    opened: Cell<u32>,
    /// How many times a microphone was told to close, by being shut, cancelled or stopped.
    closed: Cell<u32>,
    /// How many talks that a watch became were dropped.
    dropped: Cell<u32>,
    /// The channel that the last watch was opened with, and the channel of the talk that it became.
    sink: RefCell<Option<Sink>>,
    talk: RefCell<Option<Sink>>,
    /// Why a watch cannot be opened, why it cannot become a talk, and the words of a microphone that went.
    refuse: RefCell<Option<String>>,
    refuse_adopt: RefCell<Option<String>>,
    lost: RefCell<Option<String>>,
    /// What each watch that became a talk was asked: how much of the sound before, in which language, and whether on this computer.
    adopted: RefCell<Vec<(Duration, String, bool)>>,
}

thread_local! {
    static EYES: RefCell<Rc<Eyes>> = RefCell::new(Rc::new(Eyes::default()));
}

/// A new stand-in for the system, for the test that is running.
fn fresh() -> Rc<Eyes> {
    let eyes = Rc::new(Eyes::default());
    EYES.with(|slot| *slot.borrow_mut() = eyes.clone());
    eyes
}

fn eyes() -> Rc<Eyes> {
    EYES.with(|slot| slot.borrow().clone())
}

/// The stand-in for a microphone that is open for its level alone.
struct Staring(Rc<Eyes>);

impl Ear for Staring {
    fn voice_processing(&self) -> Option<bool> {
        self.0.processing.get()
    }

    fn stop(&self) {
        self.0.closed.set(self.0.closed.get() + 1);
    }

    fn cancel(&self) {
        self.0.closed.set(self.0.closed.get() + 1);
    }

    fn lost(&self) -> Option<String> {
        self.0.lost.borrow().clone()
    }
}

impl Eye for Staring {
    fn adopt(self: Box<Self>, preroll: Duration, settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
        if let Some(why) = self.0.refuse_adopt.borrow().clone() {
            self.0.closed.set(self.0.closed.get() + 1);
            return Err(why);
        }
        self.0.adopted.borrow_mut().push((preroll, settings.language.clone(), settings.on_device));
        *self.0.talk.borrow_mut() = Some(sink);
        Ok(Box::new(Talking(self.0.clone())))
    }
}

/// What the watch became: a talk on the very microphone.
struct Talking(Rc<Eyes>);

impl Ear for Talking {
    fn voice_processing(&self) -> Option<bool> {
        self.0.processing.get()
    }

    fn stop(&self) {
        self.0.closed.set(self.0.closed.get() + 1);
    }

    fn cancel(&self) {
        self.0.closed.set(self.0.closed.get() + 1);
    }

    fn lost(&self) -> Option<String> {
        self.0.lost.borrow().clone()
    }
}

impl Drop for Talking {
    fn drop(&mut self) {
        self.0.dropped.set(self.0.dropped.get() + 1);
    }
}

/// Opens the stand-in watch, or says what it was told to say.
fn open_eye(sink: Sink) -> Result<Box<dyn Eye>, String> {
    let eyes = eyes();
    if let Some(why) = eyes.refuse.borrow().clone() {
        return Err(why);
    }
    eyes.opened.set(eyes.opened.get() + 1);
    *eyes.sink.borrow_mut() = Some(sink);
    Ok(Box::new(Staring(eyes)))
}

fn ready() -> Access {
    Access::Ready
}

fn no_question(_: Sink) {}

fn no_talk(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    Err("a talk is not opened here".into())
}

fn senses() -> Senses {
    Senses { access: ready, ask: no_question, listen: no_talk }
}

/// The adapter, over the stand-in for the system.
fn mic() -> SenseMic {
    SenseMic::new(senses()).watching(open_eye)
}

fn id(n: u32) -> CaptureId {
    CaptureId::new(Call::next(), n)
}

#[test]
fn processing_is_read_from_the_live_capture_and_never_remembered_after_close() {
    let eyes = fresh();
    let mut mic = mic();
    let (watch, talk) = (id(1), id(2));
    eyes.processing.set(Some(true));
    assert_eq!(mic.processing(), Processing::Unknown);
    mic.watch(watch).unwrap();
    assert_eq!(mic.processing(), Processing::On);
    eyes.processing.set(Some(false));
    assert_eq!(mic.processing(), Processing::Off);
    mic.adopt(watch, talk, Duration::ZERO, "", true).unwrap();
    assert_eq!(mic.processing(), Processing::Off);
    eyes.processing.set(Some(true));
    assert_eq!(mic.processing(), Processing::On);
    mic.cancel(talk);
    assert_eq!(mic.processing(), Processing::Unknown);
    assert!(mic.open_processed(id(3), "", true).is_err());
    assert_eq!(mic.processing(), Processing::Unknown);
    assert_eq!(eyes.opened.get(), 1);
}

#[test]
fn a_port_with_no_way_to_watch_says_so_and_is_never_asked_to_open_one() {
    let eyes = fresh();
    let mut mic = SenseMic::new(senses());
    assert!(!mic.can_watch());
    assert_eq!(mic.watch(id(1)), Err(String::new()));
    assert_eq!(mic.adopt(id(1), id(2), Duration::from_millis(300), "", false), Err(String::new()));
    assert!(!mic.busy());
    assert_eq!(eyes.opened.get(), 0);
}

#[test]
fn a_port_with_a_way_to_watch_says_so_and_opens_nothing_until_it_is_asked() {
    let eyes = fresh();
    let mut mic = mic();
    assert!(mic.can_watch());
    assert!(mic.poll().is_empty());
    assert!(!mic.busy(), "nothing is open, and nothing is looked at");
    assert_eq!(eyes.opened.get(), 0);
}

#[test]
fn a_watch_gives_its_levels_and_nothing_else_and_is_let_go_of_when_it_is_shut() {
    let eyes = fresh();
    let mut mic = mic();
    let watch = id(1);
    mic.watch(watch).expect("it opens");
    assert!(mic.busy(), "the window goes on looking at it");
    let sink = eyes.sink.borrow().clone().expect("the channel it was opened with");
    for heard in [Heard::Level(0.3), Heard::Words("hello".into()), Heard::Said("hello".into()), Heard::Level(0.5)] {
        sink.unbounded_send(heard).expect("it takes it");
    }
    assert_eq!(
        mic.poll(),
        vec![MicEvent::Heard(watch, Heard::Level(0.3)), MicEvent::Heard(watch, Heard::Level(0.5))],
        "a watch has no recognizer: words that come with its number were not heard by anything"
    );
    assert!(mic.busy());
    assert_eq!(eyes.closed.get(), 0);
    mic.unwatch(watch);
    assert_eq!(eyes.closed.get(), 1, "the microphone is let go of when the watch is shut");
    assert!(!mic.busy());
    assert!(sink.unbounded_send(Heard::Level(0.9)).is_err(), "what it says after has nowhere to go");
    assert!(mic.poll().is_empty());
    mic.unwatch(watch);
    assert_eq!(eyes.closed.get(), 1, "a watch that is not open is no matter");
}

#[test]
fn a_watch_whose_microphone_the_system_took_away_is_told_once_and_let_go_of_and_nothing_is_opened_in_its_place() {
    let eyes = fresh();
    let mut mic = mic();
    let watch = id(1);
    mic.watch(watch).expect("it opens");
    let sink = eyes.sink.borrow().clone().expect("the channel");
    sink.unbounded_send(Heard::Level(0.2)).expect("it takes it");
    *eyes.lost.borrow_mut() = Some("the headset was unplugged".into());
    assert_eq!(
        mic.poll(),
        vec![MicEvent::Heard(watch, Heard::Level(0.2)), MicEvent::Lost(watch, "the headset was unplugged".into())],
        "what it gave before it went is told first"
    );
    assert_eq!(eyes.closed.get(), 1);
    assert!(!mic.busy());
    assert!(mic.poll().is_empty(), "it is told once");
    assert_eq!(eyes.opened.get(), 1, "nothing was opened in its place");
}

#[test]
fn a_watch_that_says_it_failed_is_told_and_let_go_of() {
    let eyes = fresh();
    let mut mic = mic();
    let watch = id(1);
    mic.watch(watch).expect("it opens");
    let sink = eyes.sink.borrow().clone().expect("the channel");
    sink.unbounded_send(Heard::Failed("it broke".into())).expect("it takes it");
    assert_eq!(mic.poll(), vec![MicEvent::Heard(watch, Heard::Failed("it broke".into()))]);
    assert_eq!(eyes.closed.get(), 1);
    assert!(!mic.busy());
}

#[test]
fn a_second_watch_is_never_opened_beside_the_first_and_the_same_one_asked_for_again_is_the_same() {
    let eyes = fresh();
    let mut mic = mic();
    let (first, second) = (id(1), id(2));
    mic.watch(first).expect("it opens");
    mic.watch(first).expect("the same one");
    assert_eq!(mic.watch(second), Err(String::new()), "a second microphone is not opened beside it");
    assert_eq!(eyes.opened.get(), 1);
}

#[test]
fn a_watch_that_cannot_be_opened_says_why_and_nothing_is_left_open() {
    let eyes = fresh();
    *eyes.refuse.borrow_mut() = Some("it would not open".into());
    let mut mic = mic();
    assert_eq!(mic.watch(id(1)), Err("it would not open".into()));
    assert!(!mic.busy());
    assert_eq!(eyes.opened.get(), 0);
}

#[test]
fn the_watch_becomes_the_talk_on_the_very_microphone_and_what_it_hears_from_then_on_is_the_talks() {
    let eyes = fresh();
    let mut mic = mic();
    let (watch, talk) = (id(1), id(2));
    mic.watch(watch).expect("it opens");
    let before = eyes.sink.borrow().clone().expect("the watch's channel");
    mic.adopt(watch, talk, Duration::from_millis(600), "ru-RU", true).expect("it is handed on");
    assert_eq!(eyes.opened.get(), 1, "a second microphone is not opened");
    assert_eq!(eyes.closed.get(), 0, "and this one is not closed");
    assert_eq!(*eyes.adopted.borrow(), vec![(Duration::from_millis(600), "ru-RU".to_string(), true)], "the sound before, and the language of the conversation");
    assert!(mic.busy());
    assert!(before.unbounded_send(Heard::Level(0.9)).is_err(), "what the watch said is let go of with it");
    mic.unwatch(watch);
    assert_eq!(eyes.closed.get(), 0, "the watch is no more: it is not shut a second time");
    let talking = eyes.talk.borrow().clone().expect("the talk's channel");
    talking.unbounded_send(Heard::Level(0.4)).expect("it takes it");
    talking.unbounded_send(Heard::Words("wait".into())).expect("it takes it");
    assert_eq!(mic.poll(), vec![MicEvent::Heard(talk, Heard::Level(0.4)), MicEvent::Heard(talk, Heard::Words("wait".into()))]);
    talking.unbounded_send(Heard::Said("wait".into())).expect("it takes it");
    assert_eq!(mic.poll(), vec![MicEvent::Heard(talk, Heard::Said("wait".into()))]);
    assert!(!mic.busy(), "a talk that said its last is let go of");
    assert_eq!(eyes.dropped.get(), 1, "and its microphone closes with it");
}

#[test]
fn the_talk_a_watch_became_is_told_when_its_microphone_goes_as_any_talk_is() {
    let eyes = fresh();
    let mut mic = mic();
    let (watch, talk) = (id(1), id(2));
    mic.watch(watch).expect("it opens");
    mic.adopt(watch, talk, Duration::from_millis(300), "", false).expect("it is handed on");
    assert!(mic.poll().is_empty(), "nothing went");
    *eyes.lost.borrow_mut() = Some("the input was changed".into());
    assert_eq!(mic.poll(), vec![MicEvent::Lost(talk, "the input was changed".into())]);
    assert_eq!(eyes.dropped.get(), 1, "its microphone is let go of");
    assert!(!mic.busy());
    assert!(mic.poll().is_empty());
    assert_eq!(eyes.opened.get(), 1, "nothing was opened in its place");
}

#[test]
fn a_watch_that_cannot_become_a_talk_says_why_and_leaves_nothing_open() {
    let eyes = fresh();
    *eyes.refuse_adopt.borrow_mut() = Some("it would not go on".into());
    let mut mic = mic();
    let (watch, talk) = (id(1), id(2));
    mic.watch(watch).expect("it opens");
    assert_eq!(mic.adopt(watch, talk, Duration::from_millis(300), "", false), Err("it would not go on".into()));
    assert!(!mic.busy());
    assert_eq!(eyes.closed.get(), 1, "the microphone is let go of");
}

#[test]
fn what_is_not_a_watch_is_not_handed_on_and_nothing_is_opened_for_it() {
    let eyes = fresh();
    let mut mic = mic();
    let (watch, talk) = (id(1), id(2));
    assert_eq!(mic.adopt(watch, talk, Duration::from_millis(300), "", false), Err(String::new()));
    mic.watch(watch).expect("it opens");
    mic.unwatch(watch);
    assert_eq!(mic.adopt(watch, talk, Duration::from_millis(300), "", false), Err(String::new()), "a watch that was shut is not one");
    assert!(!mic.busy());
    assert_eq!(eyes.opened.get(), 1);
    assert!(eyes.adopted.borrow().is_empty());
}

fn local_input(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    assert!(settings.on_device && settings.keep.is_none());
    let eyes = eyes();
    *eyes.sink.borrow_mut() = Some(sink);
    Ok(Box::new(Staring(eyes)))
}

fn duplex_mic() -> SenseMic {
    mic().with_processed(local_input)
}

#[test]
fn duplex_listening_keeps_words_private_until_the_same_input_is_adopted() {
    let eyes = fresh();
    eyes.processing.set(Some(true));
    let mut m = duplex_mic();
    let watch = id(1);
    m.watch_reply(watch, "ru-RU", "Слушаю. Сейчас активных задач нет.").unwrap();
    let send = |words: &str| eyes.sink.borrow().as_ref().unwrap().unbounded_send(Heard::Words(words.into())).unwrap();
    send("Сейчас активных");
    assert!(m.poll().is_empty());
    send("Ты меня слышишь?");
    assert_eq!(m.poll(), vec![MicEvent::Interruption(watch)]);
    let talk = id(2);
    m.adopt(watch, talk, Duration::ZERO, "ru-RU", true).unwrap();
    assert_eq!(m.poll(), vec![MicEvent::Heard(talk, Heard::Words("Ты меня слышишь?".into()))]);
    m.cancel(talk);
    assert!(!m.busy());
    assert_eq!(eyes.closed.get(), 1);
}

#[test]
fn terminal_batches_cannot_interrupt_playback_or_reach_a_restarted_call() {
    let eyes = fresh();
    eyes.processing.set(Some(true));
    let mut m = duplex_mic();
    for terminal in [Heard::Said("build complete".into()), Heard::Failed("offline".into())] {
        let watch = id(1);
        m.watch_reply(watch, "en", "Build complete.").unwrap();
        let old = eyes.sink.borrow().clone().unwrap();
        for event in [Heard::Level(0.6), Heard::Words("wait a second".into()), terminal] {
            old.unbounded_send(event).unwrap();
        }
        assert_eq!(m.poll(), vec![MicEvent::Heard(watch, Heard::Failed(String::new()))]);
        m.unwatch(watch);
        assert!(!m.busy());

        let next = id(1);
        m.watch_reply(next, "en", "New reply").unwrap();
        assert!(old.unbounded_send(Heard::Said("late".into())).is_err());
        let sink = eyes.sink.borrow().clone().unwrap();
        sink.unbounded_send(Heard::Said("Please wait".into())).unwrap();
        assert_eq!(m.poll(), vec![MicEvent::Interruption(next)]);
        let talk = CaptureId::new(next.call(), 2);
        m.adopt(next, talk, Duration::ZERO, "en", true).unwrap();
        assert_eq!(m.poll(), vec![MicEvent::Heard(talk, Heard::Said("Please wait".into()))]);
        assert!(!m.busy());
    }
}

#[test]
fn a_delayed_handover_keeps_the_first_word_and_waits_for_the_last_syllable() {
    use std::time::Instant;
    thread_local! {
        static NOW: Cell<Instant> = Cell::new(Instant::now());
    }
    let eyes = fresh();
    eyes.processing.set(Some(true));
    let mut m = SenseMic::with_clock(senses(), || NOW.with(Cell::get))
        .with_processed(local_input);
    let watch = id(1);
    let talk = CaptureId::new(watch.call(), 2);
    m.watch_reply(watch, "en", "Build complete").unwrap();
    let sink = eyes.sink.borrow().clone().unwrap();
    sink.unbounded_send(Heard::Words("wait".into())).unwrap();
    assert_eq!(m.poll(), vec![MicEvent::Interruption(watch)]);
    let advance = |ms| NOW.with(|t| t.set(t.get() + Duration::from_millis(ms)));
    advance(1800);
    m.adopt(watch, talk, Duration::ZERO, "en", true).unwrap();
    sink.unbounded_send(Heard::Level(0.0)).unwrap();
    assert_eq!(m.poll(), vec![
        MicEvent::Heard(talk, Heard::Words("wait".into())),
        MicEvent::Heard(talk, Heard::Level(0.0)),
    ]);
    m.stop_question(talk);
    assert_eq!(eyes.closed.get(), 0);
    advance(200);
    sink.unbounded_send(Heard::Said("wait here".into())).unwrap();
    assert_eq!(m.poll(), vec![MicEvent::Heard(talk, Heard::Said("wait here".into()))]);
    assert!(!m.busy());
}
