//! A reconnect over a stand-in for ssh (`Shell::reconnect_machine`, and `Shell::retry` when the computer could not be reached). The shell is GPUI's test platform and a computer is reached by a function of the
//! test's own (`Shell::reach`), so nothing is started, reached or listened on: the forwards are stand-ins that nothing supervises (`forward::StandIn`) and the layout is a file in the folder of the test.
//! The window of a test is not one that a server holds Threads for, so it writes no layout of its own: what is read of the Threads is the layout file that the window that is made again is made from.

use super::settings_window_tests::{Opened, ask, opened, settle};
use super::*;
use crate::config::ForwardConfig;
use crate::far::{Dial, Far, Question};
use crate::forward::{StandIn, State as ForwardState, was_asked_to_try_again};
use crate::session::{Held, Session};
use gpui_kit::TestAppContext;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Whether the stand-in computers answer. A test that sets it holds the window (`Opened` keeps `probe::lock_window`), so that no other test of a window reads it.
static ANSWERS: AtomicBool = AtomicBool::new(true);

/// The entries that the stand-in was asked to reach since the last computer was opened (`open_at`), as (host, program there): what the shell tried a computer with, in order.
static REACHED: Mutex<Vec<(String, Option<String>)>> = Mutex::new(Vec::new());

/// What ssh would say, with nothing started: a computer that answers is a session that is closed, and one that does not is turned away as a login that no key opens is.
fn stand_in(spec: &MachineConfig, _: &crate::ssh_ask::Hub) -> std::io::Result<Held> {
    REACHED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push((spec.host.clone(), spec.command.clone()));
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
    REACHED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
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

/// The file lists `entry` as its only computer, as the window takes up a save of it (a hand edited the host, or a key was put right in the settings): nothing is pressed, and nothing is reached by it.
fn edit(cx: &mut TestAppContext, o: &Opened, entry: MachineConfig) {
    ask(cx, o, |shell, window, cx| {
        let mut config = shell.config.clone();
        config.machines = vec![entry];
        shell.apply_config(config, window, cx);
    });
}

/// What the stand-in was asked to reach since the last computer was opened: the host and the program there, in order.
fn reached() -> Vec<(String, Option<String>)> {
    REACHED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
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

/// The host that the file connection of the window of the computer asks, which is where its Files are read from; none while the computer is not open. Reading it dials nothing.
fn files_host(cx: &mut TestAppContext, o: &Opened, name: &str) -> Option<String> {
    let workspace = o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Ready { workspace, .. }) => Some(workspace.clone()),
        _ => None,
    })?;
    workspace.read_with(cx, |workspace, _| workspace.far_host())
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
    assert_eq!(files_host(cx, &o, name).as_deref(), Some("me@two.example.org"), "and its files are asked of that host too");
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

    // The person has signed in and presses Try again: the computer is reached with the entry that the file has for it (the same one here), and nothing is sent over again.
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

#[gpui_kit::test]
fn a_key_or_a_program_put_right_is_the_same_computer_for_a_reconnect_and_keeps_its_ports_and_its_tabs(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-mended-box";
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::made_for(&a_computer(name, "me@one.example.org"), 4871, 3000, true, ForwardState::Listening);
    keep_a_layout(name, 7_010);
    // A login was turned away, and the way in is mended in the settings: Cursio is at another path there and a key is added. It is the host that it was, at the port that it was.
    let mended = MachineConfig { command: Some("/opt/cursio".to_string()), ssh_args: vec!["-i".to_string(), "key".to_string()], ..a_computer(name, "me@one.example.org") };
    ask(cx, &o, |shell, _, _| shell.config.machines = vec![mended]);

    reconnect(cx, &o, name);
    assert!(is_ready(cx, &o, name));
    assert_eq!(reached().last(), Some(&("me@one.example.org".to_string(), Some("/opt/cursio".to_string()))), "what the file has now is what was reached");
    assert_eq!(files_host(cx, &o, name).as_deref(), Some("me@one.example.org"), "its files are asked of the host that it is on");
    assert_eq!(open_forwards(name, &[]), ports(&[(4871, 3000, true)]), "the port that was in use goes on listening");
    assert_eq!(layout_server(name), Some(7_010), "and the tabs, with their Threads, come back");
}

