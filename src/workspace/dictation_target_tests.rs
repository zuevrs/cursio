//! Where the words of a dictation go at the window's level (`dictation_target.rs`): the pane the talk began in, and nowhere else. The words of a talk come seconds after the key was pressed; the
//! keyboard may be anywhere by then, and none of what was said may reach a pane it was not said for, a terminal least of all: no byte of it, a Return before everything. The window is GPUI's
//! test window over panes that no server knows; the programs of the panes are told what an agent tells, nothing runs, and the store of accounts is the test's own.

use super::dictation_bar_window_tests::a_conversation;
use super::dictation_target::Arrival;
use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::chat_ui::Dictated;
use crate::dictation::{Bar, Stage};
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) struct Scene {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) workspace: Entity<Workspace>,
    pub(super) shell: PaneId,
    pub(super) thread: PaneId,
}

/// One tab (`one`), a shell beside a Thread; the keyboard is in the Thread.
pub(super) fn scene(cx: &mut TestAppContext, base: PaneId) -> Scene {
    let (shell, thread) = (base + 1, base + 2);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell, thread], "one", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
        workspace.update(cx, |ws, _| {
            ws.active = 0;
            ws.tabs[0].focused = thread;
        });
    });
    cx.run_until_parked();
    Scene { _guard: guard, handle, workspace, shell, thread }
}

/// A second tab of a Thread beside a shell, named `name`, which the keyboard is not in.
pub(super) fn another_tab(cx: &mut TestAppContext, s: &Scene, base: PaneId, name: &str) -> [PaneId; 2] {
    let (shell, thread) = (base + 1, base + 2);
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| tab_of(ws, &[shell, thread], name, window, cx));
    })
    .unwrap();
    cx.update(|cx| {
        let terminal = s.workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    [shell, thread]
}

pub(super) fn say(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: words.into(), send: false }
}

/// Words that a send word ended: Return follows them.
pub(super) fn say_and_send(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: format!("{words} send"), send: true }
}

/// A talk begins with the keyboard where it is.
pub(super) fn begin(cx: &mut TestAppContext, s: &Scene, talk: u64) -> DictationSeat {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.dictation_begins(talk, window, cx))).unwrap().expect("the keyboard is in a pane")
}

/// The words come; `same_computer` is the window's word about the computer.
pub(super) fn arrive(cx: &mut TestAppContext, s: &Scene, seat: &DictationSeat, same_computer: bool, said: &Dictated) -> Arrival {
    let arrival = cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.dictation_arrives(seat, same_computer, said, window, cx))).unwrap();
    cx.run_until_parked();
    arrival
}

/// The person takes the keyboard to `pane`, in whichever tab it is.
pub(super) fn go_to(cx: &mut TestAppContext, s: &Scene, pane: PaneId) {
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| {
            ws.voice_show(pane, window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the Thread of `pane` has in its field.
pub(super) fn draft_of(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> String {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).draft(cx))
}

/// What the Thread of `pane` keeps over its field.
pub(super) fn kept_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).kept_dictation_for_test())
}

/// Everything that was asked of the terminal of `pane` to send, one entry for each call.
pub(super) fn bytes_of(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].terminal.read(cx).written_bytes())
}

/// All the terminals of the window, as text: what none of a talk's words may reach.
pub(super) fn everything_sent(cx: &mut TestAppContext, s: &Scene, panes: &[PaneId]) -> Vec<Vec<Vec<u8>>> {
    panes.iter().map(|pane| bytes_of(cx, s, *pane)).collect()
}

#[gpui_kit::test]
fn a_final_that_comes_after_the_keyboard_went_to_the_terminal_is_kept_in_the_thread_and_not_a_byte_of_it_reaches_the_terminal(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-terminal");
    let s = scene(cx, 71000);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    // The microphone is open and the person goes to the shell beside the Thread (the delayed final of a recognizer is exactly this).
    go_to(cx, &s, s.shell);
    let arrival = arrive(cx, &s, &seat, true, &say_and_send("fix the login"));
    assert_eq!(arrival, Arrival::Kept, "the words are for the Thread they were said for");
    assert_eq!(everything_sent(cx, &s, &panes), before, "no byte reached any terminal: the words were not typed, and Return was not pressed");
    assert_eq!(draft_of(cx, &s, s.thread), "", "and the field of the Thread is as it was");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login send"), "the Thread keeps them as they were said, for the person to put in");
}

