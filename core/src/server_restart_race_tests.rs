//! Two things that can happen in the tens of milliseconds that a restart of a shell takes to start the new one (b4585): a second ask for the same pane, and a close of the pane. Each is made to happen
//! while the first restart is held in the start of the new shell, at a gate, so that nothing here waits for a time. No shell is started: the start that a test gives is a test pane.

use super::light_tests::{heard, window};
use super::*;

/// The first restart of `pane`, on a thread of its own, held at the gate in the start of the new shell: `reached` says the number of the new pane when the start is there, and the restart goes on when
/// `open` sends or is dropped (a test that failed before it said so does not leave a thread behind). The start makes a test pane of that number, which is over already, so that it is no program to hang up.
fn restart_held_at_the_start(server: &Arc<Server>, pane: u32) -> (std::thread::JoinHandle<Result<u32, String>>, mpsc::Receiver<u32>, mpsc::Sender<()>) {
    let (reached, at_the_gate) = mpsc::channel::<u32>();
    let (open, gate) = mpsc::channel::<()>();
    let server = server.clone();
    let asked = std::thread::spawn(move || {
        let made = server.clone();
        server.restart_shell_by(pane, move |spec, _name, _carried| {
            let _ = reached.send(spec.pane);
            let _ = gate.recv();
            let _input = made.add_test_shell(spec.pane);
            lock(&made.pane(spec.pane).expect("the new pane").inner).exited = Some(0);
            Ok(())
        })
    });
    (asked, at_the_gate, open)
}

/// A shell pane of the test server that is over already, for the restart to take the place of.
fn an_old_shell(server: &Server, pane: u32) {
    let _input = server.add_test_shell(pane);
    lock(&server.pane(pane).expect("the old pane").inner).exited = Some(0);
}

#[test]
fn a_second_ask_for_a_pane_that_is_being_restarted_is_told_so_and_starts_no_second_shell() {
    let server = Server::new_test_server();
    an_old_shell(&server, 9411);
    let (first, at_the_gate, open) = restart_held_at_the_start(&server, 9411);
    let new = at_the_gate.recv().expect("the first restart is in the start of its shell");
    let started_another = AtomicBool::new(false);
    let second = server.restart_shell_by(9411, |_spec, _name, _carried| {
        started_another.store(true, Ordering::SeqCst);
        Err("a second shell was started".into())
    });
    assert_eq!(second, Err("that shell is already being restarted".to_string()), "the second ask is told that the pane is being restarted");
    assert!(!started_another.load(Ordering::SeqCst), "no second shell was started for it");
    open.send(()).expect("the first restart is still at the gate");
    assert_eq!(first.join().expect("the first restart ended"), Ok(new));
    let panes: Vec<u32> = server.infos().iter().map(|info| info.id).collect();
    assert_eq!(panes, [new], "one new shell stands where the old one stood, and no other");
}

#[test]
fn an_ask_that_is_refused_does_not_give_back_the_place_of_the_restart_that_has_it() {
    let restarting = restart::Restarting::default();
    let first = restarting.take(1).expect("the first ask has the place");
    assert!(restarting.take(1).is_none(), "the second ask is refused");
    assert!(restarting.take(1).is_none(), "and its refusal did not give the place back: a third is refused too");
    assert!(restarting.take(2).is_some(), "another pane is another place");
    drop(first);
    assert!(restarting.take(1).is_some(), "the place is given back when the restart is over");
}

#[test]
fn the_place_of_a_restart_is_given_back_when_it_ended_without_a_new_shell_so_that_the_next_ask_is_not_refused_for_it() {
    let server = Server::new_test_server();
    an_old_shell(&server, 9412);
    let failed = server.restart_shell_by(9412, |_spec, _name, _carried| Err("no program to start".into()));
    assert_eq!(failed, Err("no program to start".to_string()));
    assert!(server.pane(9412).is_some(), "the old pane goes on");
    let again = server.restart_shell_by(9412, |spec, _name, _carried| {
        let _input = server.add_test_shell(spec.pane);
        lock(&server.pane(spec.pane).expect("the new pane").inner).exited = Some(0);
        Ok(())
    });
    assert!(again.is_ok(), "the next ask is a restart and not a refusal: {again:?}");
}

#[test]
fn a_pane_that_is_closed_while_its_new_shell_starts_gets_no_new_shell_and_the_windows_that_heard_of_it_hear_that_it_is_gone() {
    let server = Server::new_test_server();
    an_old_shell(&server, 9413);
    let (window, queue) = window(1);
    lock(&server.clients).push(window);
    let (restart, at_the_gate, open) = restart_held_at_the_start(&server, 9413);
    let new = at_the_gate.recv().expect("the restart is in the start of its shell");
    // The person closes the pane in the moments that the new shell takes to start.
    assert!(server.close_one(9413), "the old pane was there to close");
    open.send(()).expect("the restart is still at the gate");
    let ended = restart.join().expect("the restart ended");
    assert!(ended.is_err(), "a pane that is gone has no shell restarted in its place: {ended:?}");
    assert!(server.pane(new).is_none(), "the new shell stands in no tab and is shut");
    let said = heard(&queue);
    assert!(
        matches!(said.as_slice(), [Reply::Appeared(info), Reply::Gone { pane }] if info.id == new && *pane == new),
        "the windows were told of the new pane, and then that it is gone: {said:?}"
    );
}