#[gpui_kit::test]
fn trying_again_goes_to_the_entry_that_the_file_has_now_and_keeps_what_the_same_computer_kept(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-retry-mended-box";
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::made_for(&a_computer(name, "me@one.example.org"), 4881, 3000, true, ForwardState::Listening);
    keep_a_layout(name, 7_011);

    // The computer is turned away. A person puts Cursio on another path there, adds a key, and presses Try again on its heading: the window holds the entry that failed, and the file has the one that was mended.
    ANSWERS.store(false, Ordering::SeqCst);
    reconnect(cx, &o, name);
    assert!(is_failed(cx, &o, name), "the computer could not be reached");
    let mended = MachineConfig { command: Some("/opt/cursio".to_string()), ssh_args: vec!["-i".to_string(), "key".to_string()], ..a_computer(name, "me@one.example.org") };
    ask(cx, &o, |shell, _, _| shell.config.machines = vec![mended]);
    ANSWERS.store(true, Ordering::SeqCst);
    let ix = index_of(cx, &o, name);
    ask(cx, &o, |shell, window, cx| shell.retry(ix, window, cx));

    assert!(is_ready(cx, &o, name), "the computer is open again");
    assert_eq!(reached().last(), Some(&("me@one.example.org".to_string(), Some("/opt/cursio".to_string()))), "it was tried with the entry that the file has now, and not with the one that failed");
    assert_eq!(files_host(cx, &o, name).as_deref(), Some("me@one.example.org"), "its files are asked of the host that it is on");
    assert_eq!(open_forwards(name, &[]), ports(&[(4881, 3000, true)]), "the same computer: its port goes on listening");
    assert_eq!(layout_server(name), Some(7_011), "and its tabs come back");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

#[gpui_kit::test]
fn trying_again_at_the_host_that_has_the_name_now_inherits_neither_the_ports_nor_the_tabs_of_the_old_one(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "reconnect-retry-moved-box";
    open_at(cx, &o, name, "me@one.example.org");
    let _up = StandIn::made_for(&a_computer(name, "me@one.example.org"), 4891, 3000, true, ForwardState::Listening);
    keep_a_layout(name, 7_012);
    ANSWERS.store(false, Ordering::SeqCst);
    reconnect(cx, &o, name);
    assert!(is_failed(cx, &o, name), "the computer could not be reached");
    assert_eq!(open_forwards(name, &[]), ports(&[(4891, 3000, true)]), "the port is where it was while a person looks for what is wrong");

    // The host was written wrong: the settings have the right one now. The computer is not open, so nothing is made for it, but the port that went to the old host is not kept for the new one.
    edit(cx, &o, a_computer(name, "me@two.example.org"));
    assert!(open_forwards(name, &[]).is_empty(), "a port that went to the old host does not wait for the new one");
    assert_eq!(layout_server(name), Some(7_012), "its tabs wait until it is tried");

    ANSWERS.store(true, Ordering::SeqCst);
    let ix = index_of(cx, &o, name);
    ask(cx, &o, |shell, window, cx| shell.retry(ix, window, cx));
    assert!(is_ready(cx, &o, name), "the computer is open again");
    assert_eq!(reached().last(), Some(&("me@two.example.org".to_string(), None)), "it was the host of the file that was tried");
    assert_eq!(host_of(cx, &o, name).as_deref(), Some("me@two.example.org"), "and the window holds it from then on");
    assert_eq!(files_host(cx, &o, name).as_deref(), Some("me@two.example.org"), "its files are asked of the host that its Thread is on, and not of the one that failed");
    assert_eq!(layout_server(name), None, "the tabs of the old host are not put on the new one");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

#[gpui_kit::test]
fn an_edit_of_an_open_computer_in_the_file_ends_what_went_to_the_old_host_and_leaves_its_window_and_the_rest_alone(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (name, other) = ("reconnect-edit-box", "reconnect-edit-other");
    open_at(cx, &o, name, "me@one.example.org");
    let held = a_computer(name, "me@one.example.org");
    let _up = StandIn::made_for(&held, 4871, 3000, true, ForwardState::Listening);
    let _elsewhere = StandIn::made_for(&a_computer(other, "me@one.example.org"), 4872, 3000, true, ForwardState::Listening);
    let window = window_of(cx, &o, name);

    // A key is added to its entry: it is the host that it was, at the port that it was, and nothing that goes to it ends.
    edit(cx, &o, MachineConfig { ssh_args: vec!["-i".to_string(), "key".to_string()], ..held.clone() });
    assert_eq!(open_forwards(name, &[]), ports(&[(4871, 3000, true)]), "a key is not another computer");

    // Its host is written as another one while the window is open, and nothing is pressed: the forward that went to the old host ends as the file says it, and a forward of a computer that has another name
    // stays. The window is the one that was open: only a press of Reconnect now makes it again.
    edit(cx, &o, a_computer(name, "me@two.example.org"));
    assert!(open_forwards(name, &[]).is_empty(), "a port that went to the old host is not left listening for the new one");
    assert_eq!(open_forwards(other, &[]), ports(&[(4872, 3000, true)]), "another computer keeps its forward");
    assert_eq!(window_of(cx, &o, name), window, "its window was not made again by an edit");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2));
}

