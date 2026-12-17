//! The microphone of a conversation on Windows over a PC of stand-ins: what it holds the microphone of the program for and until when, whom it refuses, what it says of a permission that was taken
//! away in the middle of a capture, and that the person's yes to hearing online reaches the port and goes back with the taking back. No microphone is opened and no recognizer of the system
//! is made.

use super::*;
use crate::speech::windows::tests::fake::{Fake, capture_id, wait_until};
use crate::speech::windows::{Event, Trouble, Way};
use crate::speech::{held_by_calls, listening};
use std::sync::Arc;

fn input(pc: &Arc<Fake>) -> WindowsInput {
    WindowsInput::over(WindowsMic::with(pc.clone()))
}

/// Polls until `done` says that what was told is enough, and returns all of it.
fn told_until(mic: &mut WindowsInput, what: &str, mut done: impl FnMut(&[MicEvent]) -> bool) -> Vec<MicEvent> {
    let mut told = Vec::new();
    wait_until(what, || {
        told.extend(mic.poll());
        done(&told)
    });
    told
}

fn last_is_told(told: &[MicEvent]) -> bool {
    told.iter().any(|event| matches!(event, MicEvent::Access(_) | MicEvent::Heard(_, Heard::Said(_) | Heard::Failed(_))))
}

#[test]
fn a_capture_holds_the_microphone_of_the_program_until_it_has_said_its_last() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    assert!(held_by_calls() >= 1 && listening() >= 1, "what looks before it opens a microphone (dictation, the trial of Settings) finds this one taken");
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    pc.when_finished(vec![Event::Ended]);
    mic.stop(id);
    assert_eq!(mic.holds(), 1, "a capture that was told to stop still has its last words to give");
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests".into()))), "{told:?}");
    assert_eq!(mic.holds(), 0);
    assert!(!mic.busy());
    wait_until("the recognizer is dropped", || pc.released() == 1);
}

#[test]
fn cancelling_lets_go_of_the_microphone_at_once_and_what_comes_after_goes_nowhere() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    mic.cancel(id);
    assert_eq!(mic.holds(), 0);
    pc.tell_for(pc.stamp(), Event::Phrase { text: "delete everything".into(), at: Some(1) });
    wait_until("the recognizer is dropped", || pc.released() == 1);
    assert!(mic.poll().is_empty(), "what a recognizer says after its capture was cancelled is nobody's");
    assert!(!mic.busy());
}

#[test]
fn a_capture_that_fails_lets_go_and_says_why_as_the_recognizer_did() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Trouble(Trouble::DeviceLost));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Failed(Trouble::DeviceLost.say()))), "a microphone that went is a failure that another press may mend");
    assert_eq!(mic.holds(), 0);
}

#[test]
fn a_permission_taken_away_in_the_middle_of_a_capture_is_told_as_that() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    // Windows' Privacy settings now say no, and the recognizer says that it can hear no more.
    *pc.refusal.lock().expect("the refusal") = Some(Trouble::Denied);
    pc.tell(Event::Trouble(Trouble::Denied));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Access(Err(Trouble::Denied.say()))), "{told:?}");
    assert_eq!(mic.holds(), 0, "it is let go of all the same");
}

#[test]
fn a_second_capture_is_not_opened_while_dictation_or_the_trial_has_the_microphone() {
    let pc = Fake::english();
    let mut mic = input(&pc).beside_dictation(|| 1);
    let why = mic.open(capture_id(), "en-US", true).expect_err("a refusal");
    assert!(why.contains("dictation"), "the person is told what has the microphone: {why}");
    assert_eq!(mic.holds(), 0);
    assert!(!mic.busy());
    assert!(pc.opened().is_empty(), "nothing of the PC was touched");
    assert_eq!(pc.reads.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn the_yes_to_hearing_online_reaches_the_port_and_goes_back_with_the_taking_back() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    // A PC with no Russian recognizer of its own: without a yes nothing is heard in Russian off this PC.
    assert_eq!(mic.open(capture_id(), "ru-RU", false), Ok(()));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert!(matches!(told.last(), Some(MicEvent::Heard(_, Heard::Failed(why))) if why.contains("Microsoft")), "{told:?}");
    assert!(pc.opened().is_empty());

    mic.allow_online(true);
    let id = capture_id();
    assert_eq!(mic.open(id, "ru-RU", false), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    assert!(matches!(pc.opened()[0].1, Way::Online { .. }), "heard through Microsoft, as the person said it may be");
    mic.cancel(id);

    mic.allow_online(false);
    assert_eq!(mic.open(capture_id(), "ru-RU", false), Ok(()));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert!(matches!(told.last(), Some(MicEvent::Heard(_, Heard::Failed(_)))), "a yes that was taken back is no yes: {told:?}");
    assert_eq!(pc.opened().len(), 1);
}

#[test]
fn windows_asks_nobody_for_the_microphone_so_no_question_is_ever_waited_for() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    assert_eq!(mic.access(), Access::Ready);
    mic.ask();
    assert!(!mic.busy());
    assert!(mic.poll().is_empty());
}
