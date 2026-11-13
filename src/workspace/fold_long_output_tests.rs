//! The palette's `Fold or unfold long output` in a window of GPUI's test platform: the window lists it, runs it in the pane that has the
//! keyboard, and says so, quietly, in that pane's corner when the pane has no output of that kind. Which block it takes is pinned in
//! `cmdblocks::long_tests`, and what a folded block looks like in `view::long_fold_window_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

/// What a shell with marks says when a command printed the numbers 1 to `count`: the command began at `from`, and a prompt follows it.
pub(super) fn print_numbers(terminal: &Entity<Terminal>, count: usize, from: u64, cx: &mut gpui_kit::App) {
    terminal.update(cx, |terminal, _| {
        let mut term = terminal.term.lock();
        // The pane's own history of the test is 100 rows, which would let the block's marks go before it is asked for.
        term.grid_mut().update_history(20_000);
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07seq\r\n");
        taps.now = Some(from);
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;C\x07");
        let output: String = (1..=count).map(|n| format!("{n}\r\n")).collect();
        osc::advance(&mut parser, &mut *term, &mut taps, None, output.as_bytes());
        taps.now = Some(from + 50);
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
    });
}

/// What the corner of the pane says, and whether it is a trouble.
fn corner(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes[&91].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// What the person does: asks the window for the command.
fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.run_command(Command::FoldLongOutput, window, cx));
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_window_lists_the_fold_of_a_long_output_and_runs_it_in_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    });
    let terminal = cx.update(|cx| workspace.read(cx).panes[&91].terminal.clone());
    let listed = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
    let row = listed.iter().find(|entry| matches!(entry.choice, Choice::Command(Command::FoldLongOutput)));
    assert_eq!(row.map(|entry| entry.title.as_str()), Some("Fold or unfold long output"), "the palette has it, in the words of the other commands");

    // A pane that has printed nothing: the window says so, as a note and not as a trouble, and nothing is folded.
    assert_eq!(corner(cx, &workspace), None);
    ask(cx, handle, &workspace);
    assert_eq!(corner(cx, &workspace), Some(("No long output here".to_string(), false)));

    // A pane whose last command printed far more than two screens: the command folds it, and the same command shows it whole again.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    cx.update(|cx| print_numbers(&terminal, 400, 9_400_001, cx));
    ask(cx, handle, &workspace);
    assert_eq!(corner(cx, &workspace), None, "it had an output to fold, so it says nothing");
    assert!(cx.update(|cx| terminal.read(cx).is_folded(9_400_001)));
    ask(cx, handle, &workspace);
    assert!(!cx.update(|cx| terminal.read(cx).is_folded(9_400_001)));
    assert_eq!(corner(cx, &workspace), None);
}
