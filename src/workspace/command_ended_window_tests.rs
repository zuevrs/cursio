//! A command that ends in a pane is told to the shell, which tells the Agents page of Settings to look again at what is installed: the page said `Not installed` after the person had run
//! `npm install -g` in a pane, because no word of the pane's shell that its command was over (`OSC 133;D`, `TerminalEvent::CommandEnded`) went past the pane's own row. The pane here is a
//! stand-in that the server does not know, and the shell's word is the event that its terminal emits.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;
use std::cell::Cell;
use std::rc::Rc;

#[gpui_kit::test]
fn the_end_of_a_command_in_a_pane_is_told_to_the_shell_once_for_each_end(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "install", window, cx);
        ws
    });
    let heard: Rc<Cell<usize>> = Rc::default();
    let count = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::CommandEnded) {
                count.set(count.get() + 1);
            }
        })
        .detach();
    });
    let pane = workspace.read_with(cx, |ws, _| ws.active_pane_of_test()).expect("a tab is open");
    let terminal = workspace.read_with(cx, |ws, _| ws.terminal_of(pane)).expect("it has its terminal");
    assert_eq!(heard.get(), 0, "no command has ended");
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandEnded));
    cx.run_until_parked();
    assert_eq!(heard.get(), 1, "the shell said that the command is over, and the window's shell is told");
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandEnded));
    cx.run_until_parked();
    assert_eq!(heard.get(), 2, "once for each end");
}