/// A number that no other pane of a window of a test has: the pane of the tab of this Mac that the line to sign in is typed in.
const SIGN_IN_PANE: crate::layout::PaneId = 9_931;

/// A far end of the test's own for the files of a computer: its login is refused as ssh refuses one, each time it is dialled, and the dials are counted.
fn refused_files(host: &str) -> (Arc<Far>, Arc<AtomicUsize>) {
    let dials = Arc::new(AtomicUsize::new(0));
    let counted = dials.clone();
    let dial: Dial = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Err(std::io::Error::other("me@box: Permission denied (publickey,password)."))
    });
    (Far::over(host.to_string(), std::time::Duration::from_secs(60), dial), dials)
}

/// The window of the computer, which is open.
fn workspace_of(cx: &mut TestAppContext, o: &Opened, name: &str) -> Entity<Workspace> {
    o.shell.read_with(cx, |shell, _| match shell.list.iter().find(|machine| machine.name == name).map(|machine| &machine.slot) {
        Some(Slot::Ready { workspace, .. }) => workspace.clone(),
        _ => panic!("{name} is not open"),
    })
}

/// The files of the open computer are refused as a login is: the far end of the test takes the place of the window's own, was asked once and said why, and the panel of the files shows that.
/// The session of the computer is not touched.
fn refuse_files(cx: &mut TestAppContext, o: &Opened, name: &str, host: &str) -> (Arc<Far>, Arc<AtomicUsize>) {
    let (far, dials) = refused_files(host);
    let trouble = far.ask(Question::Home).expect_err("the login is refused");
    workspace_of(cx, o, name).update(cx, |workspace, _| workspace.use_files_for_test(far.clone(), Some(trouble)));
    (far, dials)
}

/// The line that signs in to the computer is typed in a tab of this Mac's window, and the end of the command that the person runs in it is waited for. The line is for the entry that the file has for the name now.
fn type_sign_in(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    local.update(cx, |workspace, _| workspace.follow_sign_in_for_test(SIGN_IN_PANE, name));
}

/// The command in that tab ends, as the terminal of the tab says it, and the shell goes on from there.
fn end_sign_in(cx: &mut TestAppContext, o: &Opened) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    local.update(cx, |workspace, cx| workspace.end_sign_in_for_test(SIGN_IN_PANE, cx));
    settle(cx, o);
}

