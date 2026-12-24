//! The port that the conversation talks to, against a PC of stand-ins: what is opened and when, what is told, and that every handle is let go of on every way that a capture can end.

use super::super::{Consent, Event, Limits, Mic, Missing, Reading, Slow, Stamped, Trouble, Way, WindowsMic};
use super::fake::{Fake, capture_id, pc, tag, wait_until};
use crate::speech::{Access, Heard};
use crate::voice::turns::{CaptureId, MicEvent, Microphone};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn mic_over(fake: &Arc<Fake>) -> WindowsMic {
    WindowsMic::with(fake.clone())
}

fn heard_of(events: Vec<MicEvent>) -> Vec<Heard> {
    events
        .into_iter()
        .filter_map(|event| match event {
            MicEvent::Heard(_, heard) => Some(heard),
            // What these tests read is what was heard: a microphone that went, and the access, are read through `told_until`.
            MicEvent::Access(_) | MicEvent::Lost(..) | MicEvent::Interruption(_) => None,
        })
        .collect()
}

/// Polls until `done` says that what was told is enough, and returns all of it as the port told it: a microphone that went is among it.
fn told_until(mic: &mut WindowsMic, mut done: impl FnMut(&[MicEvent]) -> bool) -> Vec<MicEvent> {
    let mut all = Vec::new();
    wait_until("what was waited for is told", || {
        all.extend(mic.poll());
        done(&all)
    });
    all
}

/// The last that a capture tells: its last words, or that it failed, or that its microphone went.
fn over(told: &[MicEvent]) -> bool {
    told.iter().any(|event| matches!(event, MicEvent::Lost(..) | MicEvent::Heard(_, Heard::Said(_) | Heard::Failed(_))))
}

/// Polls until `done` says that what was heard is enough, and returns all of it.
fn collect(mic: &mut WindowsMic, mut done: impl FnMut(&[Heard]) -> bool) -> Vec<Heard> {
    let mut all = Vec::new();
    wait_until("what was waited for is heard", || {
        all.extend(heard_of(mic.poll()));
        done(&all)
    });
    all
}

fn ended(heard: &[Heard]) -> bool {
    heard.iter().any(|heard| matches!(heard, Heard::Said(_) | Heard::Failed(_)))
}

#[test]
fn access_is_what_the_privacy_settings_of_windows_say_and_asks_nobody() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    assert_eq!(mic.access(), Access::Ready);
    *fake.refusal.lock().unwrap() = Some(Trouble::Denied);
    assert_eq!(mic.access(), Access::Refused(Trouble::Denied.say()));
    mic.ask();
    assert!(!mic.busy(), "windows has no question to put to a desktop app: nothing is waited for");
    assert!(mic.poll().is_empty());
    assert_eq!(fake.reads.load(std::sync::atomic::Ordering::SeqCst), 0, "the access is read from the settings, and the PC is not listed for it");
}

#[test]
fn a_talk_in_english_is_words_and_one_said_and_everything_is_let_go_of() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert!(mic.busy());
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert!(matches!(&fake.opened()[0].1, Way::OnThisPc { recognizer, .. } if recognizer == "MS-1033-80-DESK"));
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("run the".into()));
    collect(&mut mic, |heard| heard.contains(&Heard::Words("run the".into())));
    fake.phrase("run the tests", 1);
    collect(&mut mic, |heard| heard.contains(&Heard::Words("run the tests".into())));
    fake.when_finished(vec![Event::Ended]);
    mic.stop(id);
    let rest = collect(&mut mic, ended);
    assert_eq!(rest.last(), Some(&Heard::Said("run the tests".into())));
    assert!(!mic.busy(), "a capture that said its last is let go");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 1);
}

#[test]
fn nothing_is_opened_for_a_language_that_this_pc_cannot_take_on_this_pc() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    assert_eq!(mic.open(capture_id(), "ru-RU", true), Ok(()));
    let heard = collect(&mut mic, ended);
    let missing = Missing::OnThisPc { language: tag("ru-RU"), online_could: true };
    assert_eq!(heard, vec![Heard::Failed(missing.say())], "it says exactly what is missing");
    assert!(fake.opened().is_empty(), "no microphone and no recognizer was opened for a way that is not there");
    assert_eq!(fake.released(), 0);
    assert!(!mic.busy());
}

#[test]
fn online_dictation_waits_for_a_yes_that_counts_before_any_audio_is_opened_and_a_yes_can_be_taken_back() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let consent = Missing::Consent { language: tag("ru-RU") }.say();
    for yes in [None, Some(Consent::to(Consent::current() + 1))] {
        mic.allow_online(yes);
        assert_eq!(mic.open(capture_id(), "ru-RU", false), Ok(()));
        assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(consent.clone())]);
        assert!(fake.opened().is_empty(), "the yes was missing or was to other words: nothing was opened");
    }
    mic.allow_online(Some(Consent::to(Consent::current())));
    let id = capture_id();
    assert_eq!(mic.open(id, "ru-RU", false), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert_eq!(fake.opened()[0].1, Way::Online { language: tag("ru-RU") });
    mic.cancel(id);
    wait_until("the recognizer is dropped", || fake.released() == 1);
    mic.allow_online(None);
    assert_eq!(mic.open(capture_id(), "ru-RU", false), Ok(()));
    assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(consent)], "a yes that was taken back is no yes");
    assert_eq!(fake.opened().len(), 1);
}