#[gpui_kit::test]
fn the_same_phrase_without_a_move_of_the_keyboard_is_written_in_the_field_of_the_thread_and_sent_there(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-unchanged");
    let s = scene(cx, 71010);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    let arrival = arrive(cx, &s, &seat, true, &say("fix the login"));
    assert_eq!(arrival, Arrival::Typed);
    assert_eq!(draft_of(cx, &s, s.thread), "fix the login ", "the usual dictation: written at the caret, with a space for what is said next");
    assert_eq!(everything_sent(cx, &s, &panes), before, "and no terminal was told anything");
    assert_eq!(kept_in(cx, &s, s.thread), None);
}

#[gpui_kit::test]
fn the_keyboard_that_went_away_and_came_back_is_a_keyboard_that_left_and_the_words_are_kept(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-away-and-back");
    let s = scene(cx, 71020);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    go_to(cx, &s, s.shell);
    go_to(cx, &s, s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("fix the login")), Arrival::Kept, "the pane in front is the one it was, and the keyboard was away: that is not the same place");
    assert_eq!(everything_sent(cx, &s, &panes), before);
    assert_eq!(draft_of(cx, &s, s.thread), "");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login send"));
}

#[gpui_kit::test]
fn two_tabs_with_the_same_name_are_two_places_and_the_words_stay_in_the_thread_of_the_tab_they_were_said_in(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-same-names");
    let s = scene(cx, 71030);
    let [other_shell, other_thread] = another_tab(cx, &s, 71040, "one");
    let names = cx.update(|cx| s.workspace.read(cx).tabs.iter().map(|tab| tab.name.clone()).collect::<Vec<_>>());
    assert_eq!(names, [Some("one".to_string()), Some("one".to_string())], "the two tabs are called alike");
    let panes = [s.shell, s.thread, other_shell, other_thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    go_to(cx, &s, other_thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say("fix the login")), Arrival::Kept);
    assert_eq!(draft_of(cx, &s, other_thread), "", "the tab that is in front now, whose name is the same, has nothing written in it");
    assert_eq!(kept_in(cx, &s, other_thread), None, "and nothing kept");
    assert_eq!(draft_of(cx, &s, s.thread), "", "nor is it written in the Thread that the words were said for: the keyboard is not there");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login"), "it is kept there");
    assert_eq!(everything_sent(cx, &s, &panes), before);
}

#[gpui_kit::test]
fn a_thread_that_became_another_session_while_the_talk_went_on_is_not_the_thread_that_it_began_in_and_keeps_the_words(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-session");
    let s = scene(cx, 71050);
    let seat = begin(cx, &s, 1);
    cx.update(|cx| {
        let terminal = s.workspace.read(cx).panes[&s.thread].terminal.clone();
        let events = [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{}", s.thread), ready: true, session: Some("another-session".into()) },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("fix the login")), Arrival::Kept);
    assert_eq!(draft_of(cx, &s, s.thread), "");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login send"));
}

#[gpui_kit::test]
fn the_window_that_brought_another_computer_forward_is_a_window_the_words_are_not_written_in(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-computer");
    let s = scene(cx, 71060);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    assert_eq!(arrive(cx, &s, &seat, false, &say_and_send("fix the login")), Arrival::Kept);
    assert_eq!(draft_of(cx, &s, s.thread), "");
    assert_eq!(everything_sent(cx, &s, &panes), before);
}

#[gpui_kit::test]
fn a_thread_whose_terminal_is_shown_under_it_is_not_the_screen_the_words_were_said_for(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-form");
    let s = scene(cx, 71070);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    // The program's own screen comes up in place of the conversation (its key is one press away).
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.panes.get_mut(&s.thread).expect("the pane").chat_shown = false));
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("fix the login")), Arrival::Kept, "the words stay with the conversation");
    assert_eq!(everything_sent(cx, &s, &panes), before, "and the screen under it gets nothing, not even Return");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login send"));
}

