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
