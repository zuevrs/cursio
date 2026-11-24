//! The window's answer to a key that runs several commands (b3659; `key_commands.rs`): the entry is looked up by the place its key carries, and its commands
//! run in the order of the file, each when the pane that has the keyboard is up and two frames after the one before it at the soonest. GPUI's test window and the app's own key map, bound with what a file says.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// Two entries with the same two commands in the other order, on two keys that nothing else has.
const FILE: &str = "[[key_commands]]\nkeys = \"alt-cmd-y\"\ncommands = [\"previous-tab\", \"move-tab-right\"]\n\n\
                    [[key_commands]]\nkeys = \"alt-cmd-u\"\ncommands = [\"move-tab-right\", \"previous-tab\"]\n";

/// A window with one tab for each of `panes` (ids), the one at `front` in front, drawn once, and the keys of the app bound with what `file` says.
fn open(cx: &mut TestAppContext, file: &str, panes: &[PaneId], front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let keys = crate::config::Config::parse(file).expect("a config").keys;
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys_with(cx, &keys);
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The frames of the window while the commands of an entry go out, as the platform's loop makes them: what was asked for the next frame is done first, and then the
/// window is drawn. A command goes two frames after the one before it at the soonest, so that it finds drawn what that one changed (`keymap::run_commands::send`); the panes of these tabs are up.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) {
    for _ in 0..count {
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
        })
        .expect("the window is open");
        settle(cx, handle);
    }
}

/// The panes of the tabs in their order, and the place of the one in front.
fn order(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Vec<PaneId>, usize) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tabs.iter().map(|tab| tab.focused).collect(), ws.active)
    })
}

#[gpui_kit::test]
fn a_key_runs_the_commands_of_its_entry_in_the_order_of_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, FILE, &[1, 2, 3], 2);
    cx.simulate_keystrokes(handle, "alt-cmd-y");
    frames(cx, handle, 4);
    // Previous tab puts the middle tab in front, and Move tab right takes THAT one past the last: the second command found the window as the first left it.
    assert_eq!(order(cx, &view), (vec![1, 3, 2], 2));
}

#[gpui_kit::test]
fn the_same_commands_in_the_other_order_come_to_another_result(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, FILE, &[1, 2, 3], 2);
    cx.simulate_keystrokes(handle, "alt-cmd-u");
    frames(cx, handle, 4);
    // The last tab cannot go to the right, so the first command does nothing, as its key would, and the second still goes.
    assert_eq!(order(cx, &view), (vec![1, 2, 3], 1));
}

#[gpui_kit::test]
fn a_key_of_an_entry_that_the_file_no_longer_has_runs_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, FILE, &[1, 2, 3], 2);
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::RunKeyCommands(7)), cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 2, 3], 2), "the place is not in the list, so nothing is run");
}

#[gpui_kit::test]
fn a_file_that_has_no_entries_binds_no_such_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "", &[1, 2, 3], 2);
    cx.simulate_keystrokes(handle, "alt-cmd-y");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 2, 3], 2), "nothing is bound to the key");
}