#[gpui_kit::test]
fn a_login_refused_to_the_files_alone_is_signed_in_by_hand_and_what_waited_for_it_tries_once_when_the_command_ends(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "files-sign-in-box";
    open_at(cx, &o, name, "me@one.example.org");
    // The first window takes up the file as the shell has it, so that the line typed in its tab is for the entry that the file has.
    edit(cx, &o, a_computer(name, "me@one.example.org"));
    let _up = StandIn::made_for(&a_computer(name, "me@one.example.org"), 4931, 3000, true, ForwardState::Listening);
    let _cut = StandIn::standing(name, 4932, 8080, true, ForwardState::Lost("connection reset".into()));
    keep_a_layout(name, 7_031);
    let (at_open, window) = (reached(), window_of(cx, &o, name));

    // Only its files are refused: the computer is open and well, the heading speaks for the Thread and offers nothing to sign in to, and the block of the files offers the line.
    let (far, dials) = refuse_files(cx, &o, name, "me@one.example.org");
    assert!(is_ready(cx, &o, name));
    assert!(!offers_sign_in(cx, &o, name), "the Thread is well, and what the heading says is of the Thread");
    assert!(workspace_of(cx, &o, name).read_with(cx, |workspace, _| workspace.files_offer_sign_in_for_test()), "the files offer the line to sign in with");
    assert_eq!(dials.load(Ordering::SeqCst), 1);

    // The line is typed in a tab of this Mac and the person runs it: the end of its command lets the files try, once, and the forward that was cut.
    type_sign_in(cx, &o, name);
    end_sign_in(cx, &o);
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "the files are tried once, after the login that was made");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "and a login that is refused again waits for a person again");

    // Nothing else of the computer was asked: its session was not reached again, its window is the one that was open and none was made, its forwards are the same ones (the one that was cut is let to try, the one
    // that is up is not touched) and the layout of its tabs is as it was.
    assert_eq!(reached(), at_open, "no reconnect");
    assert_eq!(window_of(cx, &o, name), window, "the window was not made again");
    assert!(is_ready(cx, &o, name));
    assert_eq!(open_forwards(name, &[]), ports(&[(4931, 3000, true), (4932, 8080, false)]), "the same forwards, each of them once");
    assert!(was_asked_to_try_again(name, 4932), "the forward that was cut tries once now, as it does when the computer's link comes back");
    assert!(!was_asked_to_try_again(name, 4931), "and the one that is up is not touched");
    assert_eq!(layout_server(name), Some(7_031), "the layout of its tabs was not touched");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2), "the computer is held once");
}

#[gpui_kit::test]
fn the_end_of_a_sign_in_typed_for_a_host_that_the_name_has_left_lets_no_files_try_at_any_host(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "files-sign-in-moved-box";
    open_at(cx, &o, name, "me@one.example.org");
    edit(cx, &o, a_computer(name, "me@one.example.org"));
    let (old, old_dials) = refuse_files(cx, &o, name, "me@one.example.org");
    type_sign_in(cx, &o, name);

    // While the person signs in at the host that the line was typed for, the file gives the name another host: the window asks that one from then on, and the connection that went to the old one is let go of.
    edit(cx, &o, a_computer(name, "me@two.example.org"));
    assert_eq!(files_host(cx, &o, name).as_deref(), Some("me@two.example.org"), "the files are asked of the host that has the name now");
    let (new, new_dials) = refuse_files(cx, &o, name, "me@two.example.org");
    end_sign_in(cx, &o);
    assert!(new.ask(Question::Home).is_err());
    assert_eq!(new_dials.load(Ordering::SeqCst), 1, "the login that was made was at the old host: the refusal of the new one is not tried for it");
    assert!(old.ask(Question::Home).unwrap_err().contains("let go of"), "the connection of the old host is closed");
    assert_eq!(old_dials.load(Ordering::SeqCst), 1, "and the old host is not dialled again");
}

