//! Settings, Dictation: what the test card says and offers when the recognizer fails once it listens. macOS names a failure by a domain and a code together (`speech::Trouble`), and the card
//! tells three of them apart: Siri and Dictation switched off (the way to the Keyboard settings is offered), a recognizer that was cut off, and no speech (no fault at all). None of them is a
//! refusal of the microphone, whose pane is another. The Mac is `Fake` all through: nobody is asked, no microphone is opened, and what the recognizer says is what a test sends into the channel
//! that the page gave it. No look is pinned here: what is said apart, what is offered, and what is never done (a second try by itself, a setting changed, a word told to the shell).

use super::dictation_try::{after, line, mac, page, say, told_to_the_shell};
use super::keyboard_page::touch;
use super::*;
use crate::screen::KEYBOARD_PANE;
use crate::settings_ui::dictation_test::{Do, Note, Phase, Test};
use crate::settings_ui::permissions_page::SETTINGS_ROOT;
use crate::speech::{Access, Heard, Trouble};
use std::time::{Duration, Instant};

/// The failures as the recognizer gives them, by domain and code: Siri and Dictation disabled, the connection interrupted, and no speech detected.
const DISABLED: (&str, i64) = ("kLSRErrorDomain", 201);
const INTERRUPTED: (&str, i64) = ("kAFAssistantErrorDomain", 1107);
const NO_SPEECH: (&str, i64) = ("kAFAssistantErrorDomain", 1110);