#[test]
fn staying_on_this_pc_is_stricter_than_a_yes() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    mic.allow_online(Some(Consent::to(Consent::current())));
    assert_eq!(mic.open(capture_id(), "ru-RU", true), Ok(()));
    let heard = collect(&mut mic, ended);
    assert_eq!(heard, vec![Heard::Failed(Missing::OnThisPc { language: tag("ru-RU"), online_could: true }.say())]);
    assert!(fake.opened().is_empty());
}

#[test]
fn a_cancel_lets_go_at_once_and_what_the_recognizer_says_after_it_goes_nowhere() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    mic.cancel(id);
    assert!(!mic.busy(), "the port is free of it as soon as it is told");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().abort_asked >= 1);
    fake.phrase("too late", 1);
    assert!(mic.poll().is_empty(), "nothing of a capture that was cancelled is told");
    mic.cancel(id);
}

#[test]
fn a_port_that_is_dropped_closes_what_is_open() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    drop(mic);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_recognizer_that_cannot_be_opened_is_told_with_its_reason_and_leaves_nothing_open() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    for trouble in [Trouble::Busy, Trouble::Denied, Trouble::NoDictation("Recognizer MS-1033-80-DESK".into())] {
        *fake.fail_open.lock().unwrap() = Some(trouble.clone());
        assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
        assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(trouble.say())]);
        assert!(!mic.busy());
    }
    assert_eq!(fake.released(), 0, "nothing was opened, so nothing is held");
}

#[test]
fn a_microphone_lost_in_the_middle_of_a_talk_is_told_once_as_lost_and_closed_and_nothing_follows_it() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("half a".into()));
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    // What the recognizer says after its microphone went, to the end, is nobody's.
    fake.phrase("too late", 1);
    fake.tell(Event::Ended);
    let told = told_until(&mut mic, over);
    assert_eq!(told, vec![MicEvent::Heard(id, Heard::Words("half a".into())), MicEvent::Lost(id, Trouble::DeviceLost.say())], "what was heard comes first, the loss once, and no message");
    assert!(!mic.busy(), "the port is free of it as the loss is told");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().abort_asked >= 1, "the stream of the recognizer is closed with it");
    assert_eq!(fake.script().finish_asked, 0, "a recognizer that has no microphone is not asked for its last words");
    assert!(mic.poll().is_empty(), "it is told once");
    // The window lets go of it as it lets go of any: nothing is open to be let go of twice.
    mic.stop(id);
    mic.cancel(id);
    assert!(mic.poll().is_empty());
    assert_eq!(fake.released(), 1);
}

#[test]
fn an_input_that_the_meter_says_is_gone_is_told_as_lost_once_and_closed_as_one_that_the_recognizer_lost_is() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("half a".into()));
    let mut told = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(id, Heard::Words("half a".into()))));
    // The recognizer has no word of it and listens on to nothing; the meter is the one that knows. Windows says so at two looks: the second is not read.
    fake.reads(vec![Reading::Lost, Reading::Lost]);
    told.extend(told_until(&mut mic, over));
    assert_eq!(told.last(), Some(&MicEvent::Lost(id, Trouble::DeviceLost.say())), "what the meter confirmed is the loss, and it is the last word: {told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, MicEvent::Lost(..))).count(), 1, "once: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, MicEvent::Heard(_, Heard::Said(_) | Heard::Failed(_)))), "no message, and no failure of the recognizer: {told:?}");
    assert!(!mic.busy(), "the port is free of it as the loss is told");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().abort_asked >= 1, "the stream of the recognizer is closed with it");
    assert_eq!(fake.script().finish_asked, 0, "a recognizer that has no microphone is not asked for its last words");
    assert_eq!(fake.script().readings.len(), 1, "the meter of an endpoint that is gone is not read again");
    assert!(mic.poll().is_empty(), "it is told once");
}

#[test]
fn a_meter_that_is_missing_or_cannot_be_read_is_no_loss_and_the_talk_goes_on_to_its_last_words() {
    for (what, there) in [("a default input that has no meter", false), ("a meter that gives no reading", true)] {
        let fake = Fake::english();
        fake.meter_is_there(there);
        let mut mic = mic_over(&fake);
        let id = capture_id();
        assert_eq!(mic.open(id, "en-US", true), Ok(()));
        wait_until("the recognizer is open", || fake.opened().len() == 1);
        fake.tell(Event::Listening);
        fake.phrase("run the tests", 1);
        let mut told = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(id, Heard::Words("run the tests".into()))));
        // The recognizer is looked at again and again, and no look has a level or a word on the microphone to give.
        let looked = fake.script().looks;
        wait_until("the recognizer was looked at again and again", || fake.script().looks >= looked + 15);
        fake.when_finished(vec![Event::Ended]);
        mic.stop(id);
        told.extend(told_until(&mut mic, over));
        assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests".into()))), "{what}: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, MicEvent::Lost(..))), "{what}: a meter that gives nothing is no word that the microphone went: {told:?}");
        assert!(!told.iter().any(|event| matches!(event, MicEvent::Heard(_, Heard::Level(_)))), "{what}: no level was read: {told:?}");
        wait_until("the recognizer is dropped", || fake.released() == 1);
        assert_eq!(fake.script().finish_asked, 1, "{what}");
    }
}

