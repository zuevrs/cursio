//! The microphone of a conversation on Windows over a PC of stand-ins: what it holds the microphone of the program for and until when, whom it refuses, what it says of a permission that was taken
//! away in the middle of a capture, and that the person's yes to hearing online reaches the port and goes back with the taking back. No microphone is opened and no recognizer of the system
//! is made.

use super::*;
use crate::speech::windows::tests::fake::{Fake, capture_id, wait_until};
use crate::speech::windows::{Event, Mic, Reading, Trouble, Way};
use crate::speech::{held_by_calls, listening};
use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn input(pc: &Arc<Fake>) -> WindowsInput {
    WindowsInput::over(WindowsMic::with(pc.clone()))
}

thread_local! {
    /// What time it is for the tail of a talk in the tests that name it: the test's own, which goes on only when the test says (`set`).
    static ROOM: Cell<Option<(Instant, u64)>> = const { Cell::new(None) };
}

fn room_clock() -> Instant {
    ROOM.with(|room| {
        let (start, ms) = room.get().unwrap_or_else(|| (Instant::now(), 0));
        room.set(Some((start, ms)));
        start + Duration::from_millis(ms)
    })
}

/// Time in the room goes on to `ms`.
fn set(ms: u64) {
    ROOM.with(|room| {
        let (start, _) = room.get().unwrap_or_else(|| (Instant::now(), 0));
        room.set(Some((start, ms)));
    });
}

/// The tail of a talk, in milliseconds.
fn tail() -> u64 {
    u64::try_from(RELEASE_TAIL.as_millis()).expect("a few milliseconds")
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
    told.iter().any(|event| matches!(event, MicEvent::Access(_) | MicEvent::Lost(..) | MicEvent::Heard(_, Heard::Said(_) | Heard::Failed(_))))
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
    pc.tell(Event::Trouble(Trouble::Network));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Failed(Trouble::Network.say()))), "a recognizer that failed is a failure that another press may mend");
    assert_eq!(mic.holds(), 0);
}

#[test]
fn a_microphone_that_went_from_under_a_capture_is_told_once_as_lost_and_the_microphone_of_the_program_is_let_go_of() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("delete every", 1);
    pc.tell(Event::Trouble(Trouble::DeviceLost));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Lost(id, Trouble::DeviceLost.say())), "{told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, MicEvent::Lost(..))).count(), 1, "once");
    assert_eq!(mic.holds(), 0, "the claim on the microphone goes with the capture, so that dictation and the trial of Settings find it free");
    assert!(!mic.busy());
    assert!(mic.poll().is_empty());
    wait_until("the recognizer is dropped", || pc.released() == 1);
    // The next one is a claim of its own, on whatever input is there now.
    let next = capture_id();
    assert_eq!(mic.open(next, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    mic.cancel(next);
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

// ---- the end of the last word: the microphone of a talk stays open for a moment after it was asked to stop, as the Mac's does ------------------------------

#[test]
fn the_recognizer_is_asked_for_its_last_words_when_the_tail_is_over_and_only_once() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    pc.when_finished(vec![Event::Ended]);
    mic.stop(id);
    set(tail() - 1);
    let early = mic.poll();
    // The recognizer's thread has had time to be asked, if it were going to be.
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(pc.script().finish_asked, 0, "the microphone is still open for the end of the last word");
    assert!(!early.iter().any(|event| matches!(event, MicEvent::Heard(_, Heard::Said(_)))), "{early:?}");
    assert_eq!(mic.holds(), 1);
    set(tail());
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests".into()))), "{told:?}");
    assert_eq!(pc.script().finish_asked, 1, "asked for its last words once the tail was over");
    // Asked to stop again after it has said its last: nothing more is asked of anybody.
    mic.stop(id);
    set(5000);
    let _ = mic.poll();
    assert_eq!(pc.script().finish_asked, 1);
    assert_eq!(mic.holds(), 0);
}

#[test]
fn a_second_stop_does_not_move_the_moment_that_the_first_one_set() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.when_finished(vec![Event::Ended]);
    mic.stop(id);
    set(tail() / 2);
    mic.stop(id);
    set(tail());
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert!(matches!(told.last(), Some(MicEvent::Heard(_, Heard::Said(_)))), "the tail ran from the first stop: {told:?}");
    assert_eq!(pc.script().finish_asked, 1);
}

