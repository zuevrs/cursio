//! Control-R and Control-Shift-R in the list of recent paths (b3651, b3652; Cursor's `quickOpenNavigateNextInRecentFilesPicker` and `...PreviousInRecentFilesPicker`): the next and the previous
//! row, in that list only, because in a pane Control-R is the shell's own search of its history and the list of the tabs has its keys. GPUI's test platform with stand-in panes whose
//! folders the test says; no shell and no agent is started.

use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use crate::palette::Command;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A window of one tab of three panes in the folders `alpha`, `beta` and `gamma` of a folder of the test's own, the keyboard in the first: the list of recent paths is those three, in that order.
fn three_folders(cx: &mut TestAppContext, name: &str) -> (Scratch, Scene) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).expect("the folder is there");
    let scene = open(cx, &[&[1, 2, 3]]);
    for (id, folder) in [(1, "alpha"), (2, "beta"), (3, "gamma")] {
        let path = root.join(folder);
        std::fs::create_dir_all(&path).expect("a folder");
        let terminal = cx.update(|cx| scene.2.read(cx).panes[&id].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(path)));
    }
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.focus_pane(1, window, cx));
    (scratch, scene)
}

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).describe(cx))).expect("a list is open")
}

/// The title of the row that the keys are on.
fn lit(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    told(cx, workspace).lines().find_map(|line| line.strip_prefix("  > ")).unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn control_r_goes_to_the_next_row_and_control_shift_r_to_the_previous_one_round_the_ends(cx: &mut TestAppContext) {
    let (_scratch, (_guard, handle, workspace)) = three_folders(cx, "recent-paths-walk");
    run(cx, handle, &workspace, |ws, window, cx| ws.run_command(Command::InsertRecentPath, window, cx));
    assert_eq!(lit(cx, &workspace), "alpha/", "the list opens on the folder of the pane that has the keyboard");
    for (key, row) in [("ctrl-r", "beta/"), ("ctrl-r", "gamma/"), ("ctrl-r", "alpha/"), ("ctrl-shift-r", "gamma/"), ("ctrl-shift-r", "beta/")] {
        cx.simulate_keystrokes(handle, key);
        settle(cx, handle);
        assert_eq!(lit(cx, &workspace), row, "after {key}");
    }
    cx.simulate_keystrokes(handle, "ctrl-n");
    settle(cx, handle);
    assert_eq!(lit(cx, &workspace), "gamma/", "the keys the list had before still move it");
}

#[gpui_kit::test]
fn in_another_list_control_r_moves_nothing_and_types_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1], &[2], &[3]]);
    run(cx, handle, &workspace, |ws, window, cx| ws.run_command(Command::GoToTab, window, cx));
    let before = told(cx, &workspace);
    for key in ["ctrl-r", "ctrl-shift-r"] {
        cx.simulate_keystrokes(handle, key);
        settle(cx, handle);
    }
    assert_eq!(told(cx, &workspace), before, "the list of the tabs is as it was: no row moved and nothing was typed into its field");
}

#[gpui_kit::test]
fn with_no_list_open_control_r_goes_to_the_pane_as_before(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[&[1, 2]]);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(1, window, cx));
    let sent = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).panes[&1].terminal.read(cx).written_bytes());
    assert!(sent(cx).is_empty(), "nothing is sent before a key is pressed");
    cx.simulate_keystrokes(handle, "ctrl-r");
    settle(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).palette.is_none()), "Control-R opens no list of its own");
    assert_eq!(sent(cx), [vec![0x12_u8]], "the pane gets the shell's Control-R, which is the byte 0x12");
}