#[test]
fn a_loss_that_the_recognizer_and_the_meter_both_say_in_one_look_is_one_loss_and_nothing_else_is_told() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("delete every", 1);
    let mut told = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(id, Heard::Words("delete every".into()))));
    // The stream and the endpoint are both invalidated, and Windows says it twice, at the same look: the recognizer's own loss first, then the meter's.
    let stamp = fake.stamp();
    {
        let mut script = fake.script();
        script.queue.push(Stamped { capture: stamp, event: Event::Trouble(Trouble::DeviceLost) });
        script.queue.push(Stamped { capture: stamp, event: Event::Phrase { text: "now".into(), at: Some(2) } });
        script.readings.push_back(Reading::Lost);
    }
    told.extend(told_until(&mut mic, over));
    assert_eq!(told.iter().filter(|event| matches!(event, MicEvent::Lost(..))).count(), 1, "one loss, and so one notice for the conversation to word: {told:?}");
    assert_eq!(told.last(), Some(&MicEvent::Lost(id, Trouble::DeviceLost.say())), "{told:?}");
    assert!(!told.contains(&MicEvent::Heard(id, Heard::Words("delete every now".into()))), "what the recognizer says after its microphone went is nobody's: {told:?}");
    // What was said in full is told once, as the last words and just before the loss; nothing else is, and the recognizer did not fail.
    assert_eq!(told[told.len() - 2], MicEvent::Heard(id, Heard::Said("delete every".into())), "{told:?}");
    assert_eq!(told.iter().filter(|event| matches!(event, MicEvent::Heard(_, Heard::Said(_)))).count(), 1, "once: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, MicEvent::Heard(_, Heard::Failed(_)))), "{told:?}");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().readings.is_empty(), "the meter was read at that look, and not after it");
    assert!(mic.poll().is_empty(), "it is told once");
}

#[test]
fn a_talk_that_is_tried_again_after_the_meter_found_its_input_gone_is_heard_on_the_input_that_is_there_and_takes_nothing_of_the_first() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    let stamp = fake.stamp();
    fake.tell(Event::Listening);
    fake.phrase("delete every", 1);
    let _ = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(first, Heard::Words("delete every".into()))));
    fake.reads(vec![Reading::Lost]);
    let told = told_until(&mut mic, over);
    assert_eq!(told.last(), Some(&MicEvent::Lost(first, Trouble::DeviceLost.say())));
    wait_until("the first recognizer is dropped", || fake.released() == 1);

    // The input is still gone when the person tries again: it says so, and opens nothing in its place.
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    let alone = capture_id();
    assert_eq!(mic.open(alone, "en-US", true), Ok(()));
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Heard(alone, Heard::Failed(Trouble::NoDevice.say()))]);
    assert_eq!(fake.opened().len(), 1, "no recognizer was opened on an input that is not there");
    assert!(!mic.busy());

    // Another is the default now. The PC is read again; the meter is that input's own, and what the first recognizer says late, a loss among it, is not heard on it.
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the second recognizer is open", || fake.opened().len() == 2);
    assert_ne!(fake.stamp(), stamp, "no capture is stamped twice");
    fake.tell_for(stamp, Event::Phrase { text: "stale".into(), at: Some(2) });
    fake.tell_for(stamp, Event::Trouble(Trouble::DeviceLost));
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.reads(vec![Reading::Level(0.4)]);
    fake.when_finished(vec![Event::Ended]);
    let heard = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(second, Heard::Words("run the tests".into()))));
    assert!(!heard.iter().any(|event| matches!(event, MicEvent::Lost(..))), "the loss of the first is not the second's: {heard:?}");
    assert!(!heard.iter().any(|event| matches!(event, MicEvent::Heard(_, Heard::Words(text)) if text.contains("stale"))), "nothing of the first is in the second: {heard:?}");
    mic.stop(second);
    let last = told_until(&mut mic, over);
    assert_eq!(last.last(), Some(&MicEvent::Heard(second, Heard::Said("run the tests".into()))), "{last:?}");
    assert!(!last.iter().any(|event| matches!(event, MicEvent::Lost(..))), "{last:?}");
    wait_until("the second recognizer is dropped", || fake.released() == 2);
    assert_eq!(fake.script().finish_asked, 1, "only the talk that was heard to its end was asked for its last words");
}

#[test]
fn the_stop_waits_out_its_tail_and_asks_the_recognizer_for_its_last_words_once_after_it() {
    let fake = Fake::english();
    let tail = Duration::from_millis(300);
    let mut mic = mic_over(&fake).limited(Limits { tail, most_tail: tail, ..Limits::default() });
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.when_finished(vec![Event::Ended]);
    let asked = Instant::now();
    mic.stop(id);
    mic.stop(id);
    let mut told = Vec::new();
    wait_until("the recognizer is asked for its last words", || {
        told.extend(mic.poll());
        fake.script().finish_asked > 0
    });
    assert!(asked.elapsed() >= tail, "the microphone is open for the tail of the talk before the recognizer is asked for its last words");
    wait_until("the talk says its last", || {
        told.extend(mic.poll());
        over(&told)
    });
    assert_eq!(heard_of(told).last(), Some(&Heard::Said("run the tests".into())));
    assert_eq!(fake.script().finish_asked, 1, "a second stop asks nothing more of the recognizer");
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_talk_that_is_cancelled_while_the_microphone_waits_out_its_tail_is_let_go_of_and_never_asked_for_its_last_words() {
    let fake = Fake::english();
    let tail = Duration::from_secs(60);
    let mut mic = mic_over(&fake).limited(Limits { tail, most_tail: tail, ..Limits::default() });
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("never mind", 1);
    mic.stop(id);
    mic.cancel(id);
    assert!(!mic.busy());
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 0);
    assert!(fake.script().abort_asked >= 1);
    assert!(mic.poll().is_empty(), "nothing of a talk that was cancelled is told");
}

