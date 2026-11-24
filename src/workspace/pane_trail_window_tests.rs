//! Go to recent pane and Focus back, in the tab and in the window (`pane_trail.rs`): which pane the keyboard goes to for each of the four commands, that two
//! presses of Go to recent pane toggle, that Focus back goes one pane further for each press and that a move by hand ends the walk, that a command for the tab leaves
//! the other tabs alone, that a pane of another tab is gone to by bringing its tab forward, and the three ways in (the palette's command, the chord, the Window menu's
//! item). The order of the list itself is pinned without a window in `pane_trail.rs`. The window is GPUI's test platform and the panes are stand-ins.

use super::door_tests::tab_of;
use super::split_best_fit_tests::{Scene, open, settle};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, OwnedMenuItem, TestAppContext};

/// A window with the one tab of `panes` side by side, and the first frame drawn: the pane that has the keyboard from the start is noted by a frame, as in use.
fn start(cx: &mut TestAppContext, panes: &[PaneId]) -> Scene {
    let scene = open(cx, 1000.0, 700.0, panes);
    frame(cx, scene.1);
    scene
}

/// A frame is drawn after what a person did, as it is in use: the keyboard is noticed where it is, and the panes that had it are noted.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    settle(cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A second tab of the panes `ids`, after the one the window has.
fn add_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ids: &[PaneId]) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| tab_of(ws, ids, "other", window, cx))).expect("the window is open");
    frame(cx, handle);
}

/// What a person does: the keyboard goes to `pane` of the tab in front.
fn focus(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
    frame(cx, handle);
}

/// What a person does: the tab at `ix` comes to the front.
fn go_to_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, ix: usize) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.select_tab_at(ix, window, cx))).expect("the window is open");
    frame(cx, handle);
}

/// The command, run the way the palette runs it.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    frame(cx, handle);
}

/// The tab in front (by its place) and the pane that has the keyboard in it.
fn now(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

#[gpui_kit::test]
fn go_to_recent_pane_in_tab_takes_the_keyboard_to_the_pane_before_this_one_and_a_second_press_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2, 3]);
    focus(cx, handle, &workspace, 2);
    focus(cx, handle, &workspace, 3);
    run(cx, handle, &workspace, Command::GoToRecentPaneInTab);
    assert_eq!(now(cx, &workspace), (0, 2), "the pane that had the keyboard before pane 3");
    run(cx, handle, &workspace, Command::GoToRecentPaneInTab);
    assert_eq!(now(cx, &workspace), (0, 3), "two presses toggle between the last two panes");
}

#[gpui_kit::test]
fn go_to_recent_pane_crosses_to_the_other_tab_and_the_one_for_the_tab_stays_in_its_tab(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2, 3]);
    add_tab(cx, handle, &workspace, &[4, 5]);
    focus(cx, handle, &workspace, 2);
    go_to_tab(cx, handle, &workspace, 1);
    assert_eq!(now(cx, &workspace), (1, 4), "the second tab is in front with the keyboard in its first pane");
    // Pane 5 of this tab never had the keyboard, so the tab has no other pane to go back to: nothing moves.
    run(cx, handle, &workspace, Command::GoToRecentPaneInTab);
    assert_eq!(now(cx, &workspace), (1, 4), "the other tab's panes are not this command's");
    // The window's command goes to pane 2 of the first tab, bringing that tab forward, and the next press is back.
    run(cx, handle, &workspace, Command::GoToRecentPane);
    assert_eq!(now(cx, &workspace), (0, 2), "the pane of the other tab, with its tab brought forward");
    run(cx, handle, &workspace, Command::GoToRecentPane);
    assert_eq!(now(cx, &workspace), (1, 4), "and back across the tabs");
}

#[gpui_kit::test]
fn focus_back_goes_one_pane_further_for_each_press_and_a_move_by_hand_ends_the_walk(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2, 3, 4]);
    for pane in [2, 3, 4] {
        focus(cx, handle, &workspace, pane);
    }
    for expected in [3, 2, 1] {
        run(cx, handle, &workspace, Command::FocusBackInTab);
        assert_eq!(now(cx, &workspace), (0, expected), "one pane further back for each press");
    }
    run(cx, handle, &workspace, Command::FocusBackInTab);
    assert_eq!(now(cx, &workspace), (0, 1), "no pane had the keyboard before the first, so nothing moves");
    // The keyboard is put in pane 4 by hand: the walk is over, and Go to recent pane finds the pane the walk had come to.
    focus(cx, handle, &workspace, 4);
    run(cx, handle, &workspace, Command::GoToRecentPaneInTab);
    assert_eq!(now(cx, &workspace), (0, 1), "the pane at the end of the walk is the one before the pane in use");
}

