//! Escape with more than one thing open: each press puts away what is on top and nothing under it, and the keyboard is back in what is under, so the next press is heard
//! there. A line that waits for an answer (`notice_asking`: the clone that can be stopped, the worktree that is still there) has Esc wherever the keyboard is, for a pane takes every
//! key and would never see it (`listen_for_escape`); so the window must give the first Esc to whatever stands over the window and has the keyboard, and the line the second. Each layer
//! here is put up the way a person puts it up: the line by what the window does when a repository is opened by its address, the Sessions panel by its key (`⌥⌘S`), its menu by `⇧F10`,
//! the palette by its key, and the change and the file that are looked at by what a press on their row calls (`card_peek`, `preview_open`).

use super::super::panel_foot_tests::Scaled;
use super::super::scene_tests::{keyboard, press, scene};
use super::super::scrim_keyboard_tests::{back_to_the_pane, drawn};
use super::session_archive_tests::{panel, past, settle};
use super::*;
use crate::disk::Change;
use crate::workspace::notice::Action;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The line that waits, put up as the window puts it up while a clone runs: it has a button and stays until it is answered.
fn ask_to_stop_a_clone(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.notice_asking("Cloning example", Action::CancelClone(crate::gitops::clone::Cancel::default()), window, cx))
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the line that waits is up.
fn waits(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).notices.waits())
}

/// A change over the panes, put up as a press on its row puts it up: a folder that git does not know, which says so and reads nothing away from the window. It has the keyboard.
fn look_at_a_change(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.card_peek(Change { path: "notes/".to_string(), mark: files::Mark::Untracked, from: None }, None, window, cx))
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
}

/// A file of the project over the panes, put up as a press on its row puts it up. It has the keyboard.
fn look_at_a_file(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let root = ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()).expect("the stand-in tree");
            ws.preview_open(&root.join("a.rs"), window, cx)
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_menu_of_a_session_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let list = vec![past("escape-1", "Fix the loader", 30), past("escape-2", "Write the changelog", 90)];
    let (_guard, handle, workspace) = panel(cx, 244.0, list);
    settle(cx, handle);
    ask_to_stop_a_clone(cx, handle, &workspace);
    // What the key of the Sessions (`⌥⌘S`) does, and a Down from the filter: the keyboard goes to the rows of the group.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.focus_sessions_panel(window, cx);
            ws.focus_session_rows(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    let at = keyboard(cx, handle, &workspace);
    assert_eq!(at.stop.as_deref(), Some("sessions-list"), "the key does not put the keyboard in the list of sessions: {at:?}");
    // No pane of this window runs an agent, so the first row is a session that is over, and its menu is the one that opens.
    press(cx, handle, "shift-f10");
    let menu = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).files.card.has_menu());
    assert!(menu(cx), "the key does not open the menu of the row that is picked");
    assert!(waits(cx, &workspace), "the line that waits went when the menu opened");

    press(cx, handle, "escape");
    assert!(!menu(cx), "the first Escape did not put the menu away (the line that waits took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the menu");
    let at = keyboard(cx, handle, &workspace);
    assert_eq!(at.stop.as_deref(), Some("sessions-list"), "the menu is away and the keyboard is not back in the list of sessions: {at:?}");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape does not put the line away");
    let at = keyboard(cx, handle, &workspace);
    assert_eq!(at.stop.as_deref(), Some("sessions-list"), "the line that waits is away and the keyboard left the list of sessions: {at:?}");
}

#[gpui_kit::test]
fn the_palette_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    press(cx, handle, "cmd-shift-p");
    let stands = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).palette.is_some());
    assert!(stands(cx), "the key does not open the palette");
    assert!(waits(cx, &workspace), "the line that waits went when the palette opened");

    press(cx, handle, "escape");
    assert!(!stands(cx), "the first Escape did not put the palette away (the line that waits took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the palette");
    let at = keyboard(cx, handle, &workspace);
    assert!(at.in_pane, "the palette is away and the keyboard is not back in the pane: {at:?}");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape does not put the line away");
}

#[gpui_kit::test]
fn a_change_that_is_looked_at_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    look_at_a_change(cx, handle, &workspace);
    let stands = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).card_peeking());
    assert!(stands(cx), "the change is not looked at");
    assert!(waits(cx, &workspace), "the line that waits went when the change was looked at");

    press(cx, handle, "escape");
    assert!(!stands(cx), "the first Escape did not put the change away (the line that waits took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the change");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape does not put the line away");
}

#[gpui_kit::test]
fn a_change_that_stands_while_the_keyboard_is_in_the_pane_leaves_the_first_escape_to_the_line_that_waits(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    look_at_a_change(cx, handle, &workspace);
    ask_to_stop_a_clone(cx, handle, &workspace);
    back_to_the_pane(cx, handle, &workspace);
    let stands = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).card_peeking());
    assert!(stands(cx), "the change went when the keyboard went back to the pane");

    // The change has no Esc to give, for the keyboard is not in it: the key is the line's, as it is with no change at all.
    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the Escape of a keyboard that is in the pane did not put the line away");
    assert!(stands(cx), "the Escape of a keyboard that is in the pane put away a change that the keyboard is not in");
}

#[gpui_kit::test]
fn a_file_that_is_looked_at_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    look_at_a_file(cx, handle, &workspace);
    let stands = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).previewing());
    assert!(stands(cx), "the file is not looked at");
    assert!(waits(cx, &workspace), "the line that waits went when the file was looked at");

    press(cx, handle, "escape");
    assert!(!stands(cx), "the first Escape did not put the file away (the line that waits took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the file");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape does not put the line away");
}

#[gpui_kit::test]
fn a_file_that_stands_while_the_keyboard_is_in_the_pane_leaves_the_first_escape_to_the_line_that_waits(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    look_at_a_file(cx, handle, &workspace);
    ask_to_stop_a_clone(cx, handle, &workspace);
    back_to_the_pane(cx, handle, &workspace);
    let stands = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).previewing());
    assert!(stands(cx), "the file went when the keyboard went back to the pane");

    // The file has no Esc to give, for the keyboard is not in it: the key is the line's, as it is with no file at all.
    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the Escape of a keyboard that is in the pane did not put the line away");
    assert!(stands(cx), "the Escape of a keyboard that is in the pane put away a file that the keyboard is not in");
}