#[test]
fn a_microphone_that_goes_as_the_last_words_are_asked_for_is_no_loss_of_what_was_said_in_full() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.phrase("and commit", 2);
    // The person lets go, and the microphone is pulled out as the recognizer is asked for the end of it.
    fake.when_finished(vec![Event::Trouble(Trouble::DeviceLost)]);
    mic.stop(id);
    let told = told_until(&mut mic, over);
    assert_eq!(told.last(), Some(&MicEvent::Heard(id, Heard::Said("run the tests and commit".into()))), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, MicEvent::Lost(..))), "there was nothing to lose: {told:?}");
    assert!(!mic.busy());
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 1);
    assert!(mic.poll().is_empty(), "it is told once");
}

#[test]
fn a_talk_that_is_tried_again_after_its_microphone_went_is_heard_on_the_input_that_is_there_and_takes_nothing_of_the_first() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    mic.allow_online(Some(Consent::to(Consent::current())));
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    let stamp = fake.stamp();
    fake.tell(Event::Listening);
    fake.phrase("delete every", 1);
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    let told = told_until(&mut mic, over);
    assert_eq!(told.last(), Some(&MicEvent::Lost(first, Trouble::DeviceLost.say())));
    wait_until("the first recognizer is dropped", || fake.released() == 1);

    // Nobody has put another microphone in: the next try says so, once, and opens nothing in its place.
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    let alone = capture_id();
    assert_eq!(mic.open(alone, "en-US", true), Ok(()));
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Heard(alone, Heard::Failed(Trouble::NoDevice.say()))]);
    assert_eq!(fake.opened().len(), 1, "no recognizer was opened on a microphone that is not there");
    assert!(!mic.busy());

    // Another one is in: the PC is read again, and the talk is on it, on this PC, and its words are its own.
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the second recognizer is open", || fake.opened().len() == 2);
    assert!(matches!(&fake.opened()[1].1, Way::OnThisPc { .. }), "{:?}", fake.opened()[1].1);
    assert_ne!(fake.stamp(), stamp, "no capture is stamped twice");
    fake.tell_for(stamp, Event::Phrase { text: "stale".into(), at: Some(2) });
    fake.tell_for(stamp, Event::Ended);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.when_finished(vec![Event::Ended]);
    let heard = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(second, Heard::Words("run the tests".into()))));
    assert_eq!(heard, vec![MicEvent::Heard(second, Heard::Words("run the tests".into()))], "nothing of the first is in the second: {heard:?}");
    mic.stop(second);
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Heard(second, Heard::Said("run the tests".into()))]);
    wait_until("the second recognizer is dropped", || fake.released() == 2);
    assert_eq!(fake.script().finish_asked, 1, "only the talk that was heard to its end was asked for its last words");
}

#[test]
fn a_talk_that_is_tried_again_after_its_microphone_went_stays_on_this_pc_where_the_person_asked_for_it() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    mic.allow_online(Some(Consent::to(Consent::current())));
    // The first talk was heard by online dictation, as the person allowed.
    let first = capture_id();
    assert_eq!(mic.open(first, "ru-RU", false), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    assert_eq!(fake.opened()[0].1, Way::Online { language: tag("ru-RU") });
    fake.tell(Event::Listening);
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Lost(first, Trouble::DeviceLost.say())]);
    wait_until("the first recognizer is dropped", || fake.released() == 1);
    // The next try is to stay on this PC, whatever yes there was: it says what is missing here, and nothing goes online.
    let second = capture_id();
    assert_eq!(mic.open(second, "ru-RU", true), Ok(()));
    let missing = Missing::OnThisPc { language: tag("ru-RU"), online_could: true };
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Heard(second, Heard::Failed(missing.say()))]);
    assert_eq!(fake.opened().len(), 1, "nothing was opened for it");
}

#[test]
fn what_the_first_capture_says_late_never_reaches_the_next() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    let stamp = fake.stamp();
    fake.phrase("first", 1);
    fake.when_finished(vec![Event::Ended]);
    mic.stop(first);
    assert_eq!(collect(&mut mic, ended).last(), Some(&Heard::Said("first".into())));
    wait_until("the first recognizer is dropped", || fake.released() == 1);

    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the second recognizer is open", || fake.opened().len() == 2);
    assert_ne!(fake.stamp(), stamp, "no capture is stamped twice");
    fake.tell_for(stamp, Event::Phrase { text: "stale".into(), at: Some(2) });
    fake.tell_for(stamp, Event::Ended);
    fake.tell(Event::Listening);
    fake.phrase("second", 1);
    let heard = collect(&mut mic, |heard| heard.contains(&Heard::Words("second".into())));
    assert_eq!(heard, vec![Heard::Words("second".into())], "the stale words of the first are not in the second: {heard:?}");
    fake.when_finished(vec![Event::Ended]);
    mic.stop(second);
    assert_eq!(collect(&mut mic, ended), vec![Heard::Said("second".into())]);
}