#[test]
fn a_talk_that_is_cancelled_while_its_microphone_waits_out_the_tail_is_never_asked_for_its_last_words() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.phrase("delete everything", 1);
    mic.stop(id);
    mic.cancel(id);
    assert_eq!(mic.holds(), 0, "it is let go of at once");
    set(1000);
    assert!(mic.poll().is_empty(), "what a recognizer says after its capture was cancelled is nobody's");
    wait_until("the recognizer is dropped", || pc.released() == 1);
    assert_eq!(pc.script().finish_asked, 0, "a talk that was let go of has no last words to give");
    assert!(!mic.busy());
}

#[test]
fn a_talk_that_fails_before_its_tail_is_over_says_why_once_and_is_not_asked_for_its_last_words_after_it() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    mic.stop(id);
    pc.tell(Event::Trouble(Trouble::Network));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Failed(Trouble::Network.say()))), "{told:?}");
    assert_eq!(mic.holds(), 0);
    set(1000);
    assert!(mic.poll().is_empty(), "the tail of a talk that is over asks nobody for anything");
    assert_eq!(pc.script().finish_asked, 0);
}

#[test]
fn a_recognizer_that_ends_by_itself_while_the_tail_of_a_stopped_talk_is_waited_out_is_not_watched_after_its_words() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    mic.stop(id);
    // The recognizer ends by itself before the tail is over: its words are the talk's last, and the microphone of the program is let go of with them.
    pc.tell(Event::Ended);
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests".into()))), "{told:?}");
    assert_eq!(mic.holds(), 0);
    // The stop that waited is passed on with them, and the port lets go of what it watched of the microphone: it is not kept for the rest of its time.
    wait_until("the meter is let go of", || pc.watching() == 0);
    wait_until("the port is free", || {
        assert!(mic.poll().is_empty(), "its words were told, and what ended is no failure");
        !mic.busy()
    });
    set(1000);
    assert!(mic.poll().is_empty(), "the tail of a talk that is over asks nobody for anything");
    assert_eq!(pc.script().finish_asked, 0);
}

#[test]
fn a_microphone_that_goes_before_the_tail_of_a_talk_is_over_is_told_once_as_lost_and_the_recognizer_is_not_asked_for_its_last_words_after_it() {
    set(0);
    let pc = Fake::english();
    let mut mic = input(&pc).with_clock(room_clock);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    mic.stop(id);
    pc.tell(Event::Trouble(Trouble::DeviceLost));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told, vec![MicEvent::Lost(id, Trouble::DeviceLost.say())], "nothing was said, so nothing is kept");
    assert_eq!(mic.holds(), 0);
    set(1000);
    assert!(mic.poll().is_empty(), "the tail of a talk that is over asks nobody for anything");
    assert_eq!(pc.script().finish_asked, 0);
}

#[test]
fn a_microphone_that_goes_after_phrases_were_said_in_full_tells_them_once_before_the_loss_and_the_claim_on_the_microphone_goes_with_it() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    pc.tell(Event::Hypothesis("and comm".into()));
    pc.tell(Event::Trouble(Trouble::DeviceLost));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.len(), 4, "{told:?}");
    assert_eq!(told[2..], [MicEvent::Heard(id, Heard::Said("run the tests".into())), MicEvent::Lost(id, Trouble::DeviceLost.say())], "the words that were said in full, once, and then the loss: {told:?}");
    assert_eq!(mic.holds(), 0, "the claim on the microphone goes with the capture, at the first of the two");
    assert!(!mic.busy());
    assert!(mic.poll().is_empty(), "nothing is told twice, and nothing listens in its place");
    wait_until("the recognizer is dropped", || pc.released() == 1);
    assert_eq!(pc.opened().len(), 1);
    assert_eq!(pc.script().finish_asked, 0);
}

