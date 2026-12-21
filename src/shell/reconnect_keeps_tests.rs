//! A reconnect over a stand-in for ssh (`Shell::reconnect_machine`, and `Shell::retry` when the computer could not be reached). The shell is GPUI's test platform and a computer is reached by a function of the
//! test's own (`Shell::reach`), so nothing is started, reached or listened on: the forwards are stand-ins that nothing supervises (`forward::StandIn`) and the layout is a file in the folder of the test.
//! The window of a test is not one that a server holds Threads for, so it writes no layout of its own: what is read of the Threads is the layout file that the window that is made again is made from.

use super::settings_window_tests::{Opened, ask, opened, settle};
use super::*;
use crate::config::ForwardConfig;
use crate::forward::{StandIn, State as ForwardState, was_asked_to_try_again};
use crate::session::{Held, Session};
use gpui_kit::TestAppContext;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the stand-in computers answer. A test that sets it holds the window (`Opened` keeps `probe::lock_window`), so that no other test of a window reads it.
static ANSWERS: AtomicBool = AtomicBool::new(true);

/// What ssh would say, with nothing started: a computer that answers is a session that is closed, and one that does not is turned away as a login that no key opens is.
fn stand_in(_: &MachineConfig, _: &crate::ssh_ask::Hub) -> std::io::Result<Held> {
    if !ANSWERS.load(Ordering::SeqCst) {
        return Err(std::io::Error::other("me@box: Permission denied (publickey,password)."));
    }
    let session = Session::connect(false)?;
    session.close();
    Ok(Held::new(session))
}

fn a_computer(name: &str, host: &str) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The computer is opened as a person opens it, at the host that the file gives it, and the stand-in answers for it.
fn open_at(cx: &mut TestAppContext, o: &Opened, name: &str, host: &str) {
    ANSWERS.store(true, Ordering::SeqCst);
    let entry = a_computer(name, host);
    ask(cx, o, |shell, window, cx| {
        shell.reach = stand_in;
        shell.config.machines = vec![entry];
        shell.open_machine(name, true, window, cx);
    });
    assert!(is_ready(cx, o, name), "the computer is open to begin with");
}

/// The press on `Reconnect now`, and nothing run after it: the computer is being reached again and has not answered yet.
fn press(cx: &mut TestAppContext, o: &Opened, name: &str) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.reconnect_machine(name, window, cx))).expect("the window is open");
}

/// The press, and the computer's answer.
fn reconnect(cx: &mut TestAppContext, o: &Opened, name: &str) {
    ask(cx, o, |shell, window, cx| shell.reconnect_machine(name, window, cx));
}

fn is_ready(cx: &mut TestAppContext, o: &Opened, name: &str) -> bool {
    o.shell.read_with(cx, |shell, _| shell.list.iter().any(|machine| machine.name == name && matches!(machine.slot, Slot::Ready { .. })))
}

fn is_failed(cx: &mut TestAppContext, o: &Opened, name: &str) -> bool {
    o.shell.read_with(cx, |shell, _| shell.list.iter().any(|machine| machine.name == name && matches!(machine.slot, Slot::Failed(_))))
}

fn list_len(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, _| shell.list.len())
}

fn chips(cx: &mut TestAppContext, o: &Opened) -> usize {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.chips.len())
}

fn index_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> usize {
    o.shell.read_with(cx, |shell, _| shell.list.iter().position(|machine| machine.name == name).expect("the computer is held"))
}

/// The host that the window connected the computer to.
fn host_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.list.iter().find(|machine| machine.name == name).and_then(|machine| machine.spec.as_ref()).map(|spec| spec.host.clone()))
}

/// The window of the computer, which is open.
fn window_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> gpui_kit::EntityId {
    o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Ready { workspace, .. }) => workspace.entity_id(),
        _ => panic!("{name} is not open"),
    })
}

/// Whether the heading of the computer offers the line to sign in by hand, which is what a login that ssh refused is mended with.
fn offers_sign_in(cx: &mut TestAppContext, o: &Opened, name: &str) -> bool {
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.read_with(cx, |machines, _| machines.is_by_hand(name))
}

/// The forwards of the computer that are open, as the palette lists them: the port here, the port there and whether it listens.
fn open_forwards(name: &str, written: &[ForwardConfig]) -> Vec<(u16, u16, bool)> {
    crate::forward::lines(name, written).iter().map(|line| (line.local, line.remote, line.state == ForwardState::Listening)).collect()
}

/// The forwards that a test expects, told by their ports as `open_forwards` tells them.
fn ports(listed: &[(u16, u16, bool)]) -> Vec<(u16, u16, bool)> {
    listed.to_vec()
}

/// A layout that the computer kept: it names the run of the server whose panes, with the Threads in them, its tabs are of.
fn keep_a_layout(name: &str, server: u64) {
    let path = crate::config::state_path_for(Some(name));
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
    State { server_id: server, ..State::default() }.save_for(Some(name)).expect("the layout is written");
    assert_eq!(layout_server(name), Some(server), "the layout is there to be kept");
}

