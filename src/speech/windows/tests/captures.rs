//! One capture in order, on a clock that only moves when a test moves it: what the conversation is told of what a recognizer says, in English and in Russian, in silence, with a final that
//! comes twice, with a callback that comes late, and when the recognizer is slow or fails.

use super::super::capture::{Capture, Limits};
use super::super::{Event, Slow, Stamped, Trouble};
use crate::speech::Heard;
use std::time::{Duration, Instant};

const ID: u64 = 7;

struct Rig {
    capture: Capture,
    t0: Instant,
}

impl Rig {
    fn new() -> Rig {
        let t0 = Instant::now();
        Rig { capture: Capture::new(ID, Limits::default(), t0), t0 }
    }

    fn at(&self, ms: u64) -> Instant {
        self.t0 + Duration::from_millis(ms)
    }

    /// What a recognizer of this capture tells at `ms`.
    fn tell(&mut self, ms: u64, events: Vec<Event>) -> Vec<Heard> {
        let stamped = events.into_iter().map(|event| Stamped { capture: ID, event }).collect();
        self.capture.step(self.at(ms), stamped)
    }

    fn phrase(text: &str, at: u64) -> Event {
        Event::Phrase { text: text.to_string(), at: Some(at) }
    }
}

fn hypothesis(text: &str) -> Event {
    Event::Hypothesis(text.to_string())
}

fn words(text: &str) -> Heard {
    Heard::Words(text.to_string())
}

#[test]
fn english_phrases_grow_into_one_text_and_the_talk_ends_with_one_said() {
    let mut rig = Rig::new();
    assert_eq!(rig.tell(10, vec![Event::Listening]), vec![]);
    assert_eq!(rig.tell(100, vec![hypothesis("run the")]), vec![words("run the")]);
    assert_eq!(rig.tell(200, vec![hypothesis("run the tests")]), vec![words("run the tests")]);
    assert_eq!(rig.tell(300, vec![Rig::phrase("run the tests", 1)]), vec![], "the same words as final are not told again");
    assert_eq!(rig.tell(500, vec![hypothesis("and then")]), vec![words("run the tests and then")]);
    assert_eq!(rig.tell(600, vec![Rig::phrase("and then commit", 2)]), vec![words("run the tests and then commit")]);
    assert!(rig.capture.finishing(rig.at(700)));
    assert_eq!(rig.tell(800, vec![Event::Ended]), vec![Heard::Said("run the tests and then commit".into())]);
    assert!(rig.capture.is_done());
}

#[test]
fn russian_phrases_are_taken_as_they_come() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    assert_eq!(rig.tell(100, vec![hypothesis("запусти")]), vec![words("запусти")]);
    assert_eq!(rig.tell(200, vec![Rig::phrase("запусти тесты", 1)]), vec![words("запусти тесты")]);
    assert_eq!(rig.tell(400, vec![Rig::phrase("  потом\nзакоммить ", 2)]), vec![words("запусти тесты потом закоммить")], "the recognizer's spaces and line ends are one space");
    assert!(rig.capture.finishing(rig.at(500)));
    assert_eq!(rig.tell(600, vec![Event::Ended]), vec![Heard::Said("запусти тесты потом закоммить".into())]);
}

#[test]
fn what_is_still_being_said_is_shown_and_never_made_final() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, Rig::phrase("one two", 1)]);
    assert_eq!(rig.tell(100, vec![hypothesis("three")]), vec![words("one two three")]);
    assert!(rig.capture.finishing(rig.at(200)));
    assert_eq!(rig.tell(300, vec![Event::Ended]), vec![Heard::Said("one two".into())], "a phrase that the recognizer did not finish is not in what is said");
}

#[test]
fn a_talk_that_was_asked_for_with_no_words_ends_with_an_empty_said_and_one_that_ended_by_itself_in_quiet_says_so() {
    let mut asked = Rig::new();
    asked.tell(10, vec![Event::Listening]);
    assert!(asked.capture.finishing(asked.at(500)));
    assert_eq!(asked.tell(600, vec![Event::Ended]), vec![Heard::Said(String::new())], "the conversation words what it does with nothing");

    let mut quiet = Rig::new();
    quiet.tell(10, vec![Event::Listening, hypothesis("uh")]);
    assert_eq!(quiet.tell(3000, vec![Event::Ended]), vec![Heard::Failed("Heard nothing".into())], "a hypothesis that was never made final is no words");
    assert!(quiet.capture.is_done());
}

#[test]
fn a_recognizer_that_ends_by_itself_with_words_says_them_once() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, Rig::phrase("hello", 1)]);
    assert_eq!(rig.tell(900, vec![Event::Ended]), vec![Heard::Said("hello".into())]);
}

#[test]
fn a_final_that_comes_twice_is_one_and_a_second_last_word_is_let_go() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    assert_eq!(rig.tell(100, vec![Rig::phrase("send it", 4), Rig::phrase("send it", 4)]), vec![words("send it")], "the same phrase at the same place is told once");
    assert_eq!(rig.capture.ignored(), 1);
    // Two phrases that read alike, said one after the other, are two.
    assert_eq!(rig.tell(200, vec![Rig::phrase("send it", 5)]), vec![words("send it send it")]);
    assert!(rig.capture.finishing(rig.at(300)));
    assert_eq!(rig.tell(400, vec![Event::Ended, Event::Ended, Rig::phrase("late", 9)]), vec![Heard::Said("send it send it".into())]);
    assert_eq!(rig.capture.ignored(), 3, "the second end and the phrase after the last word are let go and counted");
    assert!(rig.tell(500, vec![Event::Ended]).is_empty());
}

