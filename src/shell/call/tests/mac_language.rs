//! A call on a Mac whose language is not installed for a voice that is to stay on it, or whose leave to listen was refused: the strip says which of the two, before anything is listened to and with the
//! way to where it is mended, and the call begins in the same Thread when the person says that they mended it. Every device and every answer of the Mac is a stand-in (`Talk::mac`).
//! What a real Mac says of a real language and a real leave is not here: it is what the run on the real machine is for.

use super::*;
use crate::screen::{KEYBOARD_PANE, MICROPHONE_PANE};
use crate::settings_ui::{SETTINGS_ROOT, panes_handed, pretend_panes_not_taken};
use crate::speech::Access;
use crate::voice::turns::Limits;

/// What the Mac says of Russian: the system knows it and can take audio, and has a model of it that runs on this Mac or has none.
fn russian(installed: bool) -> Limits {
    Limits { language: "Russian (Russia)".into(), known: true, available: true, on_device: installed, input: Some("MacBook Pro Microphone".into()) }
}

/// The Mac answers as the test says, for the language that the person set for the voice and for staying on this Mac or not.
fn the_mac_says(s: &Scene, cx: &mut TestAppContext, access: Access, limits: Limits, on_device: bool) {
    s.o.shell.update(cx, |shell, _| {
        shell.talk.mac = Some((access, limits));
        shell.config.voice.language = "ru_RU".into();
        shell.config.voice.on_device = on_device;
    });
}

/// What the strip says before a conversation, and none where a conversation is on.
fn intro_of(s: &Scene, cx: &mut TestAppContext) -> Option<(Where, Option<Lack>, Option<String>)> {
    match s.model(cx).what {
        What::Intro { place, lack, input, .. } => Some((place, lack, input)),
        #[cfg(target_os = "macos")]
        What::Direct { .. } => panic!("a local conversation cannot become a Codex preview"),
        What::Call { .. } => None,
    }
}

fn lack_of(s: &Scene, cx: &mut TestAppContext) -> Lack {
    intro_of(s, cx).and_then(|(_, lack, _)| lack).expect("what is missing is said")
}

/// No microphone was opened or asked for, and the devices that a call would listen with were not made: nothing began.
fn nothing_was_listened_to(s: &Scene, cx: &mut TestAppContext) -> bool {
    s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0 && s.o.shell.read_with(cx, |shell, _| shell.talk.devices.is_some())
}

/// No press of the strip begins a call, nothing is listened for, and the Thread is told nothing.
fn no_call_begins(s: &Scene, cx: &mut TestAppContext) {
    s.press(cx, 100, CallPanelEvent::Begin);
    s.press(cx, 150, CallPanelEvent::TalkDown);
    s.press(cx, 200, CallPanelEvent::TalkUp);
    assert!(matches!(intro_of(s, cx), Some((Where::Nowhere, Some(_), _))), "no conversation begins on what is missing");
    assert!(nothing_was_listened_to(s, cx), "nothing was opened, asked for or made");
    assert!(spoken().is_empty() && ChatView::said_so().is_empty(), "the Thread was told nothing: typing in it goes on as it did");
}

#[gpui_kit::test]
fn a_hands_free_call_for_a_language_that_is_not_on_this_mac_is_not_ready_and_says_what_mends_it(cx: &mut TestAppContext) {
    // The explanation was read before: with nothing read first, this call began at once over a recognizer that is not the one the person asked for, and the strip said Ready.
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, true);
    let (place, lack, _) = intro_of(&s, cx).expect("the call did not begin");
    let lack = lack.expect("what is missing is said");
    assert_eq!((place, lack.fix, lack.own_settings_too), (Where::Nowhere, Fix::Languages, true), "{}", lack.words);
    assert!(lack.words.contains("Russian (Russia)"), "the language that is missing is named: {}", lack.words);
    no_call_begins(&s, cx);
    assert_eq!(cx.opened_url(), None, "nothing of the system's settings is opened by saying what is missing");
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    assert_eq!(cx.opened_url().as_deref(), Some(KEYBOARD_PANE), "the settings of the system where a language is added, and no other");
    assert_eq!(lack_of(&s, cx), lack, "and the strip stays, for the person to come back to it and try again");
    s.press(cx, 400, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the person put it away");
}

#[gpui_kit::test]
fn a_refused_leave_is_said_in_the_systems_own_words_and_is_not_taken_for_a_missing_language(cx: &mut TestAppContext) {
    let refused = "Speech Recognition is off for Cursio: turn it on in System Settings, Privacy & Security";
    let s = scene(cx, "Codex", true);
    // The language is missing as well: what the person mends first is the leave, and it is said as it is.
    the_mac_says(&s, cx, Access::Refused(refused.into()), russian(false), true);
    s.begin(cx, true);
    let lack = lack_of(&s, cx);
    assert_eq!((lack.fix, lack.own_settings_too, lack.words.as_str()), (Fix::Microphone, false, refused));
    no_call_begins(&s, cx);
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    // A window drawn for a test reads the leave as given, so this is the microphone's page: the choice between the pages of the leaves is pinned in `voice::call`.
    assert_eq!(cx.opened_url().as_deref(), Some(MICROPHONE_PANE), "the page of the leave that is off, and not the one of the languages");
    assert_ne!(cx.opened_url().as_deref(), Some(KEYBOARD_PANE));
}