#[test]
fn the_pc_is_read_for_each_capture_so_a_device_that_comes_or_goes_is_seen() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
    assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(Trouble::NoDevice.say())]);
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert_eq!(fake.reads.load(std::sync::atomic::Ordering::SeqCst), 2);
    mic.cancel(id);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_capture_that_never_listens_is_ended_and_closed() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake).limited(Limits { start: Duration::from_millis(40), ..Limits::default() });
    assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
    assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(Trouble::Slow(Slow::Start).say())]);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_talk_that_nobody_ends_is_ended_by_its_own_limit_and_closed() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake).limited(Limits { whole: Duration::from_millis(60), ..Limits::default() });
    assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    assert_eq!(collect(&mut mic, ended), vec![Heard::Failed(Trouble::Slow(Slow::Whole).say())]);
    wait_until("the recognizer is dropped", || fake.released() == 1);
}

#[test]
fn a_recognizer_that_never_gives_its_last_words_is_a_failure_and_not_words_that_were_not_said() {
    let fake = Fake::english();
    // No tail: the recognizer is asked at the ask, and has what is left of the time to answer.
    let mut mic = mic_over(&fake).limited(Limits { finish: Duration::from_millis(60), tail: Duration::ZERO, most_tail: Duration::ZERO, ..Limits::default() });
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("kept", 1);
    mic.stop(id);
    let heard = collect(&mut mic, ended);
    assert_eq!(heard.last(), Some(&Heard::Failed(Trouble::Slow(Slow::Finish).say())), "{heard:?}");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 1, "it was asked, and did not answer");
}

#[test]
fn a_tail_that_leaves_no_time_to_finish_is_the_slow_failure_that_says_so_and_the_recognizer_is_not_asked_after_it() {
    let fake = Fake::english();
    // A tail that is longer than the time to finish: the time to finish runs out first, as it is counted from the ask.
    let mut mic = mic_over(&fake).limited(Limits { finish: Duration::from_millis(60), tail: Duration::from_secs(60), most_tail: Duration::from_secs(60), ..Limits::default() });
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("kept", 1);
    mic.stop(id);
    let heard = collect(&mut mic, ended);
    assert_eq!(heard.last(), Some(&Heard::Failed(Trouble::Slow(Slow::Finish).say())), "{heard:?}");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 0, "the recognizer was never asked: the time ran out in the tail");
}

#[test]
fn a_stop_that_comes_at_once_is_not_lost_and_a_second_open_of_one_capture_is_refused() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    fake.when_finished(vec![Event::Ended]);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    assert!(mic.open(id, "en-US", true).is_err(), "one capture is opened once");
    mic.stop(id);
    assert_eq!(collect(&mut mic, ended), vec![Heard::Said(String::new())]);
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 1, "the recognizer was asked for its last words once");
}

#[test]
fn readiness_says_before_anyone_speaks_what_a_capture_would_take_or_what_is_missing_and_opens_nothing() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    assert_eq!(mic.facts(), pc(), "what the PC can do is read as it is");
    let english = Way::OnThisPc { recognizer: "MS-1033-80-DESK".into(), name: "Recognizer MS-1033-80-DESK".into(), language: tag("en-US") };
    assert_eq!(mic.readiness("en-US", true), Ok(english.clone()));
    assert_eq!(mic.readiness("en-US", false), Ok(english), "no yes is needed where this PC has the language");
    let on_this_pc = Missing::OnThisPc { language: tag("ru-RU"), online_could: true };
    assert_eq!(mic.readiness("ru-RU", true), Err(on_this_pc.clone()));
    assert_eq!(mic.readiness("ru-RU", false), Err(Missing::Consent { language: tag("ru-RU") }));
    mic.allow_online(Some(Consent::to(Consent::current())));
    assert_eq!(mic.readiness("ru-RU", false), Ok(Way::Online { language: tag("ru-RU") }));
    assert_eq!(mic.readiness("ru-RU", true), Err(on_this_pc), "staying on this PC is stricter than a yes");
    assert!(fake.opened().is_empty(), "nothing is opened to tell what would be");
    assert_eq!(fake.released(), 0);
}

#[test]
fn a_port_that_has_nothing_open_says_nothing() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    mic.stop(id);
    mic.cancel(id);
    assert!(mic.poll().is_empty());
    assert!(!mic.busy());
}

#[test]
fn a_microphone_lost_after_phrases_were_said_in_full_tells_them_once_before_the_loss_and_nothing_that_was_in_progress() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.tell(Event::Hypothesis("and comm".into()));
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    // What the recognizer says after its microphone went, to the end, is nobody's.
    fake.phrase("too late", 2);
    fake.tell(Event::Ended);
    let told = told_until(&mut mic, over);
    assert_eq!(
        told,
        vec![
            MicEvent::Heard(id, Heard::Words("run the tests".into())),
            MicEvent::Heard(id, Heard::Words("run the tests and comm".into())),
            MicEvent::Heard(id, Heard::Said("run the tests".into())),
            MicEvent::Lost(id, Trouble::DeviceLost.say()),
        ],
        "what was said in full is told once, as the last words and before the loss, and what was in progress is in none of it"
    );
    assert!(!mic.busy(), "the port is free of it as the loss is told");
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(fake.script().abort_asked >= 1, "the stream of the recognizer is closed with it");
    assert_eq!(fake.script().finish_asked, 0, "a recognizer that has no microphone is not asked for its last words");
    assert_eq!(fake.opened().len(), 1, "nothing is opened in its place: the next press, or the resume of a call, does that");
    assert!(mic.poll().is_empty(), "it is told once");
    // The conversation lets go of the capture as it lets go of any, and nothing is opened or told by it.
    mic.cancel(id);
    assert!(mic.poll().is_empty());
    assert_eq!(fake.opened().len(), 1);
}