/// The run of the server that the layout of the computer names, none where it keeps no layout.
fn layout_server(name: &str) -> Option<u64> {
    let text = std::fs::read_to_string(crate::config::state_path_for(Some(name))).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?.get("server_id")?.as_u64()
}

#[gpui_kit::test]
fn a_reconnect_leaves_the_forwards_that_are_up_as_they_are_and_asks_the_cut_one_to_try_again(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (name, other) = ("reconnect-forwards-box", "reconnect-forwards-other");
    open_at(cx, &o, name, "me@one.example.org");
    // A page of the Browser has a port of the computer that was made on demand and is up, and the connection of another was cut and waits out a pause. A forward of another computer is none of this one's business.
    let _up = StandIn::open(name, 4811, 3000, true);
    let _cut = StandIn::standing(name, 4812, 8080, true, ForwardState::Lost("connection reset".into()));
    let _elsewhere = StandIn::open(other, 4813, 3000, true);
    let before = ports(&[(4811, 3000, true), (4812, 8080, false)]);
    assert_eq!(open_forwards(name, &[]), before);

    // The press: while the computer is being reached again the ports are where they were.
    let window = window_of(cx, &o, name);
    press(cx, &o, name);
    assert_eq!(open_forwards(name, &[]), before, "the ports that were in use are not closed to be opened again");
    settle(cx, &o);

    // The computer answers: its window is a new one, its forwards are the same two and none is made twice, only the one that was cut is asked to try again, and once.
    assert!(is_ready(cx, &o, name));
    assert_ne!(window_of(cx, &o, name), window, "the window of the computer was made again");
    assert_eq!(open_forwards(name, &[]), before, "the same forwards, each of them once");
    assert!(!was_asked_to_try_again(name, 4811), "what is up is not made twice");
    assert!(was_asked_to_try_again(name, 4812), "what was cut tries again");
    assert_eq!(open_forwards(other, &[]), ports(&[(4813, 3000, true)]), "the forward of another computer was not touched");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2), "this Mac and the computer, and no second window of it");
}

#[gpui_kit::test]
fn a_forward_that_the_file_writes_and_is_up_is_not_made_a_second_time_by_a_reconnect(cx: &mut TestAppContext) {
    // Nothing is started even if a forward were made: the program that would make it is one that is not there.
    #[cfg(unix)]
    let _no_ssh = crate::testkit::remote::program_in_test("/nonexistent/cursio-test-ssh");
    let o = opened(cx);
    let name = "reconnect-written-box";
    let written = vec![ForwardConfig { name: format!("{name}:4851"), machine: name.to_string(), local: 4851, remote: 3000, label: None, on: true }];
    // The forward is up (as the first opening of the computer made it) and the file writes it.
    let _up = StandIn::open(name, 4851, 3000, false);
    let on = written.clone();
    ask(cx, &o, |shell, _, _| shell.config.forwards = on);
    open_at(cx, &o, name, "me@one.example.org");
    let one = ports(&[(4851, 3000, true)]);
    assert_eq!(open_forwards(name, &written), one, "one listener to begin with");

    reconnect(cx, &o, name);
    assert_eq!(open_forwards(name, &written), one, "the same one, listening, and not a second to listen beside it");
    // The person presses again, as one does when the first press seems to do nothing: it is the same.
    reconnect(cx, &o, name);
    assert_eq!(open_forwards(name, &written), one);
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

#[gpui_kit::test]
fn the_same_computer_comes_back_to_the_layout_it_kept_which_is_where_its_threads_are(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-layout-box";
    open_at(cx, &o, name, "me@one.example.org");
    keep_a_layout(name, 7_003);

    reconnect(cx, &o, name);
    assert!(is_ready(cx, &o, name));
    assert_eq!(layout_server(name), Some(7_003), "the layout that the window is made from is the one that was kept, with its tabs and their Threads");
    // The name is not taken for another computer because the person presses again, nor because the host was written with blanks round it, which says nothing of where it is.
    ask(cx, &o, |shell, _, _| shell.config.machines = vec![a_computer(name, " me@one.example.org ")]);
    reconnect(cx, &o, name);
    assert_eq!(layout_server(name), Some(7_003), "a host with blanks round it is the same computer");
    assert_eq!(host_of(cx, &o, name).as_deref(), Some(" me@one.example.org "), "it was opened from the entry that the file has now");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2), "no second window of it");
}

