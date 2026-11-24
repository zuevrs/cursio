//! The key that opens the list of branches (Option-Command-.) and the row of the palette that stands for it: the Changes panel is shown and the list opens in it with the
//! keyboard in its field, from wherever the keyboard was; a second press keeps the list and takes the keyboard back to its field, and Escape puts it away. The window is GPUI's
//! test platform with the app's own keys; the project is a folder that is a git repository with nothing in it, which is all the list needs to open (what it lists is read out of the way of the window).

use super::card::View;
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::palette::Command;
use crate::testkit::scratch::Scratch;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Makes the folder a git repository with nothing in it: the list of branches is drawn in the foot of the Changes panel, and the panel of a folder that is no repository (the button that starts one,
/// b3402) has no foot, so a picker opened there would stand unseen and Escape would not reach it.
fn repository(root: &Path) {
    let mut git = std::process::Command::new("git");
    crate::testkit::git::hermetic(&mut git).args(["init", "-q"]).current_dir(root);
    assert!(git.status().expect("git is there").success(), "the folder is made a repository");
}

/// A window with one tab of one stand-in pane that has the keyboard, and the tree of `root` in the Files panel when there is a root; the keys are the app's own.
pub(super) fn open(cx: &mut TestAppContext, root: Option<&Path>) -> Opened {
    let root = root.map(Path::to_path_buf);
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws.files.tree = root.map(crate::files::Tree::new);
        // The panel follows the folder of the pane that has the keyboard, and a tree that a test sets is another folder's: it is said to be read for this pane already (as the other window tests of the panel do).
        ws.files.following = ws.current_directory(cx);
        ws
    });
    settle(cx, handle);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(1, window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// Whether the list is open, and whether the keyboard is in the field that finds a branch.
pub(super) fn picker(cx: &mut TestAppContext, opened: &Opened) -> (bool, bool) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| {
        let ws = view.read(cx);
        match ws.files.card.ship.branch_menu.as_ref() {
            Some(menu) => (true, menu.query.read(cx).focus.is_focused(window)),
            None => (false, false),
        }
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn option_command_dot_shows_the_changes_panel_and_opens_the_list_of_branches_with_the_keyboard_in_its_field(cx: &mut TestAppContext) {
    let scratch = Scratch::new("branch-picker-key");
    let root = scratch.create().to_path_buf();
    repository(&root);
    let opened = open(cx, Some(&root));
    // The Files panel is on its first view and the list is shut.
    opened.2.update(cx, |ws, _| ws.files.card.view = View::Files);
    assert_eq!(picker(cx, &opened), (false, false), "nothing is open to begin with");

    press(cx, opened.1, "alt-cmd-.");
    assert!(opened.2.read_with(cx, |ws, _| ws.files.open), "the panel is shown");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.files.card.view), View::Changes, "it is shown on the Changes view");
    assert_eq!(picker(cx, &opened), (true, true), "the list is open and the keyboard is in its field");

    // A second press does not put the list away (the first toggles, this opens): the keyboard stays in the field.
    press(cx, opened.1, "alt-cmd-.");
    assert_eq!(picker(cx, &opened), (true, true), "a second press leaves the list open, with the keyboard in its field");

    // From the pane again (the keyboard taken out of the field) the key opens the list with the keyboard in its field.
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.focus_pane(1, window, cx))).expect("the window is open");
    settle(cx, opened.1);
    press(cx, opened.1, "alt-cmd-.");
    assert_eq!(picker(cx, &opened), (true, true), "the key opens the list from the pane, with the keyboard in its field");

    press(cx, opened.1, "escape");
    assert!(!picker(cx, &opened).0, "Escape puts the list away");
}

#[gpui_kit::test]
fn the_row_of_the_palette_opens_the_same_list_and_is_listed_only_where_the_panel_has_a_project(cx: &mut TestAppContext) {
    let listed = |cx: &mut TestAppContext, opened: &Opened| {
        opened.2.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| entry.choice == crate::palette::Choice::Command(Command::OpenBranchPicker)))
    };
    let bare = open(cx, None);
    assert!(!listed(cx, &bare), "no project, no row");
    press(cx, bare.1, "alt-cmd-.");
    assert_eq!(picker(cx, &bare), (false, false), "and the key opens nothing");
    // One window at a time: the lock of the windows is taken again by the next `open`, so the first is let go of before it.
    drop(bare);

    let scratch = Scratch::new("branch-picker-row");
    let root = scratch.create().to_path_buf();
    repository(&root);
    let with_project = open(cx, Some(&root));
    assert!(listed(cx, &with_project), "the row is there once the panel has a project");
    assert_eq!(Command::OpenBranchPicker.key_id(), Some("open-branch-picker"));
    assert_eq!(Command::OpenBranchPicker.shortcut(), Some("\u{2325}\u{2318}."));
    let (_, handle, view) = &with_project;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::OpenBranchPicker, window, cx))).expect("the window is open");
    settle(cx, *handle);
    assert_eq!(picker(cx, &with_project), (true, true), "the row does what the key does");
}