#[gpui_kit::test]
fn focus_back_in_the_window_walks_through_the_tabs_and_the_one_for_the_tab_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2]);
    add_tab(cx, handle, &workspace, &[3, 4]);
    focus(cx, handle, &workspace, 2);
    go_to_tab(cx, handle, &workspace, 1);
    focus(cx, handle, &workspace, 4);
    // The panes had the keyboard in this order: 1, 2 (first tab), 3, 4 (second tab).
    run(cx, handle, &workspace, Command::FocusBackInWindow);
    assert_eq!(now(cx, &workspace), (1, 3));
    run(cx, handle, &workspace, Command::FocusBackInWindow);
    assert_eq!(now(cx, &workspace), (0, 2), "the second press went on through the list, into the first tab");
    run(cx, handle, &workspace, Command::FocusBackInWindow);
    assert_eq!(now(cx, &workspace), (0, 1));
    // The press for the tab begins a walk of its own from pane 1 and passes over the panes of the other tab: the newest pane of this tab that is not pane 1 is 2.
    run(cx, handle, &workspace, Command::FocusBackInTab);
    assert_eq!(now(cx, &workspace), (0, 2), "the other tab's panes are not this command's");
}

#[gpui_kit::test]
fn a_pane_that_is_asked_for_shows_again_when_another_pane_of_its_tab_was_zoomed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2, 3]);
    focus(cx, handle, &workspace, 2);
    focus(cx, handle, &workspace, 3);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.tabs[0].zoomed = Some(3)));
    run(cx, handle, &workspace, Command::GoToRecentPaneInTab);
    assert_eq!(now(cx, &workspace), (0, 2));
    assert!(cx.update(|cx| workspace.read(cx).tabs[0].zoomed.is_none()), "the zoom on pane 3 is let go of, as it is for a pane asked for from the rail");
}

#[gpui_kit::test]
fn the_palette_lists_each_command_only_while_there_is_a_pane_for_it_to_go_to(cx: &mut TestAppContext) {
    let offered = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| cx.update(|cx| (workspace.read(cx).trail_has_a_place(false), workspace.read(cx).trail_has_a_place(true)));
    let (_guard, handle, workspace) = start(cx, &[1, 2]);
    assert_eq!(offered(cx, &workspace), (false, false), "no other pane has had the keyboard");
    focus(cx, handle, &workspace, 2);
    assert_eq!(offered(cx, &workspace), (true, true), "pane 1 had it");
    add_tab(cx, handle, &workspace, &[3, 4]);
    go_to_tab(cx, handle, &workspace, 1);
    assert_eq!(offered(cx, &workspace), (true, false), "the window has panes to go back to, and the tab in front has none that had the keyboard before");
    for command in [Command::GoToRecentPane, Command::GoToRecentPaneInTab, Command::FocusBackInWindow, Command::FocusBackInTab] {
        assert!(Command::ALL.contains(&command), "{command:?} is a row of the palette");
        assert!(!command.opens_a_list(), "{command:?} runs at once");
    }
}

#[gpui_kit::test]
fn each_chord_runs_its_command_where_the_keyboard_is_in_a_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = start(cx, &[1, 2, 3]);
    focus(cx, handle, &workspace, 2);
    focus(cx, handle, &workspace, 3);
    cx.simulate_keystrokes(handle, "ctrl-cmd-r");
    frame(cx, handle);
    assert_eq!(now(cx, &workspace), (0, 2), "Go to recent pane");
    cx.simulate_keystrokes(handle, "ctrl-cmd-shift-r");
    frame(cx, handle);
    assert_eq!(now(cx, &workspace), (0, 3), "Go to recent pane in tab");
    cx.simulate_keystrokes(handle, "ctrl-cmd-b");
    frame(cx, handle);
    assert_eq!(now(cx, &workspace), (0, 2), "Focus back in window");
    cx.simulate_keystrokes(handle, "ctrl-cmd-shift-b");
    frame(cx, handle);
    assert_eq!(now(cx, &workspace), (0, 3), "Focus back in tab begins a walk of its own from pane 2: the pane before it in the list is 3");
}

#[gpui_kit::test]
fn the_window_menu_has_a_line_for_each_of_the_four_actions(cx: &mut TestAppContext) {
    let (_guard, _handle, _workspace) = open(cx, 1000.0, 700.0, &[1]);
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let window_menu = menus.iter().find(|menu| menu.name.as_ref() == "Window").expect("the Window menu");
    let actions: Vec<String> = window_menu
        .items
        .iter()
        .filter_map(|item| match item {
            OwnedMenuItem::Action { action, .. } => Some(action.name().to_string()),
            _ => None,
        })
        .collect();
    for name in ["GoToRecentPane", "GoToRecentPaneInTab", "FocusBackInWindow", "FocusBackInTab"] {
        assert!(actions.contains(&format!("cursio::{name}")), "{name} is a line of the Window menu: {actions:?}");
    }
}
