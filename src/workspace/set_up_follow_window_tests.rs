//! The Terminal tab that sets a Computer up tells the shell, once, when its command ends (`set_up_follow.rs`): the Computer that the tab was opened for is asked again, where nothing
//! looked at the tab after the person had made the login and the row went on saying `Needs a login` until `Check` was found. The panes here are stand-ins that the server does not know,
//! and the shell's word that a command is over is the event that their terminal emits; what the shell and the Computers page do with the word is tested where the page is
//! (`settings_ui::window_tests::computers_set_up_ends`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::forward::{StandIn, State as ForwardState, was_asked_to_try_again};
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

/// What ssh says when it is refused the login: a forward that heard it gave up, and waits for a person.
const REFUSED: &str = "me@one.example.org: Permission denied (publickey).";

/// A forward of the Computer `held` that listens on `local` here and goes to `remote` there, which gave up for a login.
fn refused_forward(held: &crate::config::MachineConfig, local: u16, remote: u16) -> StandIn {
    StandIn::made_for(held, local, remote, true, ForwardState::Failed(REFUSED.to_string()))
}

/// The line that signs in to the Computer `name` is typed in the first pane for the one forward that listens on `local` here and goes to `remote` there, for the entry that the file has for the name now.
fn typed_for_forward(cx: &mut TestAppContext, workspace: &Entity<Workspace>, name: &str, local: u16, remote: u16) {
    workspace.update(cx, |ws, _| ws.follow_forward_sign_in_for_test(1, name, local, remote));
}

#[gpui_kit::test]
fn the_end_of_a_command_in_a_tab_that_signs_in_for_one_forward_asks_that_forward_alone_and_tells_the_end_to_nobody(cx: &mut TestAppContext) {
    let name = "follow-forward-one";
    let held = entry(name, "me@one.example.org", &[]);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "set up", window, cx);
        tab_of(&mut ws, &[2], "other", window, cx);
        ws
    });
    file_lists(cx, &workspace, vec![held.clone()]);
    let _target = refused_forward(&held, 44_011, 3000);
    let _sibling = refused_forward(&held, 44_012, 8080);
    let _up = StandIn::made_for(&held, 44_013, 5173, true, ForwardState::Listening);
    let heard = ends_heard(cx, &workspace);
    typed_for_forward(cx, &workspace, name, 44_011, 3000);

    end_of_command(cx, &workspace, 2);
    assert!(!was_asked_to_try_again(name, 44_011), "a command that ends in another tab is no end of the sign-in");
    end_of_command(cx, &workspace, 1);
    assert!(was_asked_to_try_again(name, 44_011), "the forward that the sign-in was for is asked to try now");
    assert!(!was_asked_to_try_again(name, 44_012), "another forward of the same Computer that also waits for a login is none of this sign-in's business: it has its own");
    assert!(!was_asked_to_try_again(name, 44_013), "and one that is up is not touched");
    assert!(heard.borrow().is_empty(), "the Computer, its files and its Thread are told nothing: the end belongs to the forward");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.set_up_panes.len()), 0, "the pane is let go of with its end: the next command in it asks nothing more");
}

#[gpui_kit::test]
fn the_end_of_a_sign_in_for_a_forward_that_is_not_what_it_was_for_any_more_asks_nothing(cx: &mut TestAppContext) {
    let name = "follow-forward-stale";
    let one = entry(name, "me@one.example.org", &[]);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "set up", window, cx);
        ws
    });
    let heard = ends_heard(cx, &workspace);

    // The forward was closed while the person signed in: it is not made again by the end of a sign-in.
    {
        file_lists(cx, &workspace, vec![one.clone()]);
        let _closed = refused_forward(&one, 44_021, 3000);
        typed_for_forward(cx, &workspace, name, 44_021, 3000);
        assert!(crate::forward::stop_one(name, 44_021, &[]).is_some());
        end_of_command(cx, &workspace, 1);
        assert!(!was_asked_to_try_again(name, 44_021), "closed");
    }
    // The port here goes to another port there now.
    {
        file_lists(cx, &workspace, vec![one.clone()]);
        let _again = refused_forward(&one, 44_022, 9000);
        typed_for_forward(cx, &workspace, name, 44_022, 3000);
        end_of_command(cx, &workspace, 1);
        assert!(!was_asked_to_try_again(name, 44_022), "another port there");
    }
    // It went on by itself, or waits out a pause to ask again by itself: a bell rung at it would be left set, and would cut that pause short later.
    for (local, state) in [(44_023, ForwardState::Listening), (44_024, ForwardState::Starting), (44_025, ForwardState::Lost(REFUSED.to_string()))] {
        file_lists(cx, &workspace, vec![one.clone()]);
        let _went_on = StandIn::made_for(&one, local, 3000, true, state);
        typed_for_forward(cx, &workspace, name, local, 3000);
        end_of_command(cx, &workspace, 1);
        assert!(!was_asked_to_try_again(name, local), "{local}: not waiting for a login any more");
    }
    // What the file has at the name when the command ends is not where the line was typed for, whether it went to another host, to another port or lost the Computer.
    for (what, now) in [
        ("another host", vec![entry(name, "me@two.example.org", &[])]),
        ("another port", vec![entry(name, "me@one.example.org", &["-p", "2222"])]),
        ("no such Computer", Vec::new()),
    ] {
        file_lists(cx, &workspace, vec![one.clone()]);
        let _left = refused_forward(&one, 44_026, 3000);
        typed_for_forward(cx, &workspace, name, 44_026, 3000);
        file_lists(cx, &workspace, now);
        end_of_command(cx, &workspace, 1);
        assert!(!was_asked_to_try_again(name, 44_026), "{what}: a login that was made at the old host is not one of the new");
    }
    // The tab was closed first: no end of it is waited for.
    {
        file_lists(cx, &workspace, vec![one.clone()]);
        let _target = refused_forward(&one, 44_027, 3000);
        typed_for_forward(cx, &workspace, name, 44_027, 3000);
        workspace.update(cx, |ws, _| ws.set_up_pane_gone(1));
        end_of_command(cx, &workspace, 1);
        assert!(!was_asked_to_try_again(name, 44_027), "the tab is gone");
    }
    assert!(heard.borrow().is_empty(), "no end of them was told to the window as the end of a Computer's sign-in");

    // The same tab, for a forward that is what it was for, asks it: the cases above ask nothing because they are stale, and not because the tab cannot ask.
    file_lists(cx, &workspace, vec![one.clone()]);
    let _target = refused_forward(&one, 44_028, 3000);
    typed_for_forward(cx, &workspace, name, 44_028, 3000);
    end_of_command(cx, &workspace, 1);
    assert!(was_asked_to_try_again(name, 44_028));
}

