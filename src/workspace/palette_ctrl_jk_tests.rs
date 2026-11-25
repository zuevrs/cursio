//! Control-J and Control-K in the lists of the palette (b4151; Rex Beta moves the highlight of its pickers with them as with Control-N and Control-P): the row below and the row above, also
//! where the keymap gave the key another job (the field's own Control-K cuts to the end of the line, and a person may bind either key to a job of the window). GPUI's test platform with
//! stand-in panes; no shell and no agent is started.

use super::float_window_tests::{Scene, open, run, settle};
use super::*;
use crate::palette::Command;
use gpui_kit::{KeyBinding, TestAppContext};

/// The title of the row that the highlight is on.
fn lit(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    let told = cx.update(|cx| workspace.read(cx).palette.clone().map(|palette| palette.read(cx).describe(cx))).expect("a list is open");
    told.lines().find_map(|line| line.strip_prefix("  > ")).unwrap_or_default().to_string()
}

/// A window of five tabs, the first in front.
fn five_tabs(cx: &mut TestAppContext) -> Scene {
    open(cx, &[&[1], &[2], &[3], &[4], &[5]])
}

/// The row that the highlight is on after each of `keys`, in a list of the tabs that was just opened. The list is put away with Escape after the last key.
fn rows_after(cx: &mut TestAppContext, scene: &Scene, keys: &[&str]) -> Vec<String> {
    run(cx, scene.1, &scene.2, |ws, window, cx| ws.run_command(Command::GoToTab, window, cx));
    let rows = keys
        .iter()
        .map(|key| {
            cx.simulate_keystrokes(scene.1, key);
            settle(cx, scene.1);
            lit(cx, &scene.2)
        })
        .collect();
    cx.simulate_keystrokes(scene.1, "escape");
    settle(cx, scene.1);
    assert!(cx.update(|cx| scene.2.read(cx).palette.is_none()), "Escape puts the list away");
    rows
}

/// What the arrows do over five rows, as the rows they stand on: two steps down and one up, and the rest of the walk goes back the way it came.
fn by_arrows(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    let rows = rows_after(cx, scene, &["down", "down", "down", "up", "up"]);
    assert_ne!(rows[0], rows[1], "a step moves the highlight: {rows:?}");
    assert_eq!((&rows[1], &rows[0]), (&rows[3], &rows[4]), "and the walk comes back over the rows it went by: {rows:?}");
    rows
}

#[gpui_kit::test]
fn control_j_and_control_k_move_the_highlight_as_control_n_and_control_p_do(cx: &mut TestAppContext) {
    let scene = five_tabs(cx);
    let arrows = by_arrows(cx, &scene);
    for (down, up) in [("ctrl-n", "ctrl-p"), ("ctrl-j", "ctrl-k"), ("ctrl-j", "ctrl-p"), ("ctrl-n", "ctrl-k")] {
        assert_eq!(rows_after(cx, &scene, &[down, down, down, up, up]), arrows, "{down} goes down and {up} goes up, as the arrows do");
    }
}

#[gpui_kit::test]
fn the_keys_move_the_highlight_where_the_window_gave_them_another_job(cx: &mut TestAppContext) {
    let scene = five_tabs(cx);
    let arrows = by_arrows(cx, &scene);
    // The field's own Control-K is a cut to the end of the line (the editor's, kept for a shell's habit): that was the case already, with no key of the person's. Here the person has also
    // bound both keys to jobs of the window, as the file of keys lets him (`NextTab` and `PreviousTab`, which would move the tab in front).
    cx.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-j", crate::actions::NextTab, Some("Workspace")), KeyBinding::new("ctrl-k", crate::actions::PreviousTab, Some("Workspace"))]));
    assert_eq!(rows_after(cx, &scene, &["ctrl-j", "ctrl-j", "ctrl-j", "ctrl-k", "ctrl-k"]), arrows, "the list has the keys, not the jobs that they were given");
    assert_eq!(cx.update(|cx| scene.2.read(cx).active), 0, "and no tab was gone to: the press was the list's");
}
