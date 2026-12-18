//! The promises that every voice makes to a reading (`contract_tests`), kept by the Windows voice over the stand-in, and what is the Windows voice's own about them: the work is not done on the thread that
//! asks, the voice is chosen by the language of the text, and what the system tells late of a text that is not the one being said is nothing.

use super::super::engine::Fault;
use super::fake::{Call, Fake, only_english, usual};
use super::{ready_over, voice_over};
use crate::voice::reader::output::contract_tests;
use crate::voice::turns::{Call as Series, NoVoice, Speaker, SpeechId, Spoke};

fn id(n: u32) -> SpeechId {
    SpeechId::in_reading(Series::next(), n)
}

#[test]
fn the_windows_voice_keeps_every_promise_of_a_voice_on_a_prepared_engine() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let ended = fake.clone();
    contract_tests::holds(&mut voice, &mut || {
        // The text has to be in the engine's hands before the engine can end it, and the end has to be seen by the room before the window is asked.
        probe.settle();
        ended.finish();
        probe.settle();
    });
}

#[test]
fn and_on_an_engine_whose_voices_the_window_does_not_know_before_the_first_text() {
    // The first text arrives before the room has told which voices there are: the room chooses, and the promises hold the same.
    let fake = Fake::default();
    let (mut voice, probe) = voice_over(&fake);
    let ended = fake.clone();
    contract_tests::holds(&mut voice, &mut || {
        probe.settle();
        ended.finish();
        probe.settle();
    });
}

#[test]
fn a_text_is_said_as_it_is_with_the_voice_of_its_language() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let tags = "Read the <speak>&amp; tags</speak> as they are.";
    voice.speak(id(1), "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    fake.finish();
    probe.settle();
    voice.speak(id(2), "Сначала проверили сборку.", "").expect("a voice for it");
    probe.settle();
    fake.finish();
    probe.settle();
    voice.speak(id(3), "12 34 56", "").expect("the voice of the PC");
    probe.settle();
    voice.speak(id(4), tags, "en").expect("a voice for it");
    probe.settle();
    assert_eq!(fake.said(), ["The build was checked first.", "Сначала проверили сборку.", "12 34 56", tags], "each text as it was given, in order, and what looks like markup as words");
    assert_eq!(
        fake.voices_said_with(),
        [Some("en-us-david".to_string()), Some("ru-ru-irina".to_string()), None, Some("en-us-david".to_string())],
        "English by the English voice, Cyrillic by the Russian one, and numbers by the PC's own"
    );
}

#[test]
fn a_language_that_no_voice_speaks_is_told_at_once_and_nothing_reaches_the_engine() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    assert_eq!(voice.speak(id(1), "Сначала проверили сборку.", ""), Err(NoVoice::Language("ru".into())));
    probe.settle();
    assert!(!voice.busy());
    assert!(voice.poll().is_empty());
    assert!(fake.said().is_empty(), "nothing was sent to the engine");
}

#[test]
fn before_the_voices_are_known_the_room_finds_that_there_is_none_and_tells_what_it_found() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = voice_over(&fake);
    let first = id(1);
    // The window does not yet know the voices, so it lets the text go: the room is the one that finds that there is none for it.
    assert_eq!(voice.speak(first, "Сначала проверили сборку.", ""), Ok(()));
    probe.settle();
    assert_eq!(voice.poll(), [(first, Spoke::Failed(NoVoice::Language("ru".into())))]);
    assert!(!voice.busy());
    assert!(fake.said().is_empty(), "nothing was sent to the engine");
}

#[test]
fn a_pc_that_lists_no_voice_has_none() {
    let fake = Fake::default();
    fake.lists(Vec::new());
    let (mut voice, probe) = ready_over(&fake);
    assert_eq!(voice.speak(id(1), "The build was checked first.", ""), Err(NoVoice::Unavailable));
    probe.settle();
    assert!(!voice.busy());
    assert!(fake.said().is_empty());
}

#[test]
fn an_engine_that_cannot_list_its_voices_has_none_until_the_next_reading_finds_it_can() {
    let fake = Fake::default();
    fake.cannot_list(Fault::Unavailable);
    let (mut voice, probe) = voice_over(&fake);
    voice.prepare();
    probe.settle();
    assert_eq!(voice.speak(id(1), "The build was checked first.", ""), Err(NoVoice::Unavailable));
    assert!(fake.said().is_empty());

    // What was missing is there when the next reading prepares.
    fake.lists(usual());
    voice.prepare();
    probe.settle();
    assert_eq!(voice.speak(id(2), "The build was checked first.", ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), ["The build was checked first."]);
}

#[test]
fn voices_that_were_listed_stay_when_a_later_listing_fails() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    fake.cannot_list(Fault::Failed("the registry would not open".into()));
    voice.prepare();
    probe.settle();
    assert_eq!(voice.speak(id(1), "The build was checked first.", ""), Ok(()));
    probe.settle();
    assert_eq!(fake.said(), ["The build was checked first."], "a PC does not lose its voices because they were asked for twice");
}