#[gpui_kit::test]
fn a_tab_that_signs_in_for_a_forward_and_a_tab_that_signs_in_for_the_computer_each_tell_their_own_end(cx: &mut TestAppContext) {
    let name = "follow-forward-both";
    let held = entry(name, "me@one.example.org", &[]);
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "forward", window, cx);
        tab_of(&mut ws, &[2], "computer", window, cx);
        ws
    });
    file_lists(cx, &workspace, vec![held.clone()]);
    let _target = refused_forward(&held, 44_031, 3000);
    let heard = ends_heard(cx, &workspace);
    workspace.update(cx, |ws, _| {
        ws.follow_forward_sign_in_for_test(1, name, 44_031, 3000);
        ws.follow_sign_in_for_test(2, name);
    });

    // The Computer's own sign-in tells its end to the window, which the shell hands to the page of the Computers and to the files; it rings no forward from here.
    end_of_command(cx, &workspace, 2);
    assert_eq!(*heard.borrow(), [name]);
    assert!(!was_asked_to_try_again(name, 44_031), "the forward waits for its own tab");
    // The forward's tab asks its forward and tells the window nothing.
    end_of_command(cx, &workspace, 1);
    assert!(was_asked_to_try_again(name, 44_031));
    assert_eq!(heard.borrow().len(), 1, "the end of the forward's tab is not the end of the Computer's");
}

/// The pane of the tab that already waits for the sign-in of `computer` (beside `forward`, or beside none), as a second press of it would find it.
fn waiting_for(cx: &mut TestAppContext, workspace: &Entity<Workspace>, computer: &str, forward: Option<(u16, u16)>) -> Option<PaneId> {
    workspace.read_with(cx, |ws, _| ws.set_up_pane_waiting(computer, forward))
}

#[gpui_kit::test]
fn a_second_press_of_a_sign_in_that_waits_goes_to_its_tab_and_no_other_sign_in_is_taken_for_it(cx: &mut TestAppContext) {
    let name = "studio";
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "computer", window, cx);
        tab_of(&mut ws, &[2], "forward", window, cx);
        ws
    });
    file_lists(cx, &workspace, vec![entry(name, "me@one.example.org", &[])]);
    assert_eq!(waiting_for(cx, &workspace, name, None), None, "nothing was typed yet: the first press opens the tab");
    workspace.update(cx, |ws, _| {
        ws.follow_sign_in_for_test(1, name);
        ws.follow_forward_sign_in_for_test(2, name, 44_041, 3000);
    });

    // The Computer's own sign-in and the sign-in of one forward are two, each found by its own key: the same Computer, the same ports.
    assert_eq!(waiting_for(cx, &workspace, name, None), Some(1));
    assert_eq!(waiting_for(cx, &workspace, name, Some((44_041, 3000))), Some(2));
    assert_eq!(waiting_for(cx, &workspace, name, Some((44_041, 8080))), None, "another forward is another sign-in");
    assert_eq!(waiting_for(cx, &workspace, "attic", None), None, "and another Computer is none of it");

    // A line that was typed for a host that the name has left is not what a press now would type: a new tab is made for the host that the file has, and the old one is left alone.
    file_lists(cx, &workspace, vec![entry(name, "me@two.example.org", &[])]);
    assert_eq!(waiting_for(cx, &workspace, name, None), None);
    file_lists(cx, &workspace, vec![entry(name, "me@one.example.org", &["-i", "key"])]);
    assert_eq!(waiting_for(cx, &workspace, name, None), Some(1), "a key put right is the same host at the same port");

    // A tab whose command ended, and one that was closed, wait for nothing: the next press types the line again, in a tab of its own.
    end_of_command(cx, &workspace, 1);
    assert_eq!(waiting_for(cx, &workspace, name, None), None);
    workspace.update(cx, |ws, _| ws.set_up_pane_gone(2));
    assert_eq!(waiting_for(cx, &workspace, name, Some((44_041, 3000))), None);
}
