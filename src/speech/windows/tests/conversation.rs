//! A spoken conversation end to end with the Windows microphone in it: the real `Turns` of the conversation, over `WindowsMic`, over a PC of stand-ins. The window's clock is a stepped one;
//! the thread of a capture runs in real time, and the test waits for what it has told.

use super::super::{Event, Facts, Takes, Trouble, WindowsMic};
use super::fake::{Fake, pc, recognizer, wait_until};
use crate::speech::Access;
use crate::voice::turns::tests::fixtures::{Clock, binding, open_look};
use crate::voice::turns::{Agent, Config, Microphone, Notice, Phase, Snapshot, Submission, Turns};
use std::sync::Arc;

struct Talk {
    turns: Turns,
    clock: Clock,
    fake: Arc<Fake>,
    /// Milliseconds of the window's own clock, which only moves when the test moves it.
    ms: u64,
}

impl Talk {
    fn new(fake: Arc<Fake>, config: Config) -> Talk {
        let mut turns = Turns::silent(Box::new(WindowsMic::with(fake.clone())));
        let clock = Clock::new();
        turns.start(binding(Agent::Claude), config, open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
        Talk { turns, clock, fake, ms: 0 }
    }

    /// The window asks the devices what happened, a millisecond of its own time at a time, until `done` says so.
    fn until(&mut self, what: &str, mut done: impl FnMut(&Snapshot) -> bool) -> Option<Submission> {
        let mut sent = None;
        let (turns, clock, ms) = (&mut self.turns, &self.clock, &mut self.ms);
        wait_until(what, || {
            *ms += 1;
            sent = sent.take().or_else(|| turns.tick(clock.at(*ms)));
            sent.is_some() || turns.snapshot(clock.at(*ms)).is_some_and(|snapshot| done(&snapshot))
        });
        sent
    }

    fn jump(&mut self, ms: u64) {
        self.ms += ms;
    }

    fn at(&self) -> std::time::Instant {
        self.clock.at(self.ms)
    }
}

fn english() -> Arc<Fake> {
    Fake::english()
}

fn pc_with_russian() -> Facts {
    let mut facts = pc();
    facts.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    facts
}

#[test]
fn a_person_holds_the_key_says_a_sentence_in_english_and_it_goes_once_as_they_said_it() {
    let mut talk = Talk::new(english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    wait_until("the recognizer is open", || talk.fake.opened().len() == 1);
    talk.fake.tell(Event::Listening);
    talk.fake.tell(Event::Hypothesis("run the".into()));
    talk.fake.phrase("run the tests", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "run the tests");
    talk.jump(900);
    let at = talk.at();
    talk.fake.when_finished(vec![Event::Ended]);
    assert_eq!(talk.turns.key_up(at), None, "the words go when the recognizer has given its last, and not before");
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "run the tests");
    wait_until("the recognizer is dropped", || talk.fake.released() == 1);
    assert_eq!(talk.fake.script().finish_asked, 1);
    assert_eq!(talk.turns.ignored(), 0);
}

#[test]
fn a_sentence_in_russian_is_heard_by_a_russian_recognizer_and_goes_as_it_was_said() {
    let fake = Fake::new(pc_with_russian());
    let mut talk = Talk::new(fake, Config { language: "ru-RU".into(), ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    wait_until("the recognizer is open", || talk.fake.opened().len() == 1);
    assert!(matches!(&talk.fake.opened()[0].1, super::super::Way::OnThisPc { recognizer, .. } if recognizer == "MS-1049-80-DESK"));
    talk.fake.tell(Event::Listening);
    talk.fake.phrase("запусти тесты", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "запусти тесты");
    talk.jump(900);
    let at = talk.at();
    talk.fake.when_finished(vec![Event::Ended]);
    assert_eq!(talk.turns.key_up(at), None);
    let sent = talk.until("the words go", |_| false).expect("the words were handed over");
    assert_eq!(sent.text, "запусти тесты");
}

#[test]
fn russian_that_this_pc_cannot_take_on_this_pc_is_told_before_anyone_speaks_and_nothing_is_opened() {
    let mut talk = Talk::new(english(), Config { language: "ru-RU".into(), ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    let mut told = None;
    talk.until("the conversation says why", |snapshot| {
        told = match &snapshot.notice {
            Some(Notice::Failed(why)) => Some(why.clone()),
            _ => None,
        };
        told.is_some()
    });
    let why = told.expect("a notice");
    assert!(why.contains("ru-RU") && why.contains("without a network"), "the exact missing capability is what the person reads: {why}");
    assert!(talk.fake.opened().is_empty(), "no microphone was opened for it");
    let snapshot = talk.turns.snapshot(talk.at()).expect("a conversation");
    assert!(!snapshot.listening);
    assert_eq!(snapshot.phase, Phase::Idle);
}

#[test]
fn a_person_who_has_not_said_yes_to_online_dictation_is_not_heard_online() {
    let mut talk = Talk::new(english(), Config { language: "ru-RU".into(), on_device: false, ..Config::default() });
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    let mut told = None;
    talk.until("the conversation says why", |snapshot| {
        told = match &snapshot.notice {
            Some(Notice::Failed(why)) => Some(why.clone()),
            _ => None,
        };
        told.is_some()
    });
    assert!(told.expect("a notice").contains("Microsoft"), "the person is told that the voice would go to Microsoft");
    assert!(talk.fake.opened().is_empty());
}

#[test]
fn a_person_who_says_nothing_is_told_that_nothing_was_heard_and_nothing_is_sent() {
    let mut talk = Talk::new(english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    wait_until("the recognizer is open", || talk.fake.opened().len() == 1);
    talk.fake.tell(Event::Listening);
    // MENDED TO THE NEW FACT: a talk with no words is told by what the microphone gave, and here the microphone hands on a reading of ordinary loudness, so sound reached the recognizer.
    talk.fake.tell(Event::Level(0.2));
    talk.jump(900);
    let at = talk.at();
    talk.fake.when_finished(vec![Event::Ended]);
    assert_eq!(talk.turns.key_up(at), None);
    let mut notice = None;
    let sent = talk.until("the conversation says what happened", |snapshot| {
        notice = snapshot.notice.clone();
        notice.is_some()
    });
    assert_eq!(sent, None);
    assert_eq!(notice, Some(Notice::HeardNothing));
    wait_until("the recognizer is dropped", || talk.fake.released() == 1);
}

#[test]
fn a_microphone_that_hands_on_no_reading_is_told_as_no_sound_and_nothing_is_sent() {
    let mut talk = Talk::new(english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    wait_until("the recognizer is open", || talk.fake.opened().len() == 1);
    talk.fake.tell(Event::Listening);
    talk.jump(900);
    let at = talk.at();
    talk.fake.when_finished(vec![Event::Ended]);
    assert_eq!(talk.turns.key_up(at), None);
    let mut notice = None;
    let sent = talk.until("the conversation says what happened", |snapshot| {
        notice = snapshot.notice.clone();
        notice.is_some()
    });
    assert_eq!(sent, None);
    assert_eq!(notice, Some(Notice::NoSound), "a recognizer that was open for almost a second and heard no loudness at all is not blamed on the person's voice");
    wait_until("the recognizer is dropped", || talk.fake.released() == 1);
}

#[test]
fn a_microphone_that_is_unplugged_in_the_middle_of_a_sentence_stops_it_with_the_reason_and_sends_nothing() {
    let mut talk = Talk::new(english(), Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    wait_until("the recognizer is open", || talk.fake.opened().len() == 1);
    talk.fake.tell(Event::Listening);
    talk.fake.phrase("delete every", 1);
    talk.until("the words are on the screen", |snapshot| snapshot.words == "delete every");
    talk.fake.tell(Event::Trouble(Trouble::DeviceLost));
    let mut notice = None;
    let sent = talk.until("the conversation says what happened", |snapshot| {
        notice = snapshot.notice.clone();
        notice.is_some()
    });
    assert_eq!(sent, None, "half a sentence is never sent");
    assert_eq!(notice, Some(Notice::Failed(Trouble::DeviceLost.say())));
    wait_until("the recognizer is dropped", || talk.fake.released() == 1);
}

#[test]
fn windows_that_refuses_the_microphone_is_a_refusal_of_the_port_and_opens_nothing() {
    let fake = english();
    *fake.refusal.lock().unwrap() = Some(Trouble::Denied);
    let mic = WindowsMic::with(fake.clone());
    assert_eq!(mic.access(), Access::Refused(Trouble::Denied.say()));
    let mut talk = Talk::new(fake, Config::default());
    let at = talk.at();
    assert_eq!(talk.turns.key_down(false, false, at), None);
    let snapshot = talk.turns.snapshot(talk.at()).expect("a conversation");
    assert_eq!(snapshot.notice, Some(Notice::Failed(Trouble::Denied.say())), "the conversation says why at once, as the port said it");
    assert!(talk.fake.opened().is_empty());
}