#[gpui_kit::test]
fn a_key_put_right_while_the_person_signs_in_is_the_same_computer_and_its_files_are_tried(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "files-sign-in-keyed-box";
    open_at(cx, &o, name, "me@one.example.org");
    edit(cx, &o, a_computer(name, "me@one.example.org"));
    refuse_files(cx, &o, name, "me@one.example.org");
    type_sign_in(cx, &o, name);

    // A key is added to the entry in the meantime: it is the host that it was at the port that it was, so the window makes its file connection again, with the key, and that is the one that is tried.
    edit(cx, &o, MachineConfig { ssh_args: vec!["-i".to_string(), "key".to_string()], ..a_computer(name, "me@one.example.org") });
    let (far, dials) = refuse_files(cx, &o, name, "me@one.example.org");
    end_sign_in(cx, &o);
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 2, "the same computer: its files are tried once");
}

/// What ssh says when it is refused the login: a forward that heard it gave up, and waits for a person.
const LOGIN_REFUSED: &str = "me@one.example.org: Permission denied (publickey).";

/// How many tabs the first window has.
fn tabs_of_this_mac(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).tab_count_for_test())
}

/// The press of the Browser's sign-in beside the forward that listens on `local` here and goes to `remote` there: the model of the heading's menu is asked for the line of the computer, for that forward.
fn press_the_forward_sign_in(cx: &mut TestAppContext, o: &Opened, name: &str, local: u16, remote: u16) {
    let ix = index_of(cx, o, name);
    let machines = o.shell.read_with(cx, |shell, _| shell.machines.clone());
    machines.update(cx, |machines, cx| machines.set_up_forward(ix, local, remote, cx));
    settle(cx, o);
}

/// The command in the tab that the press opened ends, as the terminal of the tab says it, and the shell goes on from there.
fn end_the_front_command(cx: &mut TestAppContext, o: &Opened) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    let terminal = local.read_with(cx, |workspace, _| workspace.active_terminal()).expect("the tab in front has its terminal");
    terminal.update(cx, |_, cx| cx.emit(crate::terminal::TerminalEvent::CommandEnded));
    settle(cx, o);
}

