//! Trying again under what a conversation lacks (`CallPanelEvent::Retry`): the system is read once more when the person says so, in the same Thread, and not before, so that what they mended in the
//! settings of the system is found; one press is one reading and at most one conversation; and what was written in the Thread is never touched. Every device is a stand-in, and the reading says what
//! the test makes the system say now. What a real system says after a real change of its settings is not here.

use super::*;
use crate::config::VoiceRecognizer;
use crate::voice::turns::local_lack;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A system that says what the test says now, and counts how many times it was asked.
#[derive(Clone)]
struct System {
    says: Arc<Mutex<Result<Ready, Lack>>>,
    asked: Arc<AtomicUsize>,
}

impl System {
    fn lacking(fix: Fix, words: &str) -> System {
        System { says: Arc::new(Mutex::new(Err(Lack { words: words.into(), fix, own_settings_too: false }))), asked: Arc::default() }
    }

    /// A system that lacks nothing: the voice stays on this computer.
    fn ready() -> System {
        let system = System::lacking(Fix::Words, "");
        system.is_mended();
        system
    }

    fn now_says(&self, answer: Result<Ready, Lack>) {
        *self.says.lock().expect("what the system says") = answer;
    }

    /// What the person did in the settings of the system: nothing is missing now, and the voice stays on this computer.
    fn is_mended(&self) {
        self.now_says(Ok(Ready { place: Where::OnThisMac, language: "English (United States)".into() }));
    }

    fn lack(&self) -> Lack {
        self.says.lock().expect("what the system says").clone().expect_err("something is missing")
    }

    fn times_asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    /// The reading that the window is given in the place of the system's.
    fn reading(&self) -> Reading {
        let system = self.clone();
        Arc::new(move |_, _, _| {
            system.asked.fetch_add(1, Ordering::SeqCst);
            system.says.lock().expect("what the system says").clone()
        })
    }
}

/// The window reads `system` where it would read the one that it runs on, as Windows is read.
fn read_by(s: &Scene, cx: &mut TestAppContext, system: &System) {
    let reading = system.reading();
    s.o.shell.update(cx, |shell, _| shell.talk.reading = Some(reading));
}

/// What the strip says before a conversation, and none where a conversation is on.
fn intro_of(s: &Scene, cx: &mut TestAppContext) -> Option<(Where, Option<Lack>)> {
    match s.model(cx).what {
        What::Intro { place, lack, .. } => Some((place, lack)),
        #[cfg(target_os = "macos")]
        What::Direct { .. } => panic!("a local conversation cannot become a Codex preview"),
        What::Call { .. } => None,
    }
}

/// The words that the strip says of what is missing.
fn lack_words(s: &Scene, cx: &mut TestAppContext) -> String {
    intro_of(s, cx).and_then(|(_, lack)| lack).map(|lack| lack.words).expect("what is missing is said")
}

fn nothing_was_listened_to(s: &Scene) -> bool {
    s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0
}

#[gpui_kit::test]
fn what_is_missing_is_read_again_when_the_person_says_so_and_the_call_then_begins_in_the_same_thread(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.begin(cx, true);
    assert_eq!(intro_of(&s, cx), Some((Where::Nowhere, Some(system.lack()))), "what the system lacks is said, and the call does not begin on it");
    assert_eq!(system.times_asked(), 1);
    assert!(nothing_was_listened_to(&s));
    // Time goes on and nothing reads the system for the person, who has said nothing.
    s.at(cx, 30_000);
    s.at(cx, 90_000);
    assert_eq!(system.times_asked(), 1, "the system is read again when the person says so, and not before");
    assert!(intro_of(&s, cx).is_some() && nothing_was_listened_to(&s));
    // They mended it, and say so.
    system.is_mended();
    s.press(cx, 91_000, CallPanelEvent::Retry);
    assert_eq!(system.times_asked(), 2);
    assert_eq!(intro_of(&s, cx), None, "the call begins");
    assert_eq!(s.seat_is(cx), Some(PANE), "in the Thread that it was asked for in");
    assert_eq!(s.mic.borrow().opened.len(), 1, "a hands-free call listens from its first moment, over the one microphone that it was made for");
    // A second press that comes late is nobody's: nothing is read and no second attempt is made.
    s.press(cx, 91_100, CallPanelEvent::Retry);
    assert_eq!(system.times_asked(), 2);
    assert_eq!(s.mic.borrow().opened.len(), 1);
    assert!(spoken().is_empty(), "nothing was said into the Thread");
}

