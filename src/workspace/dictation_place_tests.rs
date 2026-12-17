//! Whether the place that a talk's words were for is there still (`Workspace::dictation_place_holds`), which is what the sound of a talk that failed is held for: the tab and the pane that the talk began
//! in and the Thread that was in it, the same agent and session on the same account. What the keyboard does meanwhile, and which tab is in front, are no change of the place; the pane or its tab
//! closing, another session or another account, and a talk that began on a program's screen are. The window is GPUI's test window over panes that no server knows, nothing runs, and the store
//! of accounts is the test's own.

use super::dictation_bar_window_tests::a_conversation;
use super::door_tests::{quiet_workspace, tab_of};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::sessions::Product;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    workspace: Entity<Workspace>,
    shell: PaneId,
    thread: PaneId,
}

/// One tab (`one`), a shell beside a Thread; the keyboard is in the Thread.
fn scene(cx: &mut TestAppContext, base: PaneId) -> Scene {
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

/// A second tab of a Thread beside a shell, which the keyboard is not in.
fn another_tab(cx: &mut TestAppContext, s: &Scene, base: PaneId) -> [PaneId; 2] {
    let (shell, thread) = (base + 1, base + 2);
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| tab_of(ws, &[shell, thread], "two", window, cx));
    })
    .unwrap();
    cx.update(|cx| {
        let terminal = s.workspace.read(cx).panes[&thread].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&a_conversation(thread), cx));
    });
    cx.run_until_parked();
    [shell, thread]
}

/// A talk begins with the keyboard where it is.
fn begin(cx: &mut TestAppContext, s: &Scene) -> DictationSeat {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.dictation_begins(1, window, cx))).unwrap().expect("the keyboard is in a pane")
}

/// The person takes the keyboard to `pane`, in whichever tab it is.
fn go_to(cx: &mut TestAppContext, s: &Scene, pane: PaneId) {
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| {
            ws.voice_show(pane, window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn close(cx: &mut TestAppContext, s: &Scene, pane: PaneId) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.close_pane_of_test(pane, window, cx))).unwrap();
    cx.run_until_parked();
}

fn holds(cx: &mut TestAppContext, s: &Scene, seat: &DictationSeat) -> bool {
    cx.update(|cx| s.workspace.read(cx).dictation_place_holds(seat, cx))
}

#[gpui_kit::test]
fn the_place_holds_while_its_pane_and_thread_stand_whatever_the_keyboard_the_tab_in_front_or_the_view_does(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-place-holds");
    let s = scene(cx, 72000);
    let seat = begin(cx, &s);
    assert!(holds(cx, &s, &seat), "the keyboard is in the Thread it began in");
    go_to(cx, &s, s.shell);
    assert!(holds(cx, &s, &seat), "the keyboard went to the shell beside it");
    let [_, other] = another_tab(cx, &s, 72010);
    go_to(cx, &s, other);
    assert!(holds(cx, &s, &seat), "another tab is in front: the tab of the talk is there, behind it");
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.panes.get_mut(&s.thread).expect("the pane").chat_shown = false));
    assert!(holds(cx, &s, &seat), "the program's own screen is shown under the Thread: it is the same Thread, and the words are kept in it");
}

#[gpui_kit::test]
fn a_pane_or_a_tab_that_was_closed_is_no_place_for_anything(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-place-closed");
    let s = scene(cx, 72020);
    let seat = begin(cx, &s);
    close(cx, &s, s.thread);
    assert!(!holds(cx, &s, &seat), "the pane is closed, and the shell that is left of the tab is not the Thread");
    // A tab whose every pane is closed.
    let [shell, thread] = another_tab(cx, &s, 72030);
    go_to(cx, &s, thread);
    let seat = begin(cx, &s);
    assert!(holds(cx, &s, &seat));
    close(cx, &s, thread);
    close(cx, &s, shell);
    assert!(!holds(cx, &s, &seat), "the tab of the talk is gone");
}

#[gpui_kit::test]
fn a_thread_whose_agent_took_another_account_is_not_the_one_the_talk_began_in(cx: &mut TestAppContext) {
    let store = crate::testkit::scratch::fresh("dictation-place-account");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&store);
    let s = scene(cx, 72040);
    let seat = begin(cx, &s);
    assert!(holds(cx, &s, &seat));
    // The account that the agent runs on changes (one was made and put in use): the sound that was held for the Thread on the account it had is not held for this.
    let now = crate::limits::now();
    crate::accounts::add_in(&store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::use_profile_in(&store, Product::Claude, "alpha", now).unwrap();
    assert!(!holds(cx, &s, &seat), "another account");
}

#[gpui_kit::test]
fn a_thread_that_became_another_session_is_not_the_one_the_talk_began_in(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-place-session");
    let s = scene(cx, 72050);
    let seat = begin(cx, &s);
    assert!(holds(cx, &s, &seat));
    cx.update(|cx| {
        let terminal = s.workspace.read(cx).panes[&s.thread].terminal.clone();
        let events = [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{}", s.thread), ready: true, session: Some("another-session".into()) },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    assert!(!holds(cx, &s, &seat), "another session");
}

#[gpui_kit::test]
fn a_talk_that_began_on_the_screen_of_a_program_has_no_thread_to_hold_anything_for(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-place-screen");
    let s = scene(cx, 72060);
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s);
    assert!(!holds(cx, &s, &seat), "a shell has no strip to say Retry in, so no sound is held for it");
}
