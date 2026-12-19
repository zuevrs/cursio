//! What the settings are told when a computer is closed. The row of a computer that waits for `Reconnect now` has an end of the window's to wait for, and the minute that it is given
//! (`RECONNECT_WITHIN`) is for a window that says nothing: a computer that is closed says it at once. A computer that is let go of only to be opened again (`reconnect_machine`, `machine_renamed`) is
//! not closed: the connection that comes ends its row. The shell is GPUI's test platform over sessions that are closed, so nothing is started or reached.

use super::settings_window_tests::{Opened, ask, open_the_settings, open_view, opened};
use super::*;
use crate::session::{Held, Session};
use gpui_kit::TestAppContext;

/// A computer is reached as the shell does it: its chip and its slot stand as they do while ssh is asked, and its connection (a session that is closed) comes in as it does when ssh answers.
fn reach(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
                shell.connected(name, Ok(held), window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the row of `devbox` in the open settings waits for `Reconnect now` to end.
fn waits(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).waits_for_reconnect("devbox"))
}

/// The settings are open with a computer `devbox` that is open, and its row waits as it does after a press of `Reconnect now`.
fn waiting(cx: &mut TestAppContext) -> (Opened, Entity<SettingsView>) {
    let o = opened(cx);
    reach(cx, &o, "devbox");
    open_the_settings(cx, &o);
    let view = open_view(cx, &o).expect("the settings are open");
    cx.update(|cx| view.update(cx, |view, cx| view.wait_for_reconnect("devbox", cx)));
    assert!(waits(cx, &view), "the row waits to begin with");
    (o, view)
}

#[gpui_kit::test]
fn closing_a_computer_ends_what_its_row_in_the_settings_waits_for_at_once(cx: &mut TestAppContext) {
    let (o, view) = waiting(cx);
    ask(cx, &o, |shell, window, cx| shell.close_machine(1, window, cx));
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.list.len()), 1, "the computer is closed");
    assert!(!waits(cx, &view), "no connection is on its way for the row to wait a minute for");
}

#[gpui_kit::test]
fn letting_go_of_a_computer_to_open_it_again_leaves_its_row_to_wait_for_the_new_connection(cx: &mut TestAppContext) {
    let (o, view) = waiting(cx);
    ask(cx, &o, |shell, window, cx| shell.drop_machine(1, window, cx));
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.list.len()), 1, "the window let go of it");
    assert!(waits(cx, &view), "its end is told by the connection that is made again, and not by the letting go");
}

// ---- a name that was given to another host while the window still held the old one ---------------------------------------------------------------
//
// The file lists `box` at the new host and the window holds an entry of the old one (a hand edited the file, or `Remove` and `Add` gave the name away, and the entry's end comes late): the row of the
// new host waits for `Reconnect now`, and what the old entry says ends nothing of it. The entries have the host that they went to, as `open_machine` makes them.

fn a_computer(name: &str, host: &str) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

/// A computer as the window holds it while ssh is asked: its chip and its slot, with the host that it went to.
fn asked_at(cx: &mut TestAppContext, o: &Opened, spec: &MachineConfig) {
    let spec = spec.clone();
    o.handle
        .update(cx, |_, _, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: spec.name.clone().into(), host: Some(spec.host.clone().into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: spec.name.clone(), spec: Some(spec), slot: Slot::Connecting { _task: Task::ready(()) } });
            });
        })
        .expect("the window is open");
}

/// The connection of the computer called `name` comes in as it does when ssh answers.
fn answered(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    ask(cx, o, |shell, window, cx| shell.connected(name, Ok(held), window, cx));
}

/// Ssh refuses the login of the computer called `name`, as it does when a person has to sign in.
fn refused(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let error = std::io::Error::other("me@box: Permission denied (publickey,password).");
    ask(cx, o, |shell, window, cx| shell.connected(name, Err(error), window, cx));
}

/// Whether the row of the computer called `name` in the open settings waits for `Reconnect now` to end.
fn waits_for(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> bool {
    cx.update(|cx| view.read(cx).waits_for_reconnect(name))
}

/// Whether the heading of the computer called `name` offers the line to sign in by hand, which is what a login that ssh refused is mended with.
fn offers_sign_in(cx: &mut TestAppContext, o: &Opened, name: &str) -> bool {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.is_by_hand(name))
}