#[gpui_kit::test]
fn a_retry_that_finds_the_same_thing_says_it_looked_again_and_does_not_pile_up_the_words(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.begin(cx, true);
    let first = lack_words(&s, cx);
    assert_eq!(first, system.lack().words, "the first time it is said as it is");
    s.press(cx, 1_000, CallPanelEvent::Retry);
    let again = lack_words(&s, cx);
    assert_ne!(again, first, "a press that found the same thing is answered by the strip, or nothing on it would show that it did anything");
    assert!(again.ends_with(&first), "and what is missing is still said in full: {again:?}");
    s.press(cx, 2_000, CallPanelEvent::Retry);
    assert_eq!(lack_words(&s, cx), again, "the words that say it was looked at again are not said twice");
    assert_eq!(system.times_asked(), 3, "each press is one reading");
    assert!(nothing_was_listened_to(&s), "and none of them listens to anything");
    assert!(intro_of(&s, cx).is_some_and(|(place, _)| place == Where::Nowhere));
}

#[gpui_kit::test]
fn a_retry_that_finds_another_thing_says_that_one_as_it_is(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.begin(cx, false);
    system.now_says(Err(Lack { words: "Allow the microphone.".into(), fix: Fix::Microphone, own_settings_too: false }));
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), Some((Where::Nowhere, Some(system.lack()))), "the new lack is said as the system says it, and is not taken for the old one looked at again");
}

#[gpui_kit::test]
fn a_yes_that_is_asked_for_is_not_tried_again_for_it_has_its_own_button(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let system = System::lacking(Fix::Consent, "Allow hearing online?");
    read_by(&s, cx, &system);
    s.begin(cx, false);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(system.times_asked(), 1, "no reading was made for a press that nothing offered");
    assert_eq!(intro_of(&s, cx), Some((Where::Nowhere, Some(system.lack()))));
    assert!(nothing_was_listened_to(&s));
}

#[gpui_kit::test]
fn a_press_with_no_call_or_after_it_began_is_nobodys(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let system = System::ready();
    read_by(&s, cx, &system);
    s.press(cx, 100, CallPanelEvent::Retry);
    assert_eq!((system.times_asked(), s.seat_is(cx)), (0, None), "with no conversation there is nothing to try again");
    s.begin(cx, true);
    assert_eq!(intro_of(&s, cx), None, "it was ready and began by itself");
    assert_eq!((system.times_asked(), s.mic.borrow().opened.len()), (1, 1));
    s.press(cx, 200, CallPanelEvent::Retry);
    assert_eq!((system.times_asked(), s.mic.borrow().opened.len()), (1, 1), "a conversation that has begun is not read again, and no second one is begun");
}

#[gpui_kit::test]
fn the_recognizer_chosen_on_this_computer_is_answered_before_the_system_is_read_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.begin(cx, false);
    s.o.shell.update(cx, |shell, _| shell.config.voice.recognizer = VoiceRecognizer::Local);
    system.is_mended();
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), Some((Where::Nowhere, Some(local_lack()))), "what was chosen is never answered by the system's recognizer, mended or not");
    assert_eq!(system.times_asked(), 1, "and the system was not read for it");
    assert!(nothing_was_listened_to(&s));
}

#[gpui_kit::test]
fn the_first_call_that_is_mended_shows_what_it_does_with_the_voice_and_waits_for_the_persons_yes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.begin(cx, false);
    system.is_mended();
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), Some((Where::OnThisMac, None)), "the explanation of the first call is what the person was owed, and it stands");
    assert!(!call::intro_seen_in(&s.folder), "it is not marked as read until it was");
    assert!(nothing_was_listened_to(&s));
    s.press(cx, 2_000, CallPanelEvent::Begin);
    assert_eq!(intro_of(&s, cx), None, "the person's yes begins it");
    assert!(call::intro_seen_in(&s.folder));
}

#[gpui_kit::test]
fn what_the_person_had_written_in_the_thread_is_there_through_the_lack_the_retry_and_the_call(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let system = System::lacking(Fix::Languages, "Add the language, then try again.");
    read_by(&s, cx, &system);
    s.writes(cx, PANE, "half a sentence");
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains("half a sentence"), "the field holds what was written: {draft:?}");
    s.begin(cx, true);
    assert_eq!(s.draft_in(cx, PANE), draft, "what is missing is said beside the field and not in it");
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(s.draft_in(cx, PANE), draft, "a retry that found the same thing touches nothing of it");
    system.is_mended();
    s.press(cx, 2_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), None, "the call began");
    assert_eq!(s.draft_in(cx, PANE), draft, "and neither does the call that begins");
}
