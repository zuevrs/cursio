//! The roster of agents is read from the panes once for each frame that the window builds, and at every ask outside a frame.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// A window whose one tab has a pane that runs an agent, so that the roster has something to say.
fn one_agent(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "dsh", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("claude".to_string()));
        ws
    })
}

#[gpui_kit::test]
fn the_roster_asked_again_inside_a_frame_is_the_one_that_was_read(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_agent(cx);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let before = counted();
        let scope = ws.roster.open();
        let first = ws.agents(cx);
        let again = [ws.agents(cx), ws.agents(cx)];
        drop(scope);
        let after = counted();
        assert_eq!(after.read - before.read, 1, "the three asks of one frame read the panes once");
        assert_eq!(after.asked_in_frame - before.asked_in_frame, 3);
        assert_eq!(first.len(), 1, "the pane that runs an agent is in the roster, so that the asks have something to be alike in");
        assert!(again.iter().all(|roster| *roster == first), "every ask of the frame is given what the first one read");
    });
}

#[gpui_kit::test]
fn an_ask_outside_a_frame_reads_the_panes_and_sees_what_changed_since_the_one_before(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_agent(cx);
    cx.update(|cx| {
        {
            let ws = workspace.read(cx);
            let scope = ws.roster.open();
            assert_eq!(ws.agents(cx).len(), 1);
            drop(scope);
        }
        // The pane stops running its agent after the frame: a press or a timer that asks now is not told the roster that the frame had.
        workspace.update(cx, |ws, cx| ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("zsh".to_string())));
        let ws = workspace.read(cx);
        let before = counted();
        assert!(ws.agents(cx).is_empty(), "a roster asked for after a frame is read from the panes as they are");
        assert!(ws.agents(cx).is_empty());
        assert_eq!(counted().read - before.read, 2, "outside a frame every ask reads the panes");
    });
}

#[gpui_kit::test]
fn a_frame_that_ends_early_hands_nothing_on_to_the_next_one(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = one_agent(cx);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let scope = ws.roster.open();
        assert_eq!(ws.agents(cx).len(), 1);
        drop(scope);
        assert!(!ws.roster.is_open(), "a frame that ended is not open");
        let scope = ws.roster.open();
        let before = counted();
        assert_eq!(ws.agents(cx).len(), 1);
        assert_eq!(counted().read - before.read, 1, "the next frame reads the panes for itself");
        drop(scope);
    });
}

#[gpui_kit::test]
fn a_frame_that_is_drawn_reads_the_panes_for_the_roster_at_most_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_agent(cx);
    let before = counted();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let after = counted();
    assert!(after.asked_in_frame > before.asked_in_frame, "the frame asks for the roster, so that this test says something");
    assert!(after.read_in_frame - before.read_in_frame <= 1, "the bar, the heads and the lists of a frame are given one roster");
    cx.update(|cx| assert!(!workspace.read(cx).roster.is_open(), "the frame is over when the draw is"));
}