#[gpui_kit::test]
fn a_forward_refused_a_login_alone_is_signed_in_by_hand_and_the_end_of_the_command_asks_that_forward_and_nothing_else(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "forward-sign-in-box";
    open_at(cx, &o, name, "me@one.example.org");
    let held = a_computer(name, "me@one.example.org");
    edit(cx, &o, held.clone());
    // Two forwards of the open computer gave up for a login, one is up, one waits out a pause; its files are refused a login too, and its layout is kept.
    let _target = StandIn::made_for(&held, 4951, 3000, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    let _sibling = StandIn::made_for(&held, 4952, 8080, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    let _up = StandIn::made_for(&held, 4953, 5173, true, ForwardState::Listening);
    let _cut = StandIn::made_for(&held, 4954, 9000, true, ForwardState::Lost("connection reset".into()));
    let (far, dials) = refuse_files(cx, &o, name, "me@one.example.org");
    keep_a_layout(name, 7_033);
    let (at_open, window, tabs) = (reached(), window_of(cx, &o, name), tabs_of_this_mac(cx, &o));

    // The Thread is well: the computer is open, and its heading offers nothing to sign in to. The press is on one forward.
    assert!(is_ready(cx, &o, name) && !offers_sign_in(cx, &o, name));
    press_the_forward_sign_in(cx, &o, name, 4951, 3000);
    assert_eq!(tabs_of_this_mac(cx, &o), tabs + 1, "the line is typed in a new tab of this Mac");
    for local in [4951, 4952, 4953, 4954] {
        assert!(!was_asked_to_try_again(name, local), "the press only types the line: the Return is the person's, and nothing is asked until the command ends ({local})");
    }

    // The person runs it, and its command ends: that forward is asked to try now, and no other forward, no file, no Thread and no session.
    end_the_front_command(cx, &o);
    assert!(was_asked_to_try_again(name, 4951), "the forward that the sign-in was for tries now");
    assert!(!was_asked_to_try_again(name, 4952), "another forward that also waits for a login has a sign-in of its own");
    assert!(!was_asked_to_try_again(name, 4953), "one that is up is not touched");
    assert!(!was_asked_to_try_again(name, 4954), "and one that waits out a pause is left to its own pause: the sign-in was not for it");
    assert!(far.ask(Question::Home).is_err());
    assert_eq!(dials.load(Ordering::SeqCst), 1, "the files were not tried: the sign-in was for a forward, and they have their own");
    assert_eq!(reached(), at_open, "no reconnect");
    assert_eq!(window_of(cx, &o, name), window, "the window was not made again");
    assert!(is_ready(cx, &o, name));
    assert_eq!(layout_server(name), Some(7_033), "the layout of its tabs was not touched");
    assert_eq!((list_len(cx, &o), chips(cx, &o)), (2, 2), "the computer is held once");
    assert_eq!(tabs_of_this_mac(cx, &o), tabs + 1, "and the end opened no other tab");
}

#[gpui_kit::test]
fn the_end_of_a_forwards_sign_in_typed_for_a_host_that_the_name_has_left_asks_no_forward_at_any_host(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "forward-sign-in-moved-box";
    open_at(cx, &o, name, "me@one.example.org");
    let (one, two) = (a_computer(name, "me@one.example.org"), a_computer(name, "me@two.example.org"));
    edit(cx, &o, one.clone());
    let _old = StandIn::made_for(&one, 4961, 3000, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    press_the_forward_sign_in(cx, &o, name, 4961, 3000);

    // While the person signs in at the host that the line was typed for, the file gives the name another host, and the same port is refused a login there too: the login that is made is at the old one.
    edit(cx, &o, two.clone());
    let _new = StandIn::made_for(&two, 4961, 3000, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    end_the_front_command(cx, &o);
    assert!(!was_asked_to_try_again(name, 4961), "the forward of the host that has the name now is not asked for a login that was made at the old one");
}

#[gpui_kit::test]
fn the_sign_in_on_the_row_of_a_forward_in_the_settings_types_the_line_in_the_first_window_and_its_end_asks_that_forward_alone(cx: &mut TestAppContext) {
    let o = opened(cx);
    let name = "forward-row-sign-in-box";
    open_at(cx, &o, name, "me@one.example.org");
    let held = a_computer(name, "me@one.example.org");
    edit(cx, &o, held.clone());
    let _target = StandIn::made_for(&held, 4971, 3000, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    let _sibling = StandIn::made_for(&held, 4972, 8080, true, ForwardState::Failed(LOGIN_REFUSED.to_string()));
    let ix = index_of(cx, &o, name);
    ask(cx, &o, |shell, window, cx| shell.select(ix, window, cx));
    assert_ne!(o.shell.read_with(cx, |shell, _| shell.active), 0);
    super::settings_window_tests::open_the_settings(cx, &o);
    let (tabs, at_open) = (tabs_of_this_mac(cx, &o), reached());

    super::settings_window_tests::tell(
        cx,
        &o,
        crate::settings_ui::SettingsEvent::SetUpForward { name: name.to_string(), line: "echo typed-for-the-forward".to_string(), local: 4971, remote: 3000 },
    );
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.active), 0, "Return must go to the local sign-in tab, not the remote shell");
    assert_eq!(tabs_of_this_mac(cx, &o), tabs + 1, "the line is typed in a new tab of the first window, which comes forward to show it");
    assert!(!was_asked_to_try_again(name, 4971) && !was_asked_to_try_again(name, 4972), "typing asks nothing");
    end_the_front_command(cx, &o);
    assert!(was_asked_to_try_again(name, 4971), "the forward of the row tries now");
    assert!(!was_asked_to_try_again(name, 4972), "and the other row's forward is not asked");
    assert_eq!(reached(), at_open, "no reconnect");
    assert!(is_ready(cx, &o, name));
}
