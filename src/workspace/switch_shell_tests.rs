//! The window's look at the shell that starts the agent of a pane on the clock (`Workspace::look_at_shell`, `ShellLook`): the notes of the server are asked
//! for by their size at each look and read only when they have grown, until they have said whether the shell was slow; a shell that was slow is told to the
//! pane, which the card of the start says (`cards::SLOW_SHELL`). The notes are real files of the test's own pane numbers; nothing is spawned.

use super::*;
use crate::switch_timeline::{Clock, Stage, Way};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab and one pane in it, `pane`: a stand-in that no server knows and that runs nothing.
fn scene(cx: &mut TestAppContext, pane: PaneId) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// Runs `run` on the workspace of the scene, in its window.
fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

#[test]
fn the_notes_are_read_when_they_have_grown_and_until_they_have_said_it() {
    let mut look = ShellLook::default();
    assert!(!look.is_to_read(0), "no notes yet: a size of nothing is asked for again at each look and read never");
    assert!(look.is_to_read(60), "the first note came");
    assert!(!look.is_to_read(60), "and nothing was added since");
    assert!(look.is_to_read(120), "the adapter's notes grew the file, which says nothing of the shell");
    assert_eq!(look.heard(None), None);
    assert!(look.is_to_read(180), "so it is read again when it grows again");
    assert_eq!(look.heard(Some(false)), Some(false), "a shell that was not slow is said once");
    assert!(!look.is_to_read(400), "and the notes are never read again for this start");
    let mut slow = ShellLook::default();
    assert!(slow.is_to_read(90));
    assert_eq!(slow.heard(Some(true)), Some(true));
    assert!(!slow.is_to_read(500));
}

#[gpui_kit::test]
fn the_window_tells_the_pane_that_its_shell_was_slow_once_the_server_has_noted_it(cx: &mut TestAppContext) {
    // A pane number of this test's own: the notes are a file of it in the folder that the test process has.
    let pane = 4251;
    let (guard, handle, workspace) = scene(cx, pane);
    let pressed = Instant::now();
    with(cx, handle, &workspace, |ws, _, cx| {
        let clock = Clock::press(Way::NewThread, "claude", switch_timeline::unix_ms());
        GOING.with(|all| all.borrow_mut().insert(pane, Going { clock, pressed, local: true, shell: ShellLook::default() }));
        ws.look_at_shell(pane, cx);
        assert!(!ws.panes[&pane].terminal.read(cx).slow_shell(), "nothing is noted: the shell is not said to be slow");
        // The server noted a shell that was still starting when the wait for it ended.
        let unix = switch_timeline::unix_ms();
        switch_timeline::notes(pane, &[(Stage::ShellSlow, unix), (Stage::LineTyped, unix + 8)]);
        ws.look_at_shell(pane, cx);
        assert!(ws.panes[&pane].terminal.read(cx).slow_shell(), "the notes said so, and the pane knows");
        GOING.with(|all| {
            assert!(all.borrow()[&pane].shell.said, "and the window does not read them again for this start");
            all.borrow_mut().remove(&pane);
        });
    });
    switch_timeline::take(pane);
    drop(guard);
}

#[gpui_kit::test]
fn a_shell_that_was_not_slow_and_a_pane_of_another_computer_are_not_said_to_be_slow(cx: &mut TestAppContext) {
    let (up, far) = (4252, 4253);
    let (guard, handle, workspace) = scene(cx, up);
    let pressed = Instant::now();
    with(cx, handle, &workspace, |ws, _, cx| {
        let unix = switch_timeline::unix_ms();
        switch_timeline::notes(up, &[(Stage::ShellUp, unix), (Stage::LineTyped, unix + 8)]);
        // A pane of another computer has the same number as a local pane that was slow: its notes are not read here.
        switch_timeline::notes(far, &[(Stage::ShellSlow, unix), (Stage::LineTyped, unix + 8)]);
        GOING.with(|all| {
            let mut all = all.borrow_mut();
            all.insert(up, Going { clock: Clock::press(Way::NewThread, "claude", unix), pressed, local: true, shell: ShellLook::default() });
            all.insert(far, Going { clock: Clock::press(Way::NewThread, "claude", unix), pressed, local: false, shell: ShellLook::default() });
        });
        ws.look_at_shell(up, cx);
        ws.look_at_shell(far, cx);
        assert!(!ws.panes[&up].terminal.read(cx).slow_shell(), "a shell that came up in time says nothing");
        GOING.with(|all| {
            assert!(all.borrow()[&up].shell.said, "it was read and is said");
            assert!(!all.borrow()[&far].shell.said, "and the other computer's pane was not read at all");
            all.borrow_mut().clear();
        });
    });
    switch_timeline::take(up);
    switch_timeline::take(far);
    drop(guard);
}