#[gpui_kit::test]
fn a_talk_that_began_on_the_screen_of_a_program_types_there_while_nothing_changed_and_presses_return_for_a_send_word(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-explicit-terminal");
    let s = scene(cx, 71080);
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s, 1);
    let before = bytes_of(cx, &s, s.shell);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("run the tests")), Arrival::Sent);
    let after = bytes_of(cx, &s, s.shell);
    let typed: String = after[before.len()..].iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect();
    assert!(typed.contains("run the tests"), "the words are typed in the terminal of the shell: {typed:?}");
    assert!(typed.ends_with('\r'), "and Return follows, as the person asked: {typed:?}");
    assert_eq!(draft_of(cx, &s, s.thread), "", "the Thread beside it is not touched");
    assert_eq!(kept_in(cx, &s, s.thread), None);
}

// Mended to the new fact: the words of a talk that began on a screen used to be let go of (`Arrival::Gone`) when the keyboard had left it; they are now kept with that screen (`Arrival::Kept`,
// `screen_words.rs`). What is still so, and is asserted as it was: not a byte of them is typed anywhere, and the Thread that has the keyboard now is not made the place of words that were not said for it.
#[gpui_kit::test]
fn a_talk_that_began_on_a_screen_and_found_the_keyboard_in_the_thread_types_nowhere_and_keeps_the_words_with_that_screen(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-screen-left");
    let s = scene(cx, 71090);
    let panes = [s.shell, s.thread];
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    go_to(cx, &s, s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("rm -rf build")), Arrival::Kept, "the screen they were said for keeps them");
    assert_eq!(everything_sent(cx, &s, &panes), before, "nothing was typed in the shell and nothing in the Thread's terminal");
    assert_eq!((draft_of(cx, &s, s.thread), kept_in(cx, &s, s.thread)), (String::new(), None), "and the Thread that has the keyboard now was not made the place of words that were not said for it");
    assert_eq!(cx.update(|cx| s.workspace.read(cx).screen_words_for_test(s.shell)).as_deref(), Some("rm -rf build"), "they wait over the screen of the shell, without the send word that Return was asked for");
}

#[gpui_kit::test]
fn a_pane_that_was_closed_while_the_talk_went_on_has_no_words_and_nothing_else_gets_them(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-closed");
    let s = scene(cx, 71100);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.close_pane_of_test(s.thread, window, cx))).unwrap();
    cx.run_until_parked();
    let arrival = arrive(cx, &s, &seat, true, &say_and_send("fix the login"));
    assert_eq!(arrival, Arrival::Gone, "the pane is gone");
    let shell_after = bytes_of(cx, &s, s.shell);
    assert_eq!(shell_after, before[0], "the pane that is left got nothing: no word and no Return");
}

#[gpui_kit::test]
fn the_strip_that_shows_the_talk_stays_with_the_thread_where_it_began_while_the_keyboard_goes_elsewhere(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-strip");
    let s = scene(cx, 71110);
    let [_, other_thread] = another_tab(cx, &s, 71120, "two");
    let seat = begin(cx, &s, 1);
    let bar = Bar { stage: Stage::Listening, words: "fix the login".into(), levels: vec![0.3, 0.6] };
    let shown_in = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).dictation().cloned());
    go_to(cx, &s, other_thread);
    cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.dictation_bar_at(Some(bar.clone()), Some(&seat), cx)));
    assert_eq!(shown_in(cx, s.thread), Some(bar.clone()), "the strip is over the field of the Thread where the talk began");
    assert_eq!(shown_in(cx, other_thread), None, "and not over the field of the Thread that has the keyboard");
    cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.dictation_bar_at(None, Some(&seat), cx)));
    assert_eq!((shown_in(cx, s.thread), shown_in(cx, other_thread)), (None, None), "it goes when the talk does");
}

#[gpui_kit::test]
fn a_talk_that_ends_with_no_words_lets_go_of_its_place_and_late_words_for_it_are_nobodys(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-target-cancel");
    let s = scene(cx, 71130);
    let panes = [s.shell, s.thread];
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &panes);
    cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.dictation_ends(&seat, cx)));
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("fix the login")), Arrival::Gone, "a recognizer that was cancelled and says its last words later is not heard");
    assert_eq!(everything_sent(cx, &s, &panes), before);
    assert_eq!((draft_of(cx, &s, s.thread), kept_in(cx, &s, s.thread)), (String::new(), None));
}