#[gpui_kit::test]
fn a_host_that_has_the_name_now_inherits_neither_the_forwards_nor_the_layout_of_the_one_that_was_open(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (name, other) = ("reconnect-identity-box", "reconnect-identity-other");
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::open(name, 4821, 3000, true);
    let _elsewhere = StandIn::open(other, 4822, 3000, true);
    keep_a_layout(name, 7_004);
    // The file lists the name at another host while the window still holds the old one (a hand edited it, or `Remove` and `Add` gave the name away), and the person presses `Reconnect now` on the new one.
    ask(cx, &o, |shell, _, _| shell.config.machines = vec![a_computer(name, "me@two.example.org")]);
    assert_eq!(host_of(cx, &o, name).as_deref(), Some("me@one.example.org"), "the window holds the old host");

    reconnect(cx, &o, name);
    assert!(is_ready(cx, &o, name));
    assert_eq!(host_of(cx, &o, name).as_deref(), Some("me@two.example.org"), "it is the host that the file has now that was reached");
    assert!(open_forwards(name, &[]).is_empty(), "a port that went to the old host is not left listening for the new one");
    assert_eq!(layout_server(name), None, "the tabs of the old host are not put on the new one");
    assert_eq!(open_forwards(other, &[]), ports(&[(4822, 3000, true)]), "another computer keeps its forward");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

#[gpui_kit::test]
fn the_sending_that_was_on_its_way_is_ended_by_a_reconnect_and_one_that_begins_after_it_is_not(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-sending-box";
    open_at(cx, &o, name, "me@one.example.org");
    // Files were dropped on the computer and are on their way: every sending to it has the one flag.
    let mut flag = None;
    ask(cx, &o, |shell, _, _| flag = Some(shell.sendings.flag(name)));
    let on_its_way = flag.expect("a flag for the sending");
    assert!(!on_its_way.load(Ordering::SeqCst));

    reconnect(cx, &o, name);
    assert!(on_its_way.load(Ordering::SeqCst), "the sending that was cut is ended: it does not go on over the new connection, and nothing sends it again by itself");
    let mut flag = None;
    ask(cx, &o, |shell, _, _| flag = Some(shell.sendings.flag(name)));
    let next = flag.expect("a flag for the next sending");
    assert!(!next.load(Ordering::SeqCst), "a sending that begins after the reconnect is not ended for the sake of the one before it");
    assert!(!Arc::ptr_eq(&on_its_way, &next));
}

#[gpui_kit::test]
fn a_reconnect_that_is_turned_away_keeps_what_there_was_and_trying_again_brings_the_computer_back_as_it_was(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-retry-box";
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::open(name, 4841, 3000, true);
    let _cut = StandIn::standing(name, 4842, 8080, true, ForwardState::Lost("connection reset".into()));
    keep_a_layout(name, 7_006);
    let forwards = ports(&[(4841, 3000, true), (4842, 8080, false)]);

    // The network is back and ssh is turned away: a login is wanted. The computer is shown as it is, the way in is offered, and what was in use goes on being in use while a person signs in.
    ANSWERS.store(false, Ordering::SeqCst);
    reconnect(cx, &o, name);
    assert!(is_failed(cx, &o, name), "the computer could not be reached");
    assert!(offers_sign_in(cx, &o, name), "the heading offers the way in by hand");
    assert_eq!(open_forwards(name, &[]), forwards, "the ports are where they were");
    assert!(!was_asked_to_try_again(name, 4842), "they are not asked to try again against a login that was refused");
    assert_eq!(layout_server(name), Some(7_006), "the layout of its tabs is kept for the try that follows");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2), "it is held once, and not twice");

    // The person has signed in and presses Try again: the computer is reached with the entry that the window held, and nothing is sent over again.
    ANSWERS.store(true, Ordering::SeqCst);
    let ix = index_of(cx, &o, name);
    ask(cx, &o, |shell, window, cx| shell.retry(ix, window, cx));
    assert!(is_ready(cx, &o, name), "the computer is open again");
    assert!(!offers_sign_in(cx, &o, name), "and the way in is no longer offered");
    assert_eq!(open_forwards(name, &[]), forwards, "the same forwards, each of them once");
    assert!(was_asked_to_try_again(name, 4842), "the one that was cut tries again now that the computer is back");
    assert!(!was_asked_to_try_again(name, 4841), "and the one that is up is not touched");
    assert_eq!(layout_server(name), Some(7_006), "the window is made from the layout that was kept");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

#[gpui_kit::test]
fn a_name_that_the_file_lost_while_its_computer_was_open_ends_its_forwards_and_keeps_its_layout(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-gone-box";
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::open(name, 4861, 3000, true);
    keep_a_layout(name, 7_007);
    ask(cx, &o, |shell, _, _| shell.config.machines.clear());

    reconnect(cx, &o, name);
    assert_eq!(list_len(cx, &o), 1, "there is no entry to open it from, so it is not open again");
    assert!(open_forwards(name, &[]).is_empty(), "and nothing is left forwarding for a computer that is gone");
    assert_eq!(layout_server(name), Some(7_007), "its layout waits for the day that the entry comes back");
}