#[test]
fn an_input_that_the_meter_says_is_gone_after_phrases_were_said_in_full_tells_them_once_before_the_loss() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.tell(Event::Hypothesis("and comm".into()));
    let mut told = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(id, Heard::Words("run the tests and comm".into()))));
    // The recognizer has no word of it; the meter is the one that knows.
    fake.reads(vec![Reading::Lost, Reading::Lost]);
    told.extend(told_until(&mut mic, over));
    assert_eq!(
        told,
        vec![
            MicEvent::Heard(id, Heard::Words("run the tests".into())),
            MicEvent::Heard(id, Heard::Words("run the tests and comm".into())),
            MicEvent::Heard(id, Heard::Said("run the tests".into())),
            MicEvent::Lost(id, Trouble::DeviceLost.say()),
        ],
        "the same words and the same loss as one that the recognizer told"
    );
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!(fake.script().finish_asked, 0);
    assert_eq!(fake.opened().len(), 1);
    assert!(mic.poll().is_empty(), "it is told once");
}

#[test]
fn a_talk_that_goes_on_after_its_last_words_over_an_input_that_is_gone_is_told_as_the_loss_that_it_is_and_never_as_a_pc_that_had_none() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.tell(Event::Ended);
    // The recognizer ended by itself, with the key still down: it said its last words, once.
    let told = told_until(&mut mic, over);
    assert_eq!(told, vec![MicEvent::Heard(first, Heard::Words("run the tests".into())), MicEvent::Heard(first, Heard::Said("run the tests".into()))]);
    wait_until("the first recognizer is dropped", || fake.released() == 1);

    // The input goes before the key is let go. The conversation lets go of the capture that ended and opens the next at once, over the same talk: it finds nothing to listen to.
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    mic.cancel(first);
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    let told = told_until(&mut mic, over);
    assert_eq!(told, vec![MicEvent::Lost(second, Trouble::DeviceLost.say())], "it is the microphone that went from under the talk, and no PC that never had one");
    assert_eq!(fake.opened().len(), 1, "nothing was opened on an input that is not there, and nothing in its place");
    assert!(!mic.busy());
    assert!(mic.poll().is_empty(), "it is told once");

    // The same where the input is there for the PC's facts and goes as the recognizer is opened on it.
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    *fake.fail_open.lock().unwrap() = Some(Trouble::NoDevice);
    mic.cancel(second);
    let third = capture_id();
    assert_eq!(mic.open(third, "en-US", true), Ok(()));
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Lost(third, Trouble::DeviceLost.say())]);
    assert_eq!(fake.opened().len(), 1);
    assert!(mic.poll().is_empty());
}

#[test]
fn a_press_that_finds_no_microphone_is_told_as_a_pc_that_has_none_unless_it_goes_on_over_a_talk_that_ended_at_that_beat() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    // A talk that ends by itself, with its last words said once: the recognizer is dropped, and its number is what the conversation lets go of.
    let said_by_itself = |mic: &mut WindowsMic| {
        let id = capture_id();
        let opened = fake.opened().len();
        assert_eq!(mic.open(id, "en-US", true), Ok(()));
        wait_until("the recognizer is open", || fake.opened().len() == opened + 1);
        fake.tell(Event::Listening);
        fake.phrase("run the tests", 1);
        fake.tell(Event::Ended);
        assert!(told_until(mic, over).contains(&MicEvent::Heard(id, Heard::Said("run the tests".into()))));
        wait_until("the recognizer is dropped", || fake.released() == opened + 1);
        id
    };
    let finds_no_microphone = |mic: &mut WindowsMic, what: &str| {
        let id = capture_id();
        assert_eq!(mic.open(id, "en-US", true), Ok(()), "{what}");
        assert_eq!(told_until(mic, over), vec![MicEvent::Heard(id, Heard::Failed(Trouble::NoDevice.say()))], "{what}");
    };

    // A talk that ended by itself and was let go of at one beat, and a press at another: the press is a fresh one.
    let first = said_by_itself(&mut mic);
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    mic.cancel(first);
    assert!(mic.poll().is_empty());
    finds_no_microphone(&mut mic, "a beat went by: it is no going on");

    // A press over a talk that the conversation has not let go of is a fresh one too.
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    said_by_itself(&mut mic);
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    finds_no_microphone(&mut mic, "no cancel came before it");

    // A talk that was asked to end said its last words as the person asked: what comes after it is a press.
    fake.facts.lock().unwrap().microphone = Mic::Ready;
    let asked = capture_id();
    assert_eq!(mic.open(asked, "en-US", true), Ok(()));
    wait_until("the third recognizer is open", || fake.opened().len() == 3);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.when_finished(vec![Event::Ended]);
    mic.stop(asked);
    assert!(told_until(&mut mic, over).contains(&MicEvent::Heard(asked, Heard::Said("run the tests".into()))));
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    finds_no_microphone(&mut mic, "a talk that was asked to end is not one that goes on");

    // And a PC that never had one says the same to the first press of all.
    let fresh = Fake::english();
    fresh.facts.lock().unwrap().microphone = Mic::NoDevice;
    finds_no_microphone(&mut mic_over(&fresh), "a first press");
}

