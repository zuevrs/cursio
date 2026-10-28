//! What the random walk over the window's model (`model_walk_tests`) found, each fault cut down by hand to the steps that make it. A test
//! here is red on the code that had the fault and green on the code that mends it, and it names the seed and the step where the walk first
//! met the fault. The window is a stand-in (`quiet_workspace`, `tab_of`): nothing is spawned, and the checks are the walk's own (`sound`).

use super::door_tests::{quiet_workspace, tab_of};
use super::model_walk_tests::{Step, replay, sound};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The faults of the walk's checks, said as one text, for an `assert!` that shows them.
fn said(faults: &[String]) -> String {
    faults.join("\n")
}

/// A window with one tab of the stand-in panes `ids` in a row, the keyboard in the first, drawn once.
fn a_tab_of(cx: &mut TestAppContext, ids: &'static [PaneId]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let opened = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, ids, "walk", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(opened.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    opened
}

/// Runs `f` on the window, then draws a frame (a carried pane is dropped on what the last frame drew).
fn does(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| f(ws, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_walk_that_is_given_runs_and_finds_a_sound_window_sound(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let faults = replay(cx, 9000, &[Step::Command(Command::NewTab), Step::Command(Command::SplitRight), Step::Command(Command::ClosePane)]);
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// Seed 7, step 346 of the walk: a tab zoomed on one pane, with a float over it. The float is carried over the middle of the zoomed pane and
/// dropped: the two change places and the keyboard goes with the float, but the zoom stayed on the pane, so the keyboard was in a pane that
/// the tab does not draw (`panes.rs`, the focus of a tiled pane that is not the zoomed one ends the zoom, and so must a drop).
#[gpui_kit::test]
fn a_float_dropped_over_the_zoomed_pane_does_not_leave_the_keyboard_in_a_pane_that_is_not_drawn(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, handle, view) = a_tab_of(cx, &[1, 2, 3]);
    does(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 3;
        ws.run_command(Command::PopOutPane, window, cx);
        ws.toggle_zoom(1, window, cx);
    });
    does(cx, handle, &view, |ws, window, cx| ws.drop_pane_on_swap(3, 1, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// The same, with the float carried against the edge of the zoomed pane.
#[gpui_kit::test]
fn a_float_dropped_against_the_edge_of_the_zoomed_pane_does_not_leave_the_keyboard_in_a_pane_that_is_not_drawn(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, handle, view) = a_tab_of(cx, &[1, 2, 3]);
    does(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 3;
        ws.run_command(Command::PopOutPane, window, cx);
        ws.toggle_zoom(1, window, cx);
    });
    does(cx, handle, &view, |ws, window, cx| ws.drop_pane_on_edge(3, 1, crate::layout::Side::Left, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}

/// A float of a zoomed tab, with the keyboard in it, carried to another tab on the strip: the tab it leaves is still zoomed, and the
/// keyboard, which was in the float, must be in the pane that is drawn.
#[gpui_kit::test]
fn a_float_carried_out_of_a_zoomed_tab_leaves_the_keyboard_in_the_zoomed_pane(cx: &mut TestAppContext) {
    use crate::palette::Command;
    let (_guard, handle, view) = a_tab_of(cx, &[1, 2, 3]);
    does(cx, handle, &view, |ws, window, cx| {
        tab_of(ws, &[4], "other", window, cx);
        ws.select_tab_at(0, window, cx);
        ws.tabs[0].focused = 3;
        ws.run_command(Command::PopOutPane, window, cx);
        ws.toggle_zoom(1, window, cx);
        ws.tabs[0].focused = 3;
    });
    does(cx, handle, &view, |ws, window, cx| ws.drop_pane_on_tab(3, 1, window, cx));
    let faults = view.read_with(cx, |ws, _| sound(ws));
    assert!(faults.is_empty(), "{}", said(&faults));
}
