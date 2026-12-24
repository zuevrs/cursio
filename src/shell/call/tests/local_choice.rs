//! A person who chose the recognizer on this computer (`voice.recognizer`, `local`) and asks for a call, on a Mac as on a PC: the strip says that it does not hear calls yet and what mends it, and
//! nothing of the system is made, read, opened or asked for in its place. Every device is a stand-in. What a real recognizer, Apple's or Microsoft's, would do with a call that began is not here:
//! none begins.

use super::*;
use crate::config::VoiceRecognizer;
use crate::voice::turns::{Place, Ready, Reading, local_lack};
use std::sync::Arc;

/// The person's choice of the recognizer, as the window reads it.
fn chose(s: &Scene, cx: &mut TestAppContext, recognizer: VoiceRecognizer) {
    s.o.shell.update(cx, |shell, _| shell.config.voice.recognizer = recognizer);
}

/// What the strip says before a conversation, and none where a conversation is on.
fn says(s: &Scene, cx: &mut TestAppContext) -> Option<(Where, Option<Lack>)> {
    match s.model(cx).what {
        What::Intro { place, lack, .. } => Some((place, lack)),
        #[cfg(target_os = "macos")]
        What::Direct { .. } => panic!("a local conversation cannot become a Codex preview"),
        What::Call { .. } => None,
    }
}

/// Whether the devices that a call would listen with were left where the test put them: it made none of them, so no microphone was opened or asked for.
fn nothing_was_made(s: &Scene, cx: &mut TestAppContext) -> bool {
    s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0 && s.o.shell.read_with(cx, |shell, _| shell.talk.devices.is_some())
}

/// A system that can hear, as its reading says it: the voice stays on this computer.
fn able_to_hear() -> Reading {
    Arc::new(|language, _, _| Ok(Ready { place: Place::OnThisMac, language: language.to_string() }))
}

/// No press of the strip begins a call, nothing is listened for, and the Thread is told nothing.
fn no_call_begins(s: &Scene, cx: &mut TestAppContext) {
    s.press(cx, 100, CallPanelEvent::Begin);
    s.press(cx, 150, CallPanelEvent::TalkDown);
    s.press(cx, 200, CallPanelEvent::TalkUp);
    assert!(matches!(says(s, cx), Some((Where::Nowhere, Some(_)))), "no conversation begins on what is missing");
    assert!(nothing_was_made(s, cx), "nothing was opened, asked for or made");
    assert!(spoken().is_empty() && ChatView::said_so().is_empty(), "the Thread was told nothing: typing in it goes on as it did");
}

#[gpui_kit::test]
fn a_call_that_would_begin_by_itself_does_not_begin_for_the_recognizer_on_this_computer(cx: &mut TestAppContext) {
    // The explanation was read before and no system is read first (a window drawn for a test reads none): the call would begin at once, over the system's recognizer, unless the choice
    // is answered before anything is made.
    let s = scene(cx, "Claude Code", true);
    chose(&s, cx, VoiceRecognizer::Local);
    s.begin(cx, false);
    assert_eq!(says(&s, cx), Some((Where::Nowhere, Some(local_lack()))), "what was chosen is not there, and the strip says what mends it");
    assert!(nothing_was_made(&s, cx), "the system was neither read nor opened for it");
    no_call_begins(&s, cx);
    s.press(cx, 300, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the person put it away");
}

#[gpui_kit::test]
fn the_first_call_says_so_and_the_explanation_of_the_systems_recognizer_is_not_marked_as_read(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    chose(&s, cx, VoiceRecognizer::Local);
    s.begin(cx, true);
    assert_eq!(says(&s, cx), Some((Where::Nowhere, Some(local_lack()))));
    no_call_begins(&s, cx);
    assert!(!call::intro_seen_in(&s.folder), "an explanation that was not read is not marked as read");
}

#[gpui_kit::test]
fn a_choice_made_while_the_explanation_stands_is_answered_at_the_yes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    s.o.shell.update(cx, |shell, _| shell.talk.reading = Some(able_to_hear()));
    s.begin(cx, false);
    assert_eq!(says(&s, cx), Some((Where::OnThisMac, None)), "the system can hear, and the explanation waits for the person's yes");
    chose(&s, cx, VoiceRecognizer::Local);
    s.press(cx, 100, CallPanelEvent::Begin);
    assert_eq!(says(&s, cx), Some((Where::Nowhere, Some(local_lack()))), "the yes was for the recognizer that was read, and it is not the one that is chosen now");
    assert!(nothing_was_made(&s, cx));
    assert!(!call::intro_seen_in(&s.folder), "and the explanation of it is not marked as read");
}

#[gpui_kit::test]
fn however_a_call_comes_to_begin_the_choice_is_asked_before_the_engine_is_made(cx: &mut TestAppContext) {
    // The system was read and could hear, and the person chose the recognizer on this computer before the beginning came: it is called here as the answer of a reading calls it.
    let s = scene(cx, "Codex", false);
    s.o.shell.update(cx, |shell, _| shell.talk.reading = Some(able_to_hear()));
    s.begin(cx, false);
    chose(&s, cx, VoiceRecognizer::Local);
    ask(cx, &s.o, |shell, window, cx| shell.call_start(window, cx));
    assert_eq!(says(&s, cx), Some((Where::Nowhere, Some(local_lack()))));
    no_call_begins(&s, cx);
}

#[gpui_kit::test]
fn the_systems_recognizer_that_was_chosen_still_begins_the_call(cx: &mut TestAppContext) {
    // The positive control: the same window, with the working choice, begins the call as it always did, and listens to nothing until the person talks.
    let s = scene(cx, "Claude Code", true);
    chose(&s, cx, VoiceRecognizer::System);
    s.begin(cx, false);
    assert_eq!(says(&s, cx), None, "the conversation began");
    assert!(s.o.shell.read_with(cx, |shell, _| shell.talk.devices.is_none()), "its devices were made for it");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "and the microphone is not opened until the key or the button");
    assert_eq!(s.phase(cx), Phase::Idle);
}
