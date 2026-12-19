//! The port that the conversation talks to, against a PC of stand-ins: what is opened and when, what is told, and that every handle is let go of on every way that a capture can end.

use super::super::{Consent, Event, Limits, Mic, Missing, Slow, Trouble, Way, WindowsMic};
use super::fake::{Fake, capture_id, pc, tag, wait_until};
use crate::speech::{Access, Heard};
use crate::voice::turns::{MicEvent, Microphone};
use std::sync::Arc;
use std::time::Duration;

fn mic_over(fake: &Arc<Fake>) -> WindowsMic {
    WindowsMic::with(fake.clone())
}

fn heard_of(events: Vec<MicEvent>) -> Vec<Heard> {
    events
        .into_iter()
        .filter_map(|event| match event {
            MicEvent::Heard(_, heard) => Some(heard),
            // The port of Windows tells a microphone that went as a failure (`Trouble::DeviceLost`), and never as this.
            MicEvent::Access(_) | MicEvent::Lost(..) => None,
        })
        .collect()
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
fn a_microphone_lost_in_the_middle_of_a_talk_is_told_and_closed() {
    let fake = Fake::english();
    let mut mic = mic_over(&fake);
    assert_eq!(mic.open(capture_id(), "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.tell(Event::Hypothesis("half a".into()));
    fake.tell(Event::Trouble(Trouble::DeviceLost));
    let heard = collect(&mut mic, ended);
    assert_eq!(heard.last(), Some(&Heard::Failed(Trouble::DeviceLost.say())));
    wait_until("the recognizer is dropped", || fake.released() == 1);
    assert!(!mic.busy());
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
    let mut mic = mic_over(&fake).limited(Limits { finish: Duration::from_millis(60), ..Limits::default() });
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    fake.tell(Event::Listening);
    fake.phrase("kept", 1);
    mic.stop(id);
    let heard = collect(&mut mic, ended);
    assert_eq!(heard.last(), Some(&Heard::Failed(Trouble::Slow(Slow::Finish).say())), "{heard:?}");
    wait_until("the recognizer is dropped", || fake.released() == 1);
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
