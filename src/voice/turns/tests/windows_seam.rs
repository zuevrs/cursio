//! The seam between what a Thread reads of a PC before a call (`ready_from`, from what the PC lists) and what the microphone of the call then does over the same PC (`WindowsInput`): the place that
//! the strip names is the place that the capture gets, and where the strip names what is missing no recognizer is opened and the capture says the same, so that a PC with no dictation of its own
//! for the language, or one that refuses the microphone, is never heard by another way. No microphone is opened and no recognizer of the system is made.

use super::super::{Fix, MicEvent, Microphone, Place, WindowsInput, ready_from};
use crate::speech::windows::tests::fake::{Fake, capture_id, pc, recognizer, wait_until};
use crate::speech::windows::{Facts, Mic, Takes, Trouble, Way, WindowsMic};
use crate::speech::{Access, Heard};
use std::sync::Arc;

/// A PC of stand-ins that says `facts` and, where its microphone is refused, refuses it as the Privacy settings of a real one do.
fn world(facts: Facts) -> Arc<Fake> {
    let refused = matches!(facts.microphone, Mic::Denied).then_some(Trouble::Denied);
    let fake = Fake::new(facts);
    *fake.refusal.lock().expect("the refusal") = refused;
    fake
}

fn input(fake: &Arc<Fake>) -> WindowsInput {
    WindowsInput::over(WindowsMic::with(fake.clone()))
}

/// What the capture says until `enough` of it is told.
fn told_until(mic: &mut WindowsInput, what: &str, mut enough: impl FnMut(&[MicEvent]) -> bool) -> Vec<MicEvent> {
    let mut told = Vec::new();
    wait_until(what, || {
        told.extend(mic.poll());
        enough(&told)
    });
    told
}

/// The words of the failure that a capture told, however it was told (a permission that Windows does not give is told as that).
fn failure(told: &[MicEvent]) -> Option<String> {
    told.iter().find_map(|event| match event {
        MicEvent::Heard(_, Heard::Failed(why)) | MicEvent::Access(Err(why)) => Some(why.clone()),
        _ => None,
    })
}

fn worlds() -> Vec<(&'static str, Facts)> {
    let mut russian = pc();
    russian.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    let mut none = pc();
    none.offline.clear();
    let mut switched_off = pc();
    switched_off.online.switched_on = Some(false);
    let mut nothing = pc();
    nothing.offline.clear();
    nothing.online.languages.clear();
    nothing.online.switched_on = None;
    let mut refused = pc();
    refused.microphone = Mic::Denied;
    let mut no_input = pc();
    no_input.microphone = Mic::NoDevice;
    vec![
        ("an English PC", pc()),
        ("a PC with Russian", russian),
        ("a PC with no recognizer of its own", none),
        ("a PC whose online dictation is switched off", switched_off),
        ("a PC with no dictation at all", nothing),
        ("a microphone that Windows refuses", refused),
        ("a PC with no input", no_input),
    ]
}