fn list_len(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.list.len())
}

/// The window of the computer called `name`, which is open.
fn window_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> gpui_kit::EntityId {
    o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Ready { workspace, .. }) => workspace.entity_id(),
        _ => panic!("{name} is not open"),
    })
}

/// The file lists `box` at `me@new`, the window holds `box` as it went to `me@old` (ssh is being asked) and the settings are open with the row of `box` waiting for `Reconnect now`, as after a press on
/// the host that has the name now.
fn old_box_held_while_the_new_one_waits(cx: &mut TestAppContext, o: &Opened) -> (Entity<SettingsView>, MachineConfig) {
    let (old, new) = (a_computer("box", "me@old"), a_computer("box", "me@new"));
    let listed = vec![new.clone()];
    ask(cx, o, |shell, _, _| shell.config.machines = listed);
    asked_at(cx, o, &old);
    open_the_settings(cx, o);
    let view = open_view(cx, o).expect("the settings are open");
    cx.update(|cx| view.update(cx, |view, cx| view.wait_for_reconnect("box", cx)));
    assert!(waits_for(cx, &view, "box"), "the row of the host that has the name now waits to begin with");
    (view, new)
}

#[gpui_kit::test]
fn closing_the_old_host_of_a_name_ends_nothing_of_the_press_on_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (view, new) = old_box_held_while_the_new_one_waits(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.close_machine(1, window, cx));
    assert_eq!(list_len(cx, &o), 1, "the old host's window is closed");
    assert!(waits_for(cx, &view, "box"), "and what it says is no end of the press on the host that has the name now");
    // The host that has the name now is held, and closed in its turn: that is its own end.
    asked_at(cx, &o, &new);
    ask(cx, &o, |shell, window, cx| shell.close_machine(1, window, cx));
    assert!(!waits_for(cx, &view, "box"), "it ends the press at once");
}

#[gpui_kit::test]
fn the_connection_of_the_old_host_of_a_name_ends_nothing_of_the_press_on_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (view, new) = old_box_held_while_the_new_one_waits(cx, &o);
    answered(cx, &o, "box");
    assert_eq!(list_len(cx, &o), 2, "the old host is open as it was reached");
    assert!(waits_for(cx, &view, "box"), "the connection that was made is of the old host, so the press on the new one goes on waiting");
    // The new host is reached in its turn: that ends its press.
    ask(cx, &o, |shell, window, cx| shell.drop_machine(1, window, cx));
    asked_at(cx, &o, &new);
    answered(cx, &o, "box");
    assert!(!waits_for(cx, &view, "box"), "its own connection ends the press");
    assert_eq!(list_len(cx, &o), 2);
}

#[gpui_kit::test]
fn a_refusal_of_the_old_host_is_no_end_of_the_new_one_and_its_own_offers_the_way_in_with_the_computer_that_is_open_left_alone(cx: &mut TestAppContext) {
    let o = opened(cx);
    reach(cx, &o, "alpha");
    let alpha = window_of(cx, &o, "alpha");
    let (view, new) = old_box_held_while_the_new_one_waits(cx, &o);
    assert_eq!(list_len(cx, &o), 3);
    refused(cx, &o, "box");
    assert!(waits_for(cx, &view, "box"), "the refusal of the old host is no end of the press on the new one");
    // The host that has the name now is asked and refuses in its turn: its press ends, and the way in is offered for it.
    ask(cx, &o, |shell, window, cx| shell.drop_machine(2, window, cx));
    asked_at(cx, &o, &new);
    assert!(!offers_sign_in(cx, &o, "box"), "a computer that is asked again is not told to sign in");
    refused(cx, &o, "box");
    assert!(!waits_for(cx, &view, "box"), "its own refusal ends its press");
    assert!(offers_sign_in(cx, &o, "box"), "and the heading offers the line to sign in by hand");
    // The computer that was open is open as it was, in the same window, and nothing of it was let go.
    assert_eq!(list_len(cx, &o), 3);
    assert_eq!(window_of(cx, &o, "alpha"), alpha);
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    assert!(machines.read_with(cx, |machines, _| matches!(machines.chips[1].status, Status::Ready)), "its chip still says that it is open");
    assert!(!offers_sign_in(cx, &o, "alpha"));
}
