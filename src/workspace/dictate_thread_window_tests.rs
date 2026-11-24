//! What is dictated goes where the person is looking (b3844, b3888, `Workspace::dictate`): into the field of the Thread when a Thread is the pane in front, and into the terminal of the pane otherwise.

use super::dictation_bar_window_tests::a_conversation;
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// One tab, a shell beside a Thread; the keyboard is in the Thread.
fn a_thread_beside_a_shell(cx: &mut TestAppContext, base: PaneId) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, [PaneId; 2]) {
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
    (guard, handle, workspace, [shell, thread])
}

/// Someone says `words`.
fn say(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, words: &str) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.dictate(words, false, window, cx))).expect("the window is open");
}

/// What the Thread has in its field.
fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, thread: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&thread].chat.as_ref().expect("the Thread").read(cx).draft(cx))
}

/// What the terminal of the pane was asked to send, as text.
fn typed_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).written_bytes().iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect::<String>()
    })
}

#[gpui_kit::test]
fn what_is_dictated_goes_to_the_field_of_the_thread_in_front_and_to_the_terminal_of_any_other_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, [shell, thread]) = a_thread_beside_a_shell(cx, 70210);
    let (shell_before, thread_before) = (typed_in(cx, &workspace, shell), typed_in(cx, &workspace, thread));
    // The Thread is in front: the words are written in its field, and the terminal that is hidden under it is told nothing.
    say(cx, handle, &workspace, "fix the login");
    assert!(draft_of(cx, &workspace, thread).contains("fix the login"), "the words are in the draft of the Thread: {:?}", draft_of(cx, &workspace, thread));
    assert_eq!(typed_in(cx, &workspace, thread), thread_before, "the terminal under the Thread got nothing");
    assert_eq!(typed_in(cx, &workspace, shell), shell_before, "and neither did the pane beside it");
    // The keyboard is in the shell: the words are typed into its terminal, and the field of the Thread is as it was.
    let draft = draft_of(cx, &workspace, thread);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].focused = shell));
    say(cx, handle, &workspace, "and run the tests");
    assert!(typed_in(cx, &workspace, shell).contains("and run the tests"), "the words are typed in the terminal of the shell: {:?}", typed_in(cx, &workspace, shell));
    assert_eq!(draft_of(cx, &workspace, thread), draft, "the field of the Thread is as it was");
}