/// What `Heard::Failed` carries for a failure of this domain and code, as `speech` makes it: our words for the three it knows, and the system's own (`system`) for the rest.
fn failed((domain, code): (&str, i64), system: &str) -> Heard {
    Heard::Failed(Trouble::of(domain, code).words().unwrap_or_else(|| system.to_string()))
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A test that listens, in the run that it has.
fn listening() -> (Test, Instant) {
    let t0 = Instant::now();
    let mut test = Test::default();
    assert_eq!(test.start(&Access::Ready, t0), [Do::Listen]);
    (test, t0)
}

#[test]
fn each_failure_ends_the_run_with_a_note_of_its_own_and_lets_go_of_the_microphone() {
    for (news, note) in [
        (failed(DISABLED, "Siri and Dictation are disabled"), Note::DictationOff),
        (failed(INTERRUPTED, "The operation could not be completed"), Note::Interrupted),
        (failed(NO_SPEECH, "No speech detected"), Note::Nothing),
        (failed(("kAFAssistantErrorDomain", 203), "Retry"), Note::Failed("Retry".to_string())),
    ] {
        let (mut test, _) = listening();
        let run = test.run();
        assert_eq!(test.heard(run, news.clone()), [Do::Drop], "{news:?}: the microphone is let go of with it");
        assert_eq!((test.phase(), test.note()), (Phase::Idle, Some(&note)), "{news:?}");
    }
}

/// 201 is Dictation that is off only where the language recognizer says it, and 1107 an interrupted recognizer only where the assistant says it: the same code from another domain is another
/// thing, which the system says in its own words.
#[test]
fn the_same_code_from_another_domain_is_not_told_as_any_of_them() {
    for (pair, system) in [(("kAFAssistantErrorDomain", 201), "assistant 201"), (("kLSRErrorDomain", 1107), "language 1107"), (("kLSRErrorDomain", 1110), "language 1110")] {
        let (mut test, _) = listening();
        let run = test.run();
        test.heard(run, failed(pair, system));
        assert_eq!(test.note(), Some(&Note::Failed(system.to_string())), "{pair:?}");
    }
}

#[test]
fn what_was_heard_before_a_failure_stays_in_the_field_whatever_the_failure() {
    for news in [failed(DISABLED, ""), failed(INTERRUPTED, ""), failed(NO_SPEECH, ""), failed(("kAFAssistantErrorDomain", 203), "Retry")] {
        let (mut test, _) = listening();
        let run = test.run();
        test.heard(run, Heard::Words("run the  tests\n".to_string()));
        test.heard(run, news.clone());
        assert_eq!((test.phase(), test.words()), (Phase::Idle, "run the tests"), "{news:?}");
    }
    // Nothing was said, then nothing was heard: that is no failure, with words in the field or not.
    let (mut spoke, _) = listening();
    let run = spoke.run();
    spoke.heard(run, Heard::Words("run".to_string()));
    spoke.heard(run, failed(NO_SPEECH, ""));
    assert_eq!(spoke.note(), None, "what was said is in the field, and nothing is said of the failure");
}

#[test]
fn a_failure_of_an_older_run_or_of_no_run_is_late_in_each_of_its_kinds() {
    let kinds = [failed(DISABLED, ""), failed(INTERRUPTED, ""), failed(NO_SPEECH, "")];
    let (mut test, t0) = listening();
    let old = test.run();
    test.heard(old, failed(DISABLED, ""));
    assert_eq!(test.note(), Some(&Note::DictationOff));
    // The person presses Start again: a run of its own, with no note, and what the old one still says is let go of.
    assert_eq!(test.start(&Access::Ready, t0 + secs(2)), [Do::Listen]);
    let new = test.run();
    assert_ne!(old, new);
    for news in &kinds {
        assert_eq!(test.heard(old, news.clone()), Vec::<Do>::new(), "{news:?}");
    }
    assert_eq!((test.phase(), test.note(), test.words()), (Phase::Listening, None, ""));
    // And with nothing going on, nothing is heard at all: the note of the run that ended stands.
    test.heard(new, failed(INTERRUPTED, ""));
    let ended = test.run();
    for news in &kinds {
        assert_eq!(test.heard(ended, news.clone()), Vec::<Do>::new(), "{news:?}");
    }
    assert_eq!(test.note(), Some(&Note::Interrupted));
}

#[test]
fn nothing_is_tried_again_by_itself_and_the_next_press_of_start_begins_a_clean_run() {
    let (mut test, t0) = listening();
    let run = test.run();
    test.heard(run, failed(DISABLED, ""));
    // However long it is left alone, the clock opens and asks nothing.
    for later in [1, 8, 31, 3600] {
        assert_eq!(test.tick(t0 + secs(later)), Vec::<Do>::new());
    }
    assert_eq!((test.phase(), test.note()), (Phase::Idle, Some(&Note::DictationOff)));
    assert_eq!(test.start(&Access::Ready, t0 + secs(5000)), [Do::Listen]);
    assert_ne!(test.run(), run);
    assert_eq!((test.phase(), test.note(), test.words()), (Phase::Listening, None, ""));
}

#[gpui_kit::test]
fn dictation_that_is_off_is_told_with_the_way_to_the_keyboard_settings_and_the_try_is_the_persons_own(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    let (told, _listening) = told_to_the_shell(cx, &view);
    let voice = cx.update(|cx| view.read(cx).config.voice.clone());
    touch(cx, handle, &view, "dictation-test-start");
    let first = fake.borrow().sinks.last().cloned().expect("a channel");
    say(cx, &fake, Heard::Words("run the".to_string()));
    say(cx, &fake, failed(DISABLED, "Siri and Dictation are disabled"));
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note dictation-off") && now.contains("words \"run the\""), "{now}");
    assert_eq!((fake.borrow().stops.get(), fake.borrow().cancels.get()), (0, 1), "the microphone is let go of, and the recognizer is not given the end of an audio that it failed on");
    assert!(first.is_closed(), "and what the first run says late reaches nobody");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation-test-keyboard") && boxes.has("dictation-test-start"), "the way to the switch, and Start to try again: {:?}", boxes.0.keys().filter(|name| name.contains("dictation-test")).collect::<Vec<_>>());
    assert!(!boxes.has("dictation-test-open"), "no refusal of the microphone or of speech recognition: Privacy & Security is not where this is mended");
    // However long the card is left alone, nothing is opened, asked or tried.
    for later in [10, 60] {
        after(cx, handle, &view, secs(later));
    }
    {
        let fake = fake.borrow();
        assert_eq!((fake.listened, fake.voice_asked, fake.sinks.len()), (1, 0, 1), "one microphone, no question, no second try");
        assert!(fake.opened.is_empty() && fake.asked.is_empty(), "and no pane");
    }
    touch(cx, handle, &view, "dictation-test-keyboard");
    assert_eq!(fake.borrow().opened, [KEYBOARD_PANE], "the Keyboard settings and no other pane");
    assert!(fake.borrow().asked.is_empty(), "and the Mac is asked for nothing");
    assert!(line(cx, &view).contains("note dictation-off"), "the way to the pane takes nothing away: the card still says why");
    // The person presses Start: a run of its own, which is clean.
    touch(cx, handle, &view, "dictation-test-start");
    let again = line(cx, &view);
    assert!(again.starts_with("dictation test: listening") && again.contains("note -") && again.contains("words \"\""), "{again}");
    assert_eq!(fake.borrow().listened, 2, "the second microphone is the person's own press");
    assert!(first.unbounded_send(failed(DISABLED, "late")).is_err(), "the first run is closed to what it says late");
    assert!(!drawn(cx, handle).has("dictation-test-keyboard"), "a new run says nothing of the failure of the last");
    assert_eq!(told.get(), 0, "nothing of it was told to the shell");
    assert_eq!(cx.update(|cx| view.read(cx).config.voice.clone()), voice, "no setting of the voice was changed: the recognition is as it was");
}