#[test]
fn the_place_that_a_thread_reads_is_the_place_that_the_capture_gets_and_a_lack_opens_nothing() {
    for (what, facts) in worlds() {
        for language in ["", "en-US", "ru-RU", "de-DE"] {
            for on_device in [true, false] {
                for online in [false, true] {
                    let how = format!("{what}, language {language:?}, on this PC {on_device}, said yes to online {online}");
                    let read = ready_from(&facts, language, on_device, online);
                    let fake = world(facts.clone());
                    let mut mic = input(&fake);
                    mic.allow_online(online);
                    let id = capture_id();
                    assert_eq!(mic.open(id, language, on_device), Ok(()), "{how}: the press itself is never refused, what comes of it is told");
                    match read {
                        Ok(ready) => {
                            wait_until("the recognizer is open", || fake.opened().len() == 1);
                            let way = fake.opened()[0].1.clone();
                            match (&ready.place, &way) {
                                (Place::OnThisPc, Way::OnThisPc { language, .. }) | (Place::Microsoft, Way::Online { language }) => {
                                    assert_eq!(language.to_string(), ready.language, "{how}");
                                }
                                _ => panic!("{how}: the strip said {ready:?} and the capture was opened by {way:?}"),
                            }
                            mic.cancel(id);
                            wait_until("the recognizer is dropped", || fake.released() == 1);
                        }
                        Err(lack) => {
                            let told = told_until(&mut mic, "the capture says why it cannot", |told| failure(told).is_some());
                            let words = failure(&told).expect("told");
                            assert!(lack.words.starts_with(&words), "{how}: the strip said {:?} and the capture {words:?}", lack.words);
                            assert!(fake.opened().is_empty(), "{how}: the strip said what is missing and a recognizer was opened");
                            assert_eq!(mic.holds(), 0, "{how}: the microphone of the program was held for nothing");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_microphone_that_windows_refuses_is_said_before_anyone_speaks_and_is_never_opened() {
    let mut facts = pc();
    facts.microphone = Mic::Denied;
    let lack = ready_from(&facts, "en-US", true, false).expect_err("refused");
    assert_eq!(lack.fix, Fix::Microphone, "the Thread says it with the page of the Privacy settings");
    let fake = world(facts);
    let mut mic = input(&fake);
    assert_eq!(mic.access(), Access::Refused(Trouble::Denied.say()), "and what the engine looks at before it opens one says it too");
    mic.ask();
    assert_eq!(mic.access(), Access::Refused(Trouble::Denied.say()), "Windows asks nobody, so nothing was asked and nothing changed");
    // A press that comes without that look (a strip that was not brought up to date) opens nothing either, and says it the same way.
    let id = capture_id();
    assert_eq!(mic.open(id, "en-US", true), Ok(()));
    let told = told_until(&mut mic, "the capture says why it cannot", |told| failure(told).is_some());
    assert_eq!(failure(&told), Some(Trouble::Denied.say()));
    assert!(fake.opened().is_empty());
    assert_eq!(mic.holds(), 0);
}

#[test]
fn a_pc_with_no_dictation_of_its_own_for_the_language_is_not_heard_by_another_way() {
    // Russian on an English PC that is asked to stay on this PC: the Thread says what is missing, and that Cursio's own settings are where to change it.
    let lack = ready_from(&pc(), "ru-RU", true, false).expect_err("no Russian on this PC");
    assert_eq!(lack.fix, Fix::OwnSettings);
    for online in [false, true] {
        let fake = world(pc());
        let mut mic = input(&fake);
        mic.allow_online(online);
        let id = capture_id();
        assert_eq!(mic.open(id, "ru-RU", true), Ok(()));
        let told = told_until(&mut mic, "the capture says why it cannot", |told| failure(told).is_some());
        assert!(lack.words.starts_with(&failure(&told).expect("told")), "yes to online {online}: {told:?}");
        assert!(fake.opened().is_empty(), "yes to online {online}: staying on this PC is stricter than a yes, and nothing was opened by another way");
    }
}

#[test]
fn a_refusal_is_let_go_of_and_the_next_press_in_the_same_place_hears_once_the_pc_is_mended() {
    let mut refused = pc();
    refused.microphone = Mic::Denied;
    let fake = world(refused);
    let mut mic = input(&fake);
    let first = capture_id();
    assert_eq!(mic.open(first, "en-US", true), Ok(()));
    let _ = told_until(&mut mic, "the capture says why it cannot", |told| failure(told).is_some());
    assert_eq!(mic.holds(), 0, "a refused capture does not keep the microphone of the program");
    // The person allows the microphone in the Privacy settings of Windows and comes back to the same call.
    *fake.facts.lock().expect("the facts") = pc();
    *fake.refusal.lock().expect("the refusal") = None;
    assert_eq!(mic.access(), Access::Ready);
    let second = capture_id();
    assert_eq!(mic.open(second, "en-US", true), Ok(()));
    wait_until("the recognizer is open", || fake.opened().len() == 1);
    assert_eq!(mic.holds(), 1);
    mic.cancel(second);
    assert_eq!(mic.holds(), 0, "a call that is cancelled lets go of the microphone at once");
    wait_until("the recognizer is dropped", || fake.released() == 1);
}
