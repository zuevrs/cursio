//! Dictation in the window when the recognizer fails after the microphone is open (the pill and the strip over a Thread's field): each failure of the Mac says its own words, none of them types or
//! sends anything of its own or changes a setting, the words heard before a failure are not lost, a failure that comes late is no news, and the next try is the person's own press.
//! The microphone is a stand-in that counts what it is told; nothing here listens.

use super::*;
use crate::config::VoiceMode;
use crate::speech::Trouble;
use std::cell::Cell;

/// A microphone that counts what it is told.
struct Mic;

std::thread_local! {
    static OPENED: Cell<usize> = const { Cell::new(0) };
    static STOPPED: Cell<usize> = const { Cell::new(0) };
    static CANCELLED: Cell<usize> = const { Cell::new(0) };
}

impl Ear for Mic {
    fn stop(&self) {
        STOPPED.with(|count| count.set(count.get() + 1));
    }

    fn cancel(&self) {
        CANCELLED.with(|count| count.set(count.get() + 1));
    }
}

fn open(_: &Settings, _: Sink) -> Result<Box<dyn Ear>, String> {
    OPENED.with(|count| count.set(count.get() + 1));
    Ok(Box::new(Mic))
}

fn allowed() -> Access {
    Access::Ready
}

fn ask(_: Sink) {}

/// A window's dictation on a Mac that lets it listen, with the counts at nothing.
fn voice() -> Voice {
    for count in [&OPENED, &STOPPED, &CANCELLED] {
        count.with(|count| count.set(0));
    }
    Voice::new(VoiceConfig { mode: VoiceMode::Hold, ..VoiceConfig::default() }, Senses { access: allowed, ask, listen: open }, true).0
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// What `Heard::Failed` carries for a failure of this domain and code, as `speech` makes it.
fn failed(domain: &str, code: i64) -> Heard {
    Heard::Failed(Trouble::of(domain, code).words().expect("one of the three that are told in our words"))
}

/// Siri and Dictation disabled, the connection interrupted, and no speech detected.
const THE_THREE: [(&str, i64); 3] = [("kLSRErrorDomain", 201), ("kAFAssistantErrorDomain", 1107), ("kAFAssistantErrorDomain", 1110)];

#[test]
fn each_failure_of_the_recognizer_says_its_own_words_and_types_sends_and_changes_nothing() {
    for (domain, code) in THE_THREE {
        let mut voice = voice();
        let config = voice.config.clone();
        let t0 = Instant::now();
        assert_eq!(voice.pressed(t0), None);
        let words = Trouble::of(domain, code).words().expect("told in our words");
        assert_eq!(voice.heard(failed(domain, code), t0 + secs(1)), None, "{domain} {code}: nothing is typed, so the draft is as it was");
        assert_eq!(voice.describe(), Some(format!("failed: {words}")), "{domain} {code}");
        assert!(!voice.listening() && !voice.has_the_microphone());
        assert_eq!((CANCELLED.with(Cell::get), STOPPED.with(Cell::get)), (1, 0), "the microphone is let go of, and the recognizer is not given the end of an audio that it failed on");
        assert!(!voice.sends_now(), "and no Return follows");
        assert_eq!(voice.config, config, "no setting is changed by a failure: the recognition is as it was");
    }
}

#[test]
fn the_three_failures_are_said_in_three_different_ways() {
    let said: Vec<Option<String>> = THE_THREE
        .iter()
        .map(|&(domain, code)| {
            let mut voice = voice();
            let t0 = Instant::now();
            voice.pressed(t0);
            voice.heard(failed(domain, code), t0 + secs(1));
            voice.describe()
        })
        .collect();
    assert!(said.iter().all(Option::is_some));
    assert_eq!(said.iter().collect::<std::collections::HashSet<_>>().len(), 3, "{said:?}");
}

#[test]
fn what_was_heard_before_a_failure_is_still_typed_and_nothing_else_is() {
    for (domain, code) in THE_THREE {
        let mut voice = voice();
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.heard(Heard::Words("run the tests".to_string()), t0 + secs(1));
        let typed = voice.heard(failed(domain, code), t0 + secs(2));
        assert_eq!(typed.as_deref(), Some("run the tests"), "{domain} {code}: the words are not thrown away for what went wrong after them");
        assert!(voice.ear.is_none() && !voice.has_the_microphone(), "and the microphone is let go of");
        assert!(!voice.sends_now());
    }
}

#[test]
fn a_failure_that_comes_late_is_no_news() {
    let mut voice = voice();
    let t0 = Instant::now();
    // After a talk that ended well, and its words are gone from the screen.
    voice.pressed(t0);
    assert_eq!(voice.heard(Heard::Said("run it".to_string()), t0 + secs(1)).as_deref(), Some("run it"));
    voice.tick(t0 + secs(10));
    assert_eq!(voice.describe(), None);
    for (domain, code) in THE_THREE {
        assert_eq!((voice.heard(failed(domain, code), t0 + secs(11)), voice.describe()), (None, None), "{domain} {code}");
    }
    // After the Cancel of the strip: the talk was ended by the person, and what the recognizer says of it afterwards is not heard.
    voice.pressed(t0 + secs(20));
    voice.cancel(t0 + secs(21));
    for (domain, code) in THE_THREE {
        assert_eq!((voice.heard(failed(domain, code), t0 + secs(22)), voice.describe()), (None, None), "{domain} {code}");
    }
}

#[test]
fn nothing_is_tried_again_by_itself_after_a_failure_and_the_next_press_opens_one_microphone() {
    for (domain, code) in THE_THREE {
        let mut voice = voice();
        let t0 = Instant::now();
        voice.pressed(t0);
        voice.heard(failed(domain, code), t0 + secs(1));
        for later in [2, 5, 30, 600] {
            assert_eq!(voice.tick(t0 + secs(later)), None);
        }
        assert_eq!(OPENED.with(Cell::get), 1, "{domain} {code}: no second microphone was opened by itself");
        assert_eq!(voice.pressed(t0 + secs(700)), None);
        assert_eq!(OPENED.with(Cell::get), 2, "the person's press is the try");
        assert!(voice.listening());
        assert_eq!(voice.describe().as_deref(), Some("listening \"\""), "and the pill says nothing of the failure before it");
    }
}