#[gpui_kit::test]
fn a_leave_that_was_not_asked_for_yet_is_no_lack_and_the_call_begins_as_it_did(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Undecided, russian(true), true);
    s.begin(cx, true);
    assert_eq!(intro_of(&s, cx), None, "the system asks at the first word, and the call begins");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

#[gpui_kit::test]
fn a_voice_that_may_leave_this_mac_is_sent_where_the_system_sends_it_as_the_person_chose(cx: &mut TestAppContext) {
    // The person turned staying on this Mac off: a language that is not installed goes to Apple's servers, which is their choice and which a first call says in its explanation.
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), false);
    s.begin(cx, true);
    assert_eq!(intro_of(&s, cx), None, "nothing is missing for a voice that may go there");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

#[gpui_kit::test]
fn the_first_call_for_a_missing_language_says_so_and_what_the_person_was_owed_is_shown_once_it_is_mended(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, false);
    assert_eq!(lack_of(&s, cx).fix, Fix::Languages);
    assert!(!call::intro_seen_in(&s.folder), "an explanation that was not shown is not marked as read");
    no_call_begins(&s, cx);
    // The language was added, and the person says so: the explanation of the first call is what stands now, naming the microphone, and the call waits for their yes.
    the_mac_says(&s, cx, Access::Ready, russian(true), true);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), Some((Where::OnThisMac, None, Some("MacBook Pro Microphone".into()))));
    assert!(!call::intro_seen_in(&s.folder));
    assert!(nothing_was_listened_to(&s, cx));
    s.press(cx, 2_000, CallPanelEvent::Begin);
    assert_eq!(intro_of(&s, cx), None, "their yes begins it");
    assert!(call::intro_seen_in(&s.folder));
}

#[gpui_kit::test]
fn the_call_begins_in_the_same_thread_once_when_the_person_says_the_language_was_added_and_what_they_wrote_is_untouched(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.writes(cx, PANE, "half a sentence");
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains("half a sentence"), "{draft:?}");
    s.begin(cx, true);
    assert_eq!(lack_of(&s, cx).fix, Fix::Languages);
    // Time goes on and the Mac is not asked again for the person: they have said nothing.
    the_mac_says(&s, cx, Access::Ready, russian(true), true);
    s.at(cx, 60_000);
    assert!(intro_of(&s, cx).is_some(), "what was mended is found when the person says so, and not before");
    assert_eq!(s.draft_in(cx, PANE), draft);
    s.press(cx, 61_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), None, "the call began");
    assert_eq!(s.seat_is(cx), Some(PANE), "in the Thread that it was asked for in");
    assert_eq!(s.mic.borrow().opened.len(), 1, "over one microphone, which a hands-free call opens at its first moment");
    s.press(cx, 61_100, CallPanelEvent::Retry);
    assert_eq!(s.mic.borrow().opened.len(), 1, "a second press is nobody's: no second attempt");
    assert_eq!(s.draft_in(cx, PANE), draft, "what was written in the Thread is as it was");
}

#[gpui_kit::test]
fn a_retry_that_finds_the_same_thing_says_it_looked_again_and_a_retry_that_finds_another_says_that_one(cx: &mut TestAppContext) {
    let refused = "The microphone is off for Cursio: turn it on in System Settings, Privacy & Security";
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Refused(refused.into()), russian(true), true);
    s.begin(cx, false);
    assert_eq!(lack_of(&s, cx).words, refused);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    let again = lack_of(&s, cx).words;
    assert_ne!(again, refused, "a press that found the same thing is answered by the strip");
    assert!(again.ends_with(refused), "and what is missing is still said in full: {again:?}");
    s.press(cx, 2_000, CallPanelEvent::Retry);
    assert_eq!(lack_of(&s, cx).words, again, "the words that say it was looked at again are not said twice");
    assert!(nothing_was_listened_to(&s, cx));
    // The leave was given, and the language is the next thing: it is said as it is.
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.press(cx, 3_000, CallPanelEvent::Retry);
    let lack = lack_of(&s, cx);
    assert_eq!(lack.fix, Fix::Languages);
    assert!(lack.words.contains("Russian (Russia)") && !lack.words.contains(refused), "the new lack names the language, and says nothing of the old one: {}", lack.words);
}

#[gpui_kit::test]
fn a_person_who_turns_staying_on_this_mac_off_and_tries_again_is_sent_where_the_system_sends_them(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, true);
    assert_eq!(lack_of(&s, cx).fix, Fix::Languages);
    // What the strip offered beside the door of the system: Cursio's own settings, where this is the person's to turn off.
    s.o.shell.update(cx, |shell, _| shell.config.voice.on_device = false);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), None, "it is their own choice now, and the call begins");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

