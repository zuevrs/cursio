//! The panes that a pane took the place of (`PaneInfo::replaced`): a window that comes back to a layout written before the change finds the pane that stands in the place by
//! it. The panes are the server's test panes (no program, no terminal), each test has a folder of its own, and the old pane is over already so that nothing is hung up.

use super::*;
use crate::testkit::scratch;
use std::path::Path;

fn server_in(dir: &Path) -> Arc<Server> {
    let server = Server::new_test_server();
    server.remember_in(dir);
    server
}

/// `old` is replaced by `new`, a pane that is there already, as a window does when it puts a Thread where a shell stood.
fn replace(server: &Server, old: u32, new: u32) {
    lock(&server.pane(old).expect("the old pane").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(old, Some(new)));
}

fn told(server: &Server, pane: u32) -> Vec<u32> {
    server.pane(pane).expect("the pane").info().replaced
}

#[test]
fn a_pane_that_takes_the_place_of_another_says_so_and_a_pane_that_took_none_says_nothing() {
    let dir = scratch::fresh("replaced-one");
    let server = server_in(&dir);
    let _shell = server.add_test_pane(2, None, "zsh", None);
    let _thread = server.add_test_pane(5, None, "cursio", Some("chat"));
    let _other = server.add_test_pane(6, None, "zsh", None);
    assert!(told(&server, 5).is_empty(), "nothing is replaced yet");
    replace(&server, 2, 5);
    assert_eq!(told(&server, 5), [2], "the Thread says whose place it took");
    assert!(told(&server, 6).is_empty(), "a pane that took no place says nothing");
    assert!(server.pane(2).is_none(), "and the old pane is gone");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_that_replaced_a_pane_that_had_replaced_another_says_both() {
    let dir = scratch::fresh("replaced-chain");
    let server = server_in(&dir);
    let _a = server.add_test_pane(2, None, "zsh", None);
    let _b = server.add_test_pane(5, None, "cursio", Some("chat"));
    let _c = server.add_test_pane(7, None, "zsh", None);
    replace(&server, 2, 5);
    replace(&server, 5, 7);
    assert_eq!(told(&server, 7), [2, 5], "a layout that names the first still finds the pane that stands there");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_remembers_the_last_few_places_it_took_and_lets_the_oldest_go() {
    let dir = scratch::fresh("replaced-many");
    let server = server_in(&dir);
    let last = REPLACED_KEPT as u32 + 3;
    let _panes: Vec<_> = (1..=last).map(|id| server.add_test_pane(id, None, "zsh", None)).collect();
    for old in 1..last {
        replace(&server, old, old + 1);
    }
    let told = told(&server, last);
    assert_eq!(told.len(), REPLACED_KEPT, "{told:?}");
    assert_eq!(told.last(), Some(&(last - 1)), "the newest of them is the one that stood there before");
    assert_eq!(told.first(), Some(&(last - REPLACED_KEPT as u32)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_that_is_started_after_the_one_it_replaces_ended_has_the_places_that_one_took() {
    let dir = scratch::fresh("replaced-later");
    let server = server_in(&dir);
    let _manager = server.add_test_pane(1, None, "claude", None);
    let _helper = server.add_test_pane(2, Some(1), "codex", None);
    lock(&server.pane(2).expect("the helper").inner).exited = Some(0);
    // The new pane is not there yet: what it takes over waits for it (`PendingReplacement`), with the pane that it replaces.
    assert!(server.replace_pane_on_server(2, Some(9)));
    let waiting = lock(&server.pending_replacements).get(&9).map(|replacement| replacement.replaced.clone());
    assert_eq!(waiting, Some(vec![2]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pane_is_told_once_when_the_same_places_are_taken_again() {
    let dir = scratch::fresh("replaced-twice");
    let server = server_in(&dir);
    let _old = server.add_test_pane(2, None, "zsh", None);
    let _new = server.add_test_pane(5, None, "cursio", Some("chat"));
    let new = server.pane(5).expect("the new pane");
    new.took_the_place_of(&[2, 3]);
    new.took_the_place_of(&[3, 2, 5]);
    assert_eq!(told(&server, 5), [2, 3], "a place is told once, and a pane never says that it replaced itself");
    let _ = std::fs::remove_dir_all(&dir);
}