#[test]
fn nothing_of_the_engine_is_called_on_the_thread_that_asks_and_one_thread_owns_the_output() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    voice.stop(first);
    probe.settle();
    voice.speak(id(2), "The tests were run again.", "").expect("a voice for it");
    probe.settle();
    let threads = fake.threads();
    assert_eq!(threads.len(), 1, "one thread talks to the engine");
    assert_ne!(threads[0], std::thread::current().id(), "and it is not the window's");
    assert_eq!(fake.opens(), 1, "one output serves every text");
    assert_eq!(fake.outputs(), 1);
    assert!(fake.calls().contains(&Call::Open));
}

#[test]
fn a_stop_silences_at_once_and_what_the_engine_tells_late_of_it_is_nothing() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    let stream = fake.live().expect("being said");
    voice.stop(first);
    assert!(!voice.busy(), "silent at once, before the room has done anything");
    probe.settle();
    assert_eq!(fake.silences(), 1);
    // The engine tells again, late, that the text that was silenced ended.
    fake.tell_late(stream);
    probe.settle();
    assert!(voice.poll().is_empty(), "a late word about a text that was stopped is nothing");
    // And a text said after it is not ended by a word about the old one.
    let second = id(2);
    voice.speak(second, "The tests were run again.", "").expect("a voice for it");
    probe.settle();
    fake.tell_late(stream);
    probe.settle();
    assert!(voice.poll().is_empty());
    assert!(voice.busy());
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_stop_of_a_text_that_is_not_the_live_one_does_not_touch_the_engine() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let first = id(1);
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    fake.finish();
    probe.settle();
    voice.stop(first);
    voice.stop(id(2));
    probe.settle();
    assert_eq!(fake.silences(), 0);
    assert_eq!(voice.poll(), [(first, Spoke::Finished)], "the end that was already told is still told, once");
}

#[test]
fn a_text_that_replaces_another_is_the_only_one_that_ends() {
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let (first, second) = (id(1), id(2));
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    voice.speak(second, "The tests were run again.", "").expect("a voice for it");
    probe.settle();
    assert!(voice.poll().is_empty(), "the replaced text is not told of, and the engine's word about it is nothing");
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(second, Spoke::Finished)]);
}

#[test]
fn a_text_that_no_voice_speaks_still_ends_the_one_it_was_to_replace() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    let (first, second, third) = (id(1), id(2), id(3));
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    let stream = fake.live().expect("being said");
    // The room is held, as it is when the system is slow: the silence that is asked of it waits.
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    assert_eq!(voice.speak(second, "Сначала проверили сборку.", ""), Err(NoVoice::Language("ru".into())));
    assert!(!voice.busy(), "what was being said is let go of at once");
    assert!(voice.audible(), "and it may be heard until the room has silenced it");
    assert!(fake.live().is_some());
    fake.release();
    probe.settle();
    assert!(fake.live().is_none(), "nothing goes on being said that nobody who knows of it is left to stop");
    assert_eq!(fake.silences(), 1);
    assert!(!voice.audible());
    // What the engine tells late of it is nothing, then and after a text that is said.
    fake.tell_late(stream);
    probe.settle();
    assert!(voice.poll().is_empty());
    voice.speak(third, "The tests were run again.", "").expect("a voice for it");
    probe.settle();
    fake.tell_late(stream);
    probe.settle();
    assert!(voice.poll().is_empty());
    assert!(voice.busy());
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(third, Spoke::Finished)]);
}

#[test]
fn a_text_that_no_voice_speaks_is_not_followed_by_the_one_that_the_room_had_not_yet_begun() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    // The room is held, as it is when the system is slow: the first text waits for it.
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let (first, second) = (id(1), id(2));
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    assert_eq!(voice.speak(second, "Сначала проверили сборку.", ""), Err(NoVoice::Language("ru".into())));
    assert!(!voice.busy());
    fake.release();
    probe.settle();
    assert!(fake.said().is_empty(), "the text that waited is not said after the one that replaced it was refused");
    assert!(voice.poll().is_empty());
    assert!(!voice.audible());
}

#[test]
fn a_text_that_no_voice_speaks_leaves_the_engine_alone_when_nothing_is_being_said() {
    let fake = Fake::default();
    fake.lists(only_english());
    let (mut voice, probe) = ready_over(&fake);
    let (first, second) = (id(1), id(2));
    voice.speak(first, "The build was checked first.", "").expect("a voice for it");
    probe.settle();
    fake.finish();
    probe.settle();
    assert_eq!(voice.speak(second, "Сначала проверили сборку.", ""), Err(NoVoice::Language("ru".into())));
    assert!(!voice.audible(), "nothing was being said, so nothing is waited for");
    probe.settle();
    assert_eq!(fake.silences(), 0);
    assert_eq!(voice.poll(), [(first, Spoke::Finished)], "the end that was told is still told, once");
}
