//! The palette's commands of the blocks of a shell (`Go to the previous prompt`, `Select the output of the last command`, ...) in a window of GPUI's test platform:
//! with nothing to take each says why in the corner of the pane, and what to do next (they closed the palette and did nothing, so that a person could not tell a
//! broken row from a pane that has no blocks); with something to take each takes it and says nothing. The keys of the same names are not asked here: they go on
//! to the program when the pane has nothing to take.

use super::door_tests::{quiet_workspace, tab_of};
use super::fold_long_output_tests::print_numbers;
use super::popover_kit::window;
use super::*;
use crate::osc::{self, Taps};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::TestAppContext;

const COMMANDS: [Command; 5] =
    [Command::PreviousPrompt, Command::NextPrompt, Command::SelectLastOutput, Command::CopyLastOutput, Command::SelectBlockOutput];

/// What a shell with marks says when it shows its prompt and no command has been run: it has marked a prompt, and nothing has printed.
fn show_a_prompt(terminal: &Entity<Terminal>, cx: &mut gpui_kit::App) {
    terminal.update(cx, |terminal, _| {
        let mut term = terminal.term.lock();
        let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
        osc::advance(&mut parser, &mut *term, &mut taps, None, b"\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07");
    });
}

/// What the corner of the pane says, and whether it is a trouble.
fn corner(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| workspace.read(cx).panes[&91].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// What the person does: asks the window for the command, after the corner has been cleared of what an earlier ask said.
fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, command: Command) -> Option<(String, bool)> {
    cx.update(|cx| workspace.update(cx, |ws, _| ws.panes.get_mut(&91).expect("the pane").note = None));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(command, window, cx))).expect("the window is open");
    corner(cx, workspace)
}

fn pane() -> impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace {
    |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[91], "main", window, cx);
        ws
    }
}

#[gpui_kit::test]
fn a_block_command_in_a_pane_whose_shell_marks_nothing_says_what_turns_the_marks_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, pane());
    for command in COMMANDS {
        let said = ask(cx, handle, &workspace, command);
        let words = "No commands are marked in this pane; Settings, Terminal, Let shells say where commands are, turns the marks on for new panes";
        assert_eq!(said, Some((words.to_string(), false)), "{command:?} says it as a note and not as a trouble");
    }
}

#[gpui_kit::test]
fn a_block_command_in_a_pane_that_marks_its_prompts_says_what_is_missing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, pane());
    let terminal = cx.update(|cx| workspace.read(cx).panes[&91].terminal.clone());
    cx.update(|cx| show_a_prompt(&terminal, cx));
    let note = |said: Option<(String, bool)>| said.map(|(text, bad)| (text, bad));
    assert_eq!(
        note(ask(cx, handle, &workspace, Command::PreviousPrompt)),
        Some(("No earlier prompt in this pane; Go to the next prompt goes the other way".to_string(), false))
    );
    assert_eq!(
        note(ask(cx, handle, &workspace, Command::NextPrompt)),
        Some(("No later prompt in this pane; this is the end of it".to_string(), false))
    );
    for command in [Command::SelectLastOutput, Command::CopyLastOutput, Command::SelectBlockOutput] {
        let words = "No command has printed anything yet; run one, then try again";
        assert_eq!(note(ask(cx, handle, &workspace, command)), Some((words.to_string(), false)), "{command:?}");
    }
}

#[gpui_kit::test]
fn a_block_command_that_takes_something_says_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, pane());
    let terminal = cx.update(|cx| workspace.read(cx).panes[&91].terminal.clone());
    cx.update(|cx| print_numbers(&terminal, 40, 9_500_001, cx));
    assert_eq!(ask(cx, handle, &workspace, Command::SelectLastOutput), None, "the last command printed, so its output is selected");
    assert!(cx.update(|cx| terminal.read(cx).selection_text().is_some_and(|text| text.contains("40"))), "and it is what the pane has selected");
    assert_eq!(ask(cx, handle, &workspace, Command::SelectBlockOutput), None, "the output under the pointer, or of the last command, is taken the same way");
}

#[test]
fn a_thread_is_told_it_has_no_prompts_to_walk_and_no_output_to_take() {
    for command in [Command::PreviousPrompt, Command::NextPrompt] {
        let words = block_nothing::words(command, false, true);
        assert!(words.starts_with("A Thread has no shell prompts") && words.contains("Go to your previous message"), "{command:?}: {words}");
    }
    for command in [Command::SelectLastOutput, Command::CopyLastOutput, Command::SelectBlockOutput] {
        assert_eq!(block_nothing::words(command, true, true), "A Thread has no command output; select its text and copy it", "{command:?}");
    }
}