#[gpui_kit::test]
fn a_mac_that_has_no_keyboard_pane_opens_system_settings_itself(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    fake.borrow_mut().refuses = vec![KEYBOARD_PANE.to_string()];
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, failed(DISABLED, "Siri and Dictation are disabled"));
    drawn(cx, handle);
    touch(cx, handle, &view, "dictation-test-keyboard");
    assert_eq!(fake.borrow().opened, [KEYBOARD_PANE.to_string(), SETTINGS_ROOT.to_string()], "the pane first, and System Settings where this macOS has no such pane");
}

#[gpui_kit::test]
fn an_interrupted_recognizer_is_told_as_that_offers_no_pane_and_the_press_of_start_is_the_try(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, failed(INTERRUPTED, "The operation could not be completed"));
    let now = line(cx, &view);
    assert!(now.starts_with("dictation test: idle") && now.contains("note interrupted"), "{now}");
    assert_eq!((fake.borrow().stops.get(), fake.borrow().cancels.get()), (0, 1));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("dictation-test-start"), "Start is the try");
    assert!(!boxes.has("dictation-test-keyboard") && !boxes.has("dictation-test-open"), "nothing here is mended in System Settings, so no pane is offered");
    after(cx, handle, &view, secs(60));
    assert_eq!((fake.borrow().listened, fake.borrow().voice_asked), (1, 0), "nothing is tried again by itself");
    assert!(fake.borrow().opened.is_empty());
    touch(cx, handle, &view, "dictation-test-start");
    assert_eq!(fake.borrow().listened, 2);
    assert!(line(cx, &view).contains("note -"));
}

#[gpui_kit::test]
fn no_speech_is_no_failure_the_words_before_it_stay_and_no_pane_is_offered(cx: &mut TestAppContext) {
    let fake = mac(Access::Ready);
    let (_guard, handle, view) = page(cx, &Config::default(), &fake);
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, Heard::Words("run the".to_string()));
    say(cx, &fake, failed(NO_SPEECH, "No speech detected"));
    let spoke = line(cx, &view);
    assert!(spoke.starts_with("dictation test: idle") && spoke.contains("note -") && spoke.contains("words \"run the\""), "{spoke}");
    touch(cx, handle, &view, "dictation-test-start");
    say(cx, &fake, failed(NO_SPEECH, "No speech detected"));
    let quiet = line(cx, &view);
    assert!(quiet.contains("note nothing") && !quiet.contains("note failed"), "an end with nothing heard, as any other: {quiet}");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("dictation-test-keyboard") && !boxes.has("dictation-test-open"));
}