#[gpui_kit::test]
fn the_recognizer_chosen_on_this_computer_is_answered_before_a_mac_is_read_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, false);
    assert_eq!(lack_of(&s, cx).fix, Fix::Languages);
    s.o.shell.update(cx, |shell, _| shell.config.voice.recognizer = crate::config::VoiceRecognizer::Local);
    the_mac_says(&s, cx, Access::Ready, russian(true), true);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(lack_of(&s, cx), crate::voice::turns::local_lack(), "what was chosen is not answered by the system's recognizer, mended or not");
    assert!(nothing_was_listened_to(&s, cx));
}

// What the strip's button does where this macOS has not the pane that it opens: the step that the Settings' own buttons take (`settings_ui::open_system_pane`). The system is a stand-in that says what a test
// tells it to (`pretend_panes_not_taken`): nothing of the Mac that runs the test is opened, asked or listened to.

#[gpui_kit::test]
fn a_pane_that_opens_is_handed_over_once_and_nothing_follows_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, true);
    let _system = pretend_panes_not_taken(&[]);
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    assert_eq!(panes_handed(), [KEYBOARD_PANE], "the pane, and no System Settings after a pane that opened");
    assert_eq!(cx.opened_url().as_deref(), Some(KEYBOARD_PANE));
    assert!(nothing_was_listened_to(&s, cx), "nothing was asked of the system, opened or made");
}

#[gpui_kit::test]
fn a_language_pane_that_this_macos_has_not_is_followed_by_system_settings_itself_once_and_the_call_begins_when_it_is_mended(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, true);
    let lack = lack_of(&s, cx);
    let _system = pretend_panes_not_taken(&[KEYBOARD_PANE]);
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    assert_eq!(panes_handed(), [KEYBOARD_PANE, SETTINGS_ROOT], "the pane that is not there, and then System Settings itself");
    assert_eq!(cx.opened_url().as_deref(), Some(SETTINGS_ROOT), "System Settings itself reached the system's hand");
    assert_eq!(lack_of(&s, cx), lack, "the strip stays, for the person to come back to it and try again");
    assert!(nothing_was_listened_to(&s, cx), "the press asked nothing of the system and began nothing");
    // The person added the language there and says so: the call begins, as it does where the pane was there.
    the_mac_says(&s, cx, Access::Ready, russian(true), true);
    s.press(cx, 1_000, CallPanelEvent::Retry);
    assert_eq!(intro_of(&s, cx), None, "the call began");
    assert_eq!(panes_handed(), [KEYBOARD_PANE, SETTINGS_ROOT], "and nothing more was opened");
}

#[gpui_kit::test]
fn a_leave_pane_that_this_macos_has_not_is_followed_by_system_settings_itself_once(cx: &mut TestAppContext) {
    let refused = "The microphone is off for Cursio: turn it on in System Settings, Privacy & Security";
    let s = scene(cx, "Codex", true);
    the_mac_says(&s, cx, Access::Refused(refused.into()), russian(true), true);
    s.begin(cx, true);
    let _system = pretend_panes_not_taken(&[MICROPHONE_PANE]);
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    assert_eq!(panes_handed(), [MICROPHONE_PANE, SETTINGS_ROOT], "the pane of the leave that is off, and then System Settings itself");
    assert_eq!(cx.opened_url().as_deref(), Some(SETTINGS_ROOT));
    assert_eq!(lack_of(&s, cx).words, refused, "what is missing is said as it was");
    assert!(nothing_was_listened_to(&s, cx));
}

#[gpui_kit::test]
fn a_press_that_neither_its_pane_nor_system_settings_itself_answers_ends_after_the_two_and_the_strip_can_still_be_put_away(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    the_mac_says(&s, cx, Access::Ready, russian(false), true);
    s.begin(cx, true);
    let lack = lack_of(&s, cx);
    let _system = pretend_panes_not_taken(&[KEYBOARD_PANE, SETTINGS_ROOT]);
    s.press(cx, 300, CallPanelEvent::OpenAccess);
    assert_eq!(panes_handed(), [KEYBOARD_PANE, SETTINGS_ROOT], "the pane, then System Settings itself, and nothing after the two");
    assert_eq!(cx.opened_url(), None, "and the system took neither");
    s.press(cx, 400, CallPanelEvent::OpenAccess);
    assert_eq!(panes_handed(), [KEYBOARD_PANE, SETTINGS_ROOT, KEYBOARD_PANE, SETTINGS_ROOT], "a press again is the same two and never a loop of its own");
    assert_eq!(lack_of(&s, cx), lack, "the strip says what it said");
    assert!(nothing_was_listened_to(&s, cx), "nothing was asked of the system, opened or made");
    s.press(cx, 500, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the person put it away");
}
