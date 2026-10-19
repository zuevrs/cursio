//! The note over the first tab that Start opened with no agent found (`Workspace::bare_tab_block`): one line and one action while the tab
//! holds no more than a prompt, gone for good once the tab was used, and never there over a tab that was started with an agent. A window
//! of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned), and the screen of the pane
//! is written to as the shell would.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::{drawn, window};
use super::*;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{AnyWindowHandle, TestAppContext};

const FIRST: PaneId = 41;

/// A window with one tab of one pane. With `bare` it is the tab that `open_first_tab_bare` marks (Start with no agent found); without it
/// it is the one that `open_tab_running` opens, which marks nothing (Start with an agent: its line is typed into the shell).
fn first_tab(cx: &mut TestAppContext, bare: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST], "first", window, cx);
        ws.active = 0;
        if bare {
            ws.bare_tab = Some(BareTab::new(FIRST));
        }
        ws
    })
}

/// What the shell writes on the screen of the pane: `bytes` as the terminal reads them.
fn shell_writes(cx: &mut TestAppContext, workspace: &Entity<Workspace>, bytes: &[u8]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&FIRST].terminal.clone();
        let term = terminal.read(cx).term.clone();
        Processor::<StdSyncHandler>::new().advance(&mut *term.lock(), bytes);
    });
}

/// The controls of the note that the window draws now: the line over the tab and its action.
fn names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut all = drawn(cx, handle, "bare-tab");
    all.extend(drawn(cx, handle, "state-first-tab"));
    all
}

#[gpui_kit::test]
fn a_first_tab_with_no_agent_says_so_once_and_goes_for_good_when_the_tab_is_used(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = first_tab(cx, true);
    // A prompt and nothing else: the line and its one action are over the empty place.
    let shown = names(cx, handle);
    assert!(shown.iter().any(|name| name == "bare-tab-install"), "no action to show how to install: {shown:?}");
    assert!(shown.iter().any(|name| name == "state-first-tab"), "no line over the tab: {shown:?}");

    // A prompt of two lines is still a prompt.
    shell_writes(cx, &workspace, b"~/code\r\n% ");
    assert!(names(cx, handle).iter().any(|name| name == "bare-tab-install"), "a prompt of two lines used the tab up");

    // The person runs something: what is on the screen is more than a prompt, and the note goes.
    shell_writes(cx, &workspace, b"ls\r\nREADME.md\r\nsrc\r\n% ");
    let after = names(cx, handle);
    assert!(after.is_empty(), "the tab was used and still says no agent was found: {after:?}");

    // It does not come back when the screen is cleared and shows a prompt again: it said its piece.
    shell_writes(cx, &workspace, b"\x1b[2J\x1b[H% ");
    let cleared = names(cx, handle);
    assert!(cleared.is_empty(), "the note came back over a tab that was used: {cleared:?}");
    cx.update(|cx| assert!(workspace.read(cx).bare_tab.as_ref().is_some_and(|bare| bare.used.get())));
}

#[gpui_kit::test]
fn a_first_tab_that_was_started_with_an_agent_never_says_no_agent_was_found(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = first_tab(cx, false);
    // The same bare screen as the tab above has at first: with an agent found nothing marked the tab, so nothing is said over it.
    assert!(names(cx, handle).is_empty(), "a tab with an agent says no agent was found: {:?}", names(cx, handle));
    shell_writes(cx, &workspace, b"~/code\r\n% ");
    assert!(names(cx, handle).is_empty(), "{:?}", names(cx, handle));
    cx.update(|cx| assert!(workspace.read(cx).bare_tab.is_none()));
}

#[gpui_kit::test]
fn the_note_is_over_the_first_tab_only_and_not_over_another_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST], "first", window, cx);
        tab_of(&mut ws, &[FIRST + 1], "second", window, cx);
        ws.active = 1;
        ws.bare_tab = Some(BareTab::new(FIRST));
        ws
    });
    // The second tab is the one in front, and the note is the first tab's: it is not drawn over the tab that is open.
    assert!(names(cx, handle).is_empty(), "{:?}", names(cx, handle));
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.bare_tab.as_ref().is_some_and(|bare| !bare.used.get()), "the first tab has not been used");
    });
}
