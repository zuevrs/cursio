//! A conversation that is listened to from the strip while the person has handed the screen to the app of the shared window (`shell/call/handed.rs`): the press of the strip's microphone is the person's
//! yes, it stands only while the hand-over and the strip do, and every end of it leaves the conversation standing still, with nothing open, and never gone on with by itself. The share, the strip and the
//! press are the test's own and the microphone is a stand-in: no screen, app or device is touched.

use super::*;
use crate::screen::attended::thread_name;
use crate::screen::attended_host::bridge::{Desktop, Ending, Press, Stage};
use crate::screen::attended_ui as share;
use crate::shell::strip_voice::Ask;
use std::sync::Arc;

/// The window is not the one in front, as the app counts that, until this is dropped: the person is in the app that the screen was handed to.
struct Away;

impl Away {
    fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// The share of a window of Notes that `thread` holds, going on, with the strip up and the screen handed to the app of the window.
fn handed(thread: &str) {
    crate::testkit::screen::attended_ui::reset();
    share::with(|strip| {
        let recipient = share::Recipient { agent: "Codex".to_string(), computer: None };
        let window = share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
        strip.apply(share::Event::Handed(true));
        strip.strip_is(true);
    });
}

fn thread_of(s: &Scene, cx: &mut TestAppContext) -> String {
    s.o.shell.read_with(cx, |shell, cx| thread_name(shell.local().read(cx).voice_chat_to_stop(PANE).expect("a Thread").entity_id().as_u64()))
}

/// Whether the strip's microphone is lit.
fn lit() -> bool {
    share::with(|strip| strip.live().is_some_and(|live| live.listening))
}

/// The person presses the strip's microphone, and the window answers it.
fn press_the_strip(s: &Scene, cx: &mut TestAppContext, thread: &str) -> Arc<Press> {
    let press = Press::new(thread, Arc::new(Desktop));
    let begun = press.clone();
    ask(cx, &s.o, move |shell, window, cx| shell.strip_voice(Ask::Begin(begun), window, cx));
    press
}

fn can_listen_from_the_strip(s: &Scene, cx: &mut TestAppContext, thread: &str) -> bool {
    let thread = thread.to_string();
    s.o.shell.read_with(cx, |shell, cx| shell.call_can_be_handed_to(&thread, cx))
}

#[gpui_kit::test]
fn a_press_of_the_strips_microphone_over_a_handed_screen_lets_a_hands_free_call_listen_from_there_and_not_a_moment_after_the_hand_over(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    // The person is in the other app: the conversation stands still, as it does when the window leaves the front, and nothing is open.
    s.at(cx, 1200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();

    // The press is the person's yes: the strip is lit, and the conversation listens from where the person is.
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 1400);
    assert_eq!(press.stage(), Stage::Open);
    assert!(lit(), "the strip says that it listens");
    assert_eq!(s.phase(cx), Phase::Listening);
    assert_eq!(s.mic.borrow().opened.len(), opened + 1, "the microphone was opened by the conversation, once");
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone()), "and no dictation of the Thread's own is begun beside it");

    // The app is not the one that has the keyboard any more: at the next beat nothing is listened to, the strip is dark, and nothing opens again by itself.
    let id = s.mic.borrow().last();
    share::with(|strip| strip.apply(share::Event::Handed(false)));
    s.at(cx, 1600);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
    s.at(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), opened + 1, "it does not listen again by itself, whatever the app does");
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
}

#[gpui_kit::test]
fn a_strip_that_is_gone_stops_what_is_listened_to_at_the_next_beat_with_no_word_from_anybody(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 1200);
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 1400);
    assert_eq!(s.phase(cx), Phase::Listening);

    // The app that draws the strip says it is gone, and the hand-over has not been told yet: what is heard is heard only while the strip is in sight.
    share::with(|strip| strip.strip_is(false));
    s.at(cx, 1600);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
}

#[gpui_kit::test]
fn the_same_press_in_a_push_to_talk_call_begins_the_persons_turn_and_the_next_press_ends_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 1000);
    assert!(s.mic.borrow().opened.is_empty(), "a conversation that is spoken to by a key listens to nothing until it is");

    let press = press_the_strip(&s, cx, &thread);
    assert_eq!(press.stage(), Stage::Open);
    assert!(lit());
    assert_eq!(s.mic.borrow().opened.len(), 1, "the person's turn began: the microphone was opened for it");

    // The second press turns the microphone off: the turn is over as it is when a key is let go, the strip is dark, and nothing opens again.
    ask(cx, &s.o, {
        let press = press.clone();
        move |shell, window, cx| shell.strip_voice(Ask::End(press, Ending::Finish), window, cx)
    });
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
    s.at(cx, 5000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "nothing is listened to after it");
}

#[gpui_kit::test]
fn nothing_is_listened_to_from_the_strip_unless_the_screen_is_handed_the_strip_is_up_and_the_thread_is_the_calls(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    crate::testkit::screen::attended_ui::reset();
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "nothing is shared");

    handed(&thread);
    assert!(can_listen_from_the_strip(&s, cx, &thread));
    assert!(!can_listen_from_the_strip(&s, cx, "another-thread"), "the share is the Thread's that holds it");

    share::with(|strip| strip.strip_is(false));
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "with no strip in sight there is nothing to press and nothing to see");
    share::with(|strip| {
        strip.strip_is(true);
        strip.apply(share::Event::Handed(false));
    });
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "a screen that was not handed to the app is a window that is not the person's to talk from");

    share::with(|strip| strip.apply(share::Event::Handed(true)));
    assert!(can_listen_from_the_strip(&s, cx, &thread));
    s.thread(cx, OTHER);
    s.go_to(cx, OTHER);
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "a conversation is tied to one Thread, and a press for another is not its yes");
}
