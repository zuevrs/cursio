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

/// What the file lists for the Computer `name`: its host and the options of ssh.
fn entry(name: &str, host: &str, ssh_args: &[&str]) -> crate::config::MachineConfig {
    crate::config::MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: ssh_args.iter().map(|word| word.to_string()).collect(), watch: false }
}

/// The file lists `entries` as its Computers, as the window holds it.
fn file_lists(cx: &mut TestAppContext, workspace: &Entity<Workspace>, entries: Vec<crate::config::MachineConfig>) {
    workspace.update(cx, |ws, _| ws.config.machines = entries);
}

/// The line that signs in to `studio` is typed in the first pane, for the entry that the file has for it now.
fn typed_for_studio(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    workspace.update(cx, |ws, _| ws.follow_set_up(1, "studio".to_string()));
}

#[gpui_kit::test]
fn the_end_of_a_line_typed_for_a_host_that_the_name_has_left_is_told_to_nobody_and_a_key_put_right_does_not_change_the_host(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "set up", window, cx);
        ws
    });
    let heard = ends_heard(cx, &workspace);
    let one = entry("studio", "me@one.example.org", &[]);

    // A key is put right while the person signs in: it is the same host at the same port, so the end is told, as it was.
    file_lists(cx, &workspace, vec![one.clone()]);
    typed_for_studio(cx, &workspace);
    file_lists(cx, &workspace, vec![entry("studio", "me@one.example.org", &["-i", "key"])]);
    end_of_command(cx, &workspace, 1);
    assert_eq!(*heard.borrow(), ["studio"], "the same host and port: a key is no other computer");

    // What is at the name when the command ends is not where the line was typed for: nobody is told, whether the file went to another host, to another port or lost the Computer.
    for (what, now) in [
        ("another host", vec![entry("studio", "me@two.example.org", &[])]),
        ("another port", vec![entry("studio", "me@one.example.org", &["-p", "2222"])]),
        ("no such Computer", Vec::new()),
    ] {
        file_lists(cx, &workspace, vec![one.clone()]);
        typed_for_studio(cx, &workspace);
        file_lists(cx, &workspace, now);
        end_of_command(cx, &workspace, 1);
        assert_eq!(heard.borrow().len(), 1, "{what}: a login that was made at the old host is not told as one of the new");
    }
    // The pane was let go of with its end, told or not: the next command in it asks nothing.
    end_of_command(cx, &workspace, 1);
    assert_eq!(heard.borrow().len(), 1);
}

#[gpui_kit::test]
fn the_host_that_a_line_is_typed_for_is_the_one_that_the_file_has_when_it_is_typed_and_not_when_it_ends(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "set up", window, cx);
        ws
    });
    let heard = ends_heard(cx, &workspace);
    // The file has the Computer at its first host when the line is typed. It is given the second one, and then the first again, before the command ends: the line is for the first, which is where the name is.
    file_lists(cx, &workspace, vec![entry("studio", "me@one.example.org", &[])]);
    typed_for_studio(cx, &workspace);
    file_lists(cx, &workspace, vec![entry("studio", "me@two.example.org", &[])]);
    file_lists(cx, &workspace, vec![entry("studio", "me@one.example.org", &[])]);
    end_of_command(cx, &workspace, 1);
    assert_eq!(*heard.borrow(), ["studio"]);
    // Typed for the second, it is not for the first: a line is for the host that the file had when it was typed.
    file_lists(cx, &workspace, vec![entry("studio", "me@two.example.org", &[])]);
    typed_for_studio(cx, &workspace);
    file_lists(cx, &workspace, vec![entry("studio", "me@one.example.org", &[])]);
    end_of_command(cx, &workspace, 1);
    assert_eq!(heard.borrow().len(), 1);
}
