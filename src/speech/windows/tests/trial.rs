//! The microphone of the test in Settings, against a PC of stand-ins: what it opens and when, what it says to the page, what it refuses and why, and that everything is let go of however it ends.

use super::super::{Event, Missing, Trial, Trouble, Way};
use super::fake::{Fake, tag, wait_until};
use crate::speech::{Ear, Heard};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

/// Everything that the page was told since it last looked.
fn told(heard: &mut UnboundedReceiver<Heard>) -> Vec<Heard> {
    let mut all = Vec::new();
    while let Ok(one) = heard.try_recv() {
        all.push(one);
    }
    all
}

/// Looks until `done` says that what was told is enough, and gives all of it.
fn until(heard: &mut UnboundedReceiver<Heard>, mut done: impl FnMut(&[Heard]) -> bool) -> Vec<Heard> {
    let mut all = Vec::new();
    wait_until("what was waited for is told to the page", || {
        all.extend(told(heard));
        done(&all)
    });
    all
}

fn ended(heard: &[Heard]) -> bool {
    heard.iter().any(|one| matches!(one, Heard::Said(_) | Heard::Failed(_)))
}

#[test]
fn a_talk_in_english_is_told_to_the_page_as_words_and_one_said_and_everything_is_let_go_of() {
    let fake = Fake::english();
    let (sink, mut heard) = unbounded();
    let trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert!(matches!(&fake.opened()[0].1, Way::OnThisPc { recognizer, .. } if recognizer == "MS-1033-80-DESK"), "on this PC, by the recognizer that Windows lists");
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("run the".into()));
    until(&mut heard, |all| all.contains(&Heard::Words("run the".into())));
    fake.phrase("run the tests", 1);
    until(&mut heard, |all| all.contains(&Heard::Words("run the tests".into())));
    fake.when_finished(vec![Event::Ended]);
    trial.stop();
    let rest = until(&mut heard, ended);
    assert_eq!(rest.last(), Some(&Heard::Said("run the tests".into())), "the last word is the words, once");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 1);
}

#[test]
fn a_language_that_this_pc_cannot_take_is_refused_in_words_before_anything_is_opened() {
    let fake = Fake::english();
    let (sink, mut heard) = unbounded();
    let _trial = Trial::open(fake.clone(), "ru-RU", true, sink).expect("the thread of the capture begins");
    let all = until(&mut heard, ended);
    let missing = Missing::OnThisPc { language: tag("ru-RU"), online_could: true };
    assert_eq!(all, vec![Heard::Failed(missing.say())], "exactly what is missing, as the first and last thing the page is told");
    assert!(fake.opened().is_empty(), "no microphone and no recognizer was opened");
    assert_eq!(fake.released(), 0);
}

#[test]
fn the_online_dictation_of_windows_is_never_used_by_a_test_that_was_not_given_a_yes() {
    let fake = Fake::english();
    let (sink, mut heard) = unbounded();
    // The person did not ask to stay on this PC, and Windows lists Russian online and has it switched on: it is the yes that is missing, and a test has none to give.
    let _trial = Trial::open(fake.clone(), "ru-RU", false, sink).expect("the thread of the capture begins");
    let all = until(&mut heard, ended);
    assert_eq!(all, vec![Heard::Failed(Missing::Consent { language: tag("ru-RU") }.say())]);
    assert!(fake.opened().is_empty(), "nothing went anywhere, and nothing was opened for it");
}

#[test]
fn a_microphone_that_windows_refuses_is_told_and_leaves_nothing_open() {
    let fake = Fake::english();
    fake.facts.lock().unwrap().microphone = super::super::Mic::Denied;
    let (sink, mut heard) = unbounded();
    let _trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    let all = until(&mut heard, ended);
    assert_eq!(all, vec![Heard::Failed(Trouble::Denied.say())]);
    assert!(fake.opened().is_empty());
}

#[test]
fn a_microphone_that_goes_in_the_middle_of_the_test_is_told_to_the_page_once_as_the_failure_that_it_is() {
    let fake = Fake::english();
    let (sink, mut heard) = unbounded();
    let _trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("half a".into()));
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    fake.phrase("too late", 1);
    let all = until(&mut heard, ended);
    assert_eq!(all, vec![Heard::Words("half a".into()), Heard::Failed(Trouble::DeviceLost.say())], "the page has no other word for it, and no word after it");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    std::thread::sleep(std::time::Duration::from_millis(60));
    assert!(told(&mut heard).is_empty(), "it is told once");
}

#[test]
fn a_cancel_lets_go_at_once_and_what_the_recognizer_says_after_it_goes_nowhere() {
    let fake = Fake::english();
    let (sink, mut heard) = unbounded();
    let trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    trial.cancel();
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().abort_asked >= 1);
    fake.phrase("too late", 1);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!told(&mut heard).iter().any(|one| matches!(one, Heard::Words(words) if words == "too late")), "nothing of a trial that was cancelled is told");
}

#[test]
fn a_trial_that_is_dropped_closes_the_microphone_it_opened() {
    let fake = Fake::english();
    let (sink, _heard) = unbounded();
    let trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    drop(trial);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_page_that_is_gone_ends_the_capture_and_closes_the_microphone() {
    let fake = Fake::english();
    let (sink, heard) = unbounded();
    let _trial = Trial::open(fake.clone(), "en-US", true, sink).expect("the thread of the capture begins");
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    // Nobody reads any more: the next thing that the recognizer says finds no one to tell.
    drop(heard);
    fake.tell(Event::Listening);
    fake.phrase("said to nobody", 1);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}
