//! The Terminal tab that sets a Computer up tells the shell, once, when its command ends (`set_up_follow.rs`): the Computer that the tab was opened for is asked again, where nothing
//! looked at the tab after the person had made the login and the row went on saying `Needs a login` until `Check` was found. The panes here are stand-ins that the server does not know,
//! and the shell's word that a command is over is the event that their terminal emits; what the shell and the Computers page do with the word is tested where the page is
//! (`settings_ui::window_tests::computers_set_up_ends`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// The names of the Computers whose set-up the window says has ended, in the order of the ends.
fn ends_heard(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Rc<RefCell<Vec<String>>> {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let told = heard.clone();
    cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::SetUpEnded(computer) = event {
                told.borrow_mut().push(computer.clone());
            }
        })
        .detach();
    });
    heard
}

/// The command in the pane `pane` ends, as its shell says it (`OSC 133;D`).
fn end_of_command(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    let terminal = workspace.read_with(cx, |ws, _| ws.terminal_of(pane)).expect("it has its terminal");
    terminal.update(cx, |_, cx| cx.emit(TerminalEvent::CommandEnded));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_end_of_the_command_in_the_tab_that_sets_a_computer_up_is_told_once_with_the_computers_name_and_no_other_tab_tells_it(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "set up", window, cx);
        tab_of(&mut ws, &[2], "other", window, cx);
        ws.follow_set_up(1, "studio".to_string());
        ws
    });
    let heard = ends_heard(cx, &workspace);
    end_of_command(cx, &workspace, 2);
    assert!(heard.borrow().is_empty(), "a command that ends in another tab is no end of the set-up");
    end_of_command(cx, &workspace, 1);
    assert_eq!(*heard.borrow(), ["studio"], "the command of the set-up tab is over: the Computer that the tab was opened for is named");
    end_of_command(cx, &workspace, 1);
    assert_eq!(heard.borrow().len(), 1, "once: the next command typed in that tab asks nothing more of the Computer");
}

#[gpui_kit::test]
fn two_tabs_that_set_two_computers_up_each_tell_their_own_end(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "first", window, cx);
        tab_of(&mut ws, &[2], "second", window, cx);
        ws.follow_set_up(1, "studio".to_string());
        ws.follow_set_up(2, "attic".to_string());
        ws
    });
    let heard = ends_heard(cx, &workspace);
    end_of_command(cx, &workspace, 2);
    end_of_command(cx, &workspace, 1);
    assert_eq!(*heard.borrow(), ["attic", "studio"], "each end names the Computer of its own tab");
}