#[test]
fn a_talk_that_goes_on_after_its_last_words_over_an_input_that_is_there_is_heard_on_it_and_takes_nothing_of_the_first() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    wait_until("the first recognizer is open", || fake.opened().len() == 1);
    let stamp = fake.stamp();
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.tell(Event::Ended);
    assert!(told_until(&mut mic, over).contains(&MicEvent::Heard(first, Heard::Said("run the tests".into()))));
    wait_until("the first recognizer is dropped", || fake.released() == 1);

    // The input changed with the key still down, and there is one: the talk goes on over it, and the words that were said are the conversation's, not told again by what comes after.
    mic.cancel(first);
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the second recognizer is open", || fake.opened().len() == 2);
    assert_ne!(fake.stamp(), stamp);
    fake.tell_for(stamp, Event::Phrase { text: "stale".into(), at: Some(2) });
    fake.tell_for(stamp, Event::Ended);
    fake.tell(Event::Listening);
    fake.phrase("and commit", 1);
    let heard = told_until(&mut mic, |told| told.contains(&MicEvent::Heard(second, Heard::Words("and commit".into()))));
    assert_eq!(heard, vec![MicEvent::Heard(second, Heard::Words("and commit".into()))], "nothing of the first is in the second: {heard:?}");
    fake.when_finished(vec![Event::Ended]);
    mic.stop(second);
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Heard(second, Heard::Said("and commit".into()))]);
}

/// A talk whose recognizer ends by itself with `words` said and nothing asked of it, as one that is under a second old does with the key still down: its capture and the stamp of its recognizer, once
/// the words were told and the recognizer was let go of, with its meter kept.
fn said_by_itself(fake: &Arc<Fake>, mic: &mut WindowsMic, words: &str) -> (CaptureId, u64) {
    let id = capture_id();
    let opened = fake.opened().len();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == opened + 1);
    let stamp = fake.stamp();
    fake.tell(Event::Listening);
    fake.phrase(words, 1);
    fake.tell(Event::Ended);
    let told = told_until(mic, over);
    assert_eq!(told, vec![MicEvent::Heard(id, Heard::Words(words.into())), MicEvent::Heard(id, Heard::Said(words.into()))], "its words are told once, as its last");
    wait_until("the recognizer is dropped and its meter is kept", || fake.released() == opened + 1 && fake.watching() == 1);
    (id, stamp)
}

#[test]
fn an_input_that_goes_after_the_recognizer_ended_by_itself_and_before_the_key_is_let_go_is_told_once_after_the_words_and_nothing_is_sent_by_it() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let (id, _) = said_by_itself(&fake, &mut mic, "run the tests");
    // Its input was closed with its recognizer, at once and once, and nothing was asked of it; the meter is what goes on, and the PC was read for the capture only.
    assert_eq!(fake.script().abort_asked, 1);
    assert_eq!(fake.script().finish_asked, 0);
    assert_eq!(fake.reads.load(Ordering::SeqCst), 1);
    assert!(mic.busy(), "the conversation has not let go of the talk: the port goes on looking at it");

    // Levels, and a meter that cannot be read, are no loss, and nothing is told of a microphone that is there.
    fake.reads(vec![Reading::Level(0.3), Reading::Unread, Reading::Level(0.0)]);
    wait_until("the meter was looked at", || fake.script().readings.is_empty());
    assert!(mic.poll().is_empty());
    assert!(mic.busy());

    // The input goes before the key is let go of. Windows says so at two looks, and the second is not read. It is told once, as the loss that it is and with no words: they were told as the last.
    fake.reads(vec![Reading::Lost, Reading::Lost]);
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Lost(id, Trouble::DeviceLost.say())]);
    wait_until("the meter is let go of", || fake.watching() == 0);
    assert!(!mic.busy(), "the port is free of it as the loss is told");
    assert_eq!(fake.script().readings.len(), 1, "the meter of an endpoint that is gone is not read again");
    assert!(mic.poll().is_empty(), "it is told once");
    // Nothing was opened or read for it, and the conversation lets go of it as of any.
    assert_eq!(fake.opened().len(), 1);
    assert_eq!(fake.reads.load(Ordering::SeqCst), 1);
    mic.cancel(id);
    assert!(mic.poll().is_empty());
    assert_eq!((fake.released(), fake.script().abort_asked), (1, 1));
}

#[test]
fn an_input_that_goes_in_the_look_where_the_recognizer_ended_by_itself_is_told_with_its_words_once_and_there_is_nothing_left_to_watch() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    let stamp = fake.stamp();
    fake.tell(Event::Listening);
    // What the recognizer ended with and what its meter says of the input are taken at one look, as when an input is unplugged: the end, and the loss after it.
    {
        let mut script = fake.script();
        script.queue.push(Stamped { capture: stamp, event: Event::Phrase { text: "run the tests".into(), at: Some(1) } });
        script.queue.push(Stamped { capture: stamp, event: Event::Ended });
        script.readings.push_back(Reading::Lost);
    }
    // The words, once, as the last of the talk, and then the loss, once: the loss is not let go of with the end.
    let told = told_until(&mut mic, |told| told.iter().any(|event| matches!(event, MicEvent::Lost(..))));
    let words = Heard::Words("run the tests".into());
    let said = Heard::Said("run the tests".into());
    assert_eq!(told, vec![MicEvent::Heard(id, words), MicEvent::Heard(id, said), MicEvent::Lost(id, Trouble::DeviceLost.say())]);
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert_eq!((fake.watching(), fake.watched()), (0, 0), "the meter said that the input is gone: there is none to keep");
    assert!(!mic.busy());
    assert!(mic.poll().is_empty(), "it is told once");
    assert_eq!(fake.script().abort_asked, 1);
    assert_eq!(fake.script().finish_asked, 0);
    mic.cancel(id);
    assert!(mic.poll().is_empty());
}