#[test]
fn a_final_with_no_place_is_never_taken_for_a_repeat() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening]);
    let phrase = || Event::Phrase { text: "yes".into(), at: None };
    assert_eq!(rig.tell(100, vec![phrase()]), vec![words("yes")]);
    assert_eq!(rig.tell(200, vec![phrase()]), vec![words("yes yes")], "a person may say yes twice");
}

#[test]
fn a_callback_that_is_late_or_is_of_another_capture_is_let_go() {
    let mut rig = Rig::new();
    let other = vec![
        Stamped { capture: ID - 1, event: Event::Phrase { text: "from before".into(), at: Some(1) } },
        Stamped { capture: ID + 1, event: Event::Trouble(Trouble::DeviceLost) },
        Stamped { capture: ID - 1, event: Event::Ended },
    ];
    assert_eq!(rig.capture.step(rig.at(10), other), vec![]);
    assert_eq!(rig.capture.ignored(), 3);
    assert!(!rig.capture.is_done(), "a callback of another capture ends nothing of this one");
    rig.tell(20, vec![Event::Listening, Rig::phrase("mine", 1)]);
    assert!(rig.capture.finishing(rig.at(30)));
    assert_eq!(rig.tell(40, vec![Event::Ended]), vec![Heard::Said("mine".into())]);
}

#[test]
fn a_failure_ends_it_with_what_to_do_and_nothing_after_it_is_told() {
    let mut rig = Rig::new();
    rig.tell(10, vec![Event::Listening, hypothesis("start")]);
    assert_eq!(rig.tell(100, vec![Event::Trouble(Trouble::DeviceLost)]), vec![Heard::Failed(Trouble::DeviceLost.say())]);
    assert!(rig.capture.is_done());
    assert!(rig.tell(200, vec![Rig::phrase("late", 1), Event::Level(0.5), Event::Ended]).is_empty());
    assert!(!rig.capture.finishing(rig.at(300)), "a capture that is over cannot be asked to finish");
}

#[test]
fn a_recognizer_that_is_slow_to_listen_to_finish_or_to_end_is_a_failure_that_says_which() {
    let limits = Limits::default();
    let mut slow_start = Rig::new();
    assert!(slow_start.tell(1000, vec![]).is_empty());
    let late = u64::try_from(limits.start.as_millis()).unwrap();
    assert_eq!(slow_start.tell(late, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Start).say())]);

    let mut slow_finish = Rig::new();
    slow_finish.tell(10, vec![Event::Listening, Rig::phrase("kept", 1)]);
    assert!(slow_finish.capture.finishing(slow_finish.at(1000)));
    assert!(slow_finish.tell(1000 + 2000, vec![]).is_empty());
    let last = 1000 + u64::try_from(limits.finish.as_millis()).unwrap();
    assert_eq!(slow_finish.tell(last, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Finish).say())], "the words that were heard are dropped with it, and not sent as if they were the last");

    let mut long = Rig::new();
    long.tell(10, vec![Event::Listening]);
    let whole = u64::try_from(limits.whole.as_millis()).unwrap();
    assert!(long.tell(whole - 1, vec![]).is_empty());
    assert_eq!(long.tell(whole, vec![]), vec![Heard::Failed(Trouble::Slow(Slow::Whole).say())]);
}

#[test]
fn asking_for_the_last_words_before_it_listens_asks_once_and_a_late_listening_changes_nothing() {
    let mut rig = Rig::new();
    assert!(rig.capture.finishing(rig.at(100)));
    assert!(!rig.capture.finishing(rig.at(200)), "asking twice asks once");
    assert!(rig.tell(1000, vec![Event::Listening]).is_empty(), "a recognizer that says it listens after it was asked to finish changes nothing");
    assert_eq!(rig.tell(1100, vec![Event::Ended]), vec![Heard::Said(String::new())]);
}

#[test]
fn levels_are_paced_and_kept_between_nothing_and_full() {
    let mut rig = Rig::new();
    rig.tell(0, vec![Event::Listening]);
    assert_eq!(rig.tell(10, vec![Event::Level(0.5)]), vec![Heard::Level(0.5)]);
    assert!(rig.tell(40, vec![Event::Level(0.7)]).is_empty(), "no faster than the pace");
    assert_eq!(rig.tell(80, vec![Event::Level(1.7)]), vec![Heard::Level(1.0)]);
    assert!(rig.tell(200, vec![Event::Level(f32::NAN)]).is_empty(), "a level that is not a number is no level");
    assert_eq!(rig.tell(300, vec![Event::Level(-1.0)]), vec![Heard::Level(0.0)]);
}

#[test]
fn words_that_have_not_changed_are_not_told_again() {
    let mut rig = Rig::new();
    rig.tell(0, vec![Event::Listening]);
    assert_eq!(rig.tell(10, vec![hypothesis("a")]), vec![words("a")]);
    assert!(rig.tell(20, vec![hypothesis("a"), hypothesis("  a ")]).is_empty());
    assert!(rig.tell(30, vec![hypothesis("")]).is_empty(), "nothing is not words");
}