#[test]
fn a_talk_that_goes_on_over_an_input_that_is_gone_is_told_as_the_loss_and_holds_nothing_but_a_press_that_finds_none_is_told_as_that() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    pc.tell(Event::Ended);
    // The recognizer ended by itself, with the key still down.
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(first, Heard::Said("run the tests".into()))), "{told:?}");
    assert_eq!(mic.holds(), 0);
    wait_until("the recognizer is dropped", || pc.released() == 1);

    // The input is gone when the conversation goes on over a recognizer of its own: it is the loss of the talk's microphone, once, and nothing is held for it.
    pc.facts.lock().unwrap().microphone = Mic::NoDevice;
    mic.cancel(first);
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told, vec![MicEvent::Lost(second, Trouble::DeviceLost.say())]);
    assert_eq!(mic.holds(), 0);
    assert!(!mic.busy());
    assert!(mic.poll().is_empty());
    assert_eq!(pc.opened().len(), 1, "nothing was opened on an input that is not there");

    // A press of the key that finds none, with no talk that went on before it, is a PC that has no microphone.
    let press = capture_id();
    assert_eq!(mic.open(press, "en-US", true), Ok(()));
    let told = told_until(&mut mic, "the capture says its last", last_is_told);
    assert_eq!(told, vec![MicEvent::Heard(press, Heard::Failed(Trouble::NoDevice.say()))]);
    assert_eq!(mic.holds(), 0);
}

/// A talk whose recognizer ends by itself with its words said, with the key still down: the capture that has said them, with its claim on the microphone let go of and the port still looking at it.
fn said_by_itself(pc: &Arc<Fake>, mic: &mut WindowsInput) -> CaptureId {
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    wait_until("the recognizer is open", || pc.opened().len() == 1);
    pc.tell(Event::Listening);
    pc.phrase("run the tests", 1);
    pc.tell(Event::Ended);
    let told = told_until(mic, "the capture says its last", last_is_told);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests".into()))), "{told:?}");
    assert_eq!(mic.holds(), 0, "the claim on the microphone goes with the words: nothing listens");
    wait_until("the recognizer is dropped and its meter is kept", || pc.released() == 1 && pc.watching() == 1);
    assert!(mic.busy(), "the talk is not let go of: the port goes on looking at its microphone");
    id
}

#[test]
fn an_input_that_is_lost_after_the_recognizer_ended_by_itself_is_told_once_and_a_press_again_is_a_capture_of_its_own() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = said_by_itself(&pc, &mut mic);
    assert!(mic.poll().is_empty(), "a microphone that is there is nothing to tell");

    // The input goes before the key is let go of: told once, as the loss, with no words and nothing sent; nothing is held, opened or read for it.
    pc.reads(vec![Reading::Lost, Reading::Lost]);
    let told = told_until(&mut mic, "the loss is told", last_is_told);
    assert_eq!(told, vec![MicEvent::Lost(id, Trouble::DeviceLost.say())]);
    assert_eq!(mic.holds(), 0);
    wait_until("the meter is let go of", || pc.watching() == 0);
    assert!(!mic.busy());
    assert!(mic.poll().is_empty(), "it is told once");
    assert_eq!(pc.opened().len(), 1);
    assert_eq!(pc.script().finish_asked, 0);

    // The conversation lets go of it, and the press that follows at another beat is a capture of its own, on the input that is there now, with a claim that its release lets go of.
    mic.cancel(id);
    assert!(mic.poll().is_empty());
    let again = capture_id();
    assert_eq!(mic.open(again, "en-US", true), Ok(()));
    assert_eq!(mic.holds(), 1);
    wait_until("the second recognizer is open", || pc.opened().len() == 2);
    mic.cancel(again);
    assert_eq!(mic.holds(), 0);
    wait_until("the second recognizer is dropped", || pc.released() == 2);
    assert!(!mic.busy());
}

#[test]
fn a_talk_that_ended_by_itself_is_let_go_of_at_the_release_with_its_microphone_still_there_and_nothing_is_looked_at_after_it() {
    let pc = Fake::english();
    let mut mic = input(&pc);
    let id = said_by_itself(&pc, &mut mic);
    mic.cancel(id);
    assert!(!mic.busy(), "it is let go of at once");
    wait_until("the meter is let go of", || pc.watching() == 0);
    let looked = pc.watched();
    pc.reads(vec![Reading::Lost, Reading::Lost]);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(pc.watched(), looked, "what the meter would say now is nobody's");
    assert!(mic.poll().is_empty());
    assert_eq!(mic.holds(), 0);
    assert_eq!(pc.script().readings.len(), 2);
}