#[test]
fn a_talk_that_is_tried_again_after_its_watched_input_was_lost_is_heard_on_the_input_that_is_there_and_takes_nothing_of_the_first() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let (first, stamp) = said_by_itself(&fake, &mut mic, "run the tests");
    fake.reads(vec![Reading::Lost]);
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Lost(first, Trouble::DeviceLost.say())]);
    wait_until("the meter is let go of", || fake.watching() == 0);

    // The conversation lets go of the capture whose microphone went. The key is pressed again at another beat: a press, on the input that is there now.
    mic.cancel(first);
    assert!(mic.poll().is_empty());
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the second recognizer is open", || fake.opened().len() == 2);
    assert_ne!(fake.stamp(), stamp);
    // What the recognizer of the first says late is nobody's.
    fake.tell_for(stamp, Event::Phrase { text: "stale".into(), at: Some(2) });
    fake.tell_for(stamp, Event::Trouble(Trouble::DeviceLost));
    fake.tell(Event::Listening);
    fake.phrase("and commit", 1);
    fake.when_finished(vec![Event::Ended]);
    mic.stop(second);
    let told = told_until(&mut mic, over);
    assert_eq!(told, vec![MicEvent::Heard(second, Heard::Words("and commit".into())), MicEvent::Heard(second, Heard::Said("and commit".into()))], "nothing of the first is in it: {told:?}");
    assert!(!mic.busy());
    assert_eq!(fake.watching(), 0, "a talk that was asked to end is not watched");
}

#[test]
fn a_watched_talk_that_the_conversation_lets_go_of_is_not_looked_at_again_and_tells_nothing() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let (id, _) = said_by_itself(&fake, &mut mic, "run the tests");
    mic.cancel(id);
    assert!(!mic.busy(), "it is let go of at once");
    wait_until("the meter is let go of", || fake.watching() == 0);
    // What the meter would say now is nobody's: nothing looks at it.
    let looked = fake.watched();
    fake.reads(vec![Reading::Lost, Reading::Lost]);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(fake.watched(), looked);
    assert_eq!(fake.script().readings.len(), 2);
    assert!(mic.poll().is_empty());
    assert_eq!((fake.released(), fake.script().abort_asked), (1, 1), "its input was closed once, at the hand-over, and is not closed again");
}

#[test]
fn a_watched_talk_that_is_asked_to_stop_ends_its_watch_and_its_recognizer_is_not_asked_for_anything() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    let (id, _) = said_by_itself(&fake, &mut mic, "run the tests");
    mic.stop(id);
    wait_until("the meter is let go of", || fake.watching() == 0);
    wait_until("the port is free", || {
        assert!(mic.poll().is_empty(), "its words were told, and what ended is no failure");
        !mic.busy()
    });
    assert_eq!(fake.script().finish_asked, 0);
}

#[test]
fn a_watched_talk_that_nobody_lets_go_of_ends_with_its_whole_time_and_tells_nothing() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake).limited(Limits { whole: Duration::from_millis(1500), ..Limits::default() });
    let (id, _) = said_by_itself(&fake, &mut mic, "run the tests");
    wait_until("the watch is over", || {
        assert!(mic.poll().is_empty(), "its time is out and its words were told: it is no failure and no loss");
        !mic.busy()
    });
    assert_eq!(fake.watching(), 0);
    // The conversation lets go of it later as of any one that ended: where it goes on over a new one at that beat, that one finds the microphone gone as the loss that it is.
    fake.facts.lock().unwrap().microphone = Mic::NoDevice;
    mic.cancel(id);
    let next = capture_id();
    assert_eq!(mic.open(next, "en-US", true), Ok(()));
    assert_eq!(told_until(&mut mic, over), vec![MicEvent::Lost(next, Trouble::DeviceLost.say())]);
}

#[test]
fn a_port_that_is_dropped_while_it_watches_a_talk_ends_the_watch() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    said_by_itself(&fake, &mut mic, "run the tests");
    drop(mic);
    wait_until("the meter is let go of", || fake.watching() == 0);
    assert_eq!(fake.released(), 1);
}

#[test]
fn a_talk_that_ended_by_itself_on_an_input_with_no_meter_is_over_with_its_words_and_nothing_is_kept() {
    let fake = Fake::english();
    fake.meter_is_there(false);
    let mut mic = mic_over(&fake);
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("run the tests", 1);
    fake.tell(Event::Ended);
    let told = told_until(&mut mic, over);
    assert_eq!(told, vec![MicEvent::Heard(id, Heard::Words("run the tests".into())), MicEvent::Heard(id, Heard::Said("run the tests".into()))]);
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(!mic.busy(), "there is nothing to look at: the talk is over with its words");
    assert_eq!(fake.watching(), 0);
    assert!(mic.poll().is_empty());
}
