//! `unwaited_wakes`: the helpers that finished while their Manager was not waiting for them. The pair (Manager, helper) is remembered, so that
//! the Manager's next wait on that helper is told it was waited for, and is forgotten when the Manager waits. A helper that was closed before
//! its Manager waited left its pair behind for good, and a Manager that opens and closes 500 helpers a day filled the set without an end
//! (`night_unbounded_growth`).
//!
//! The panes are the server's test panes (no program, no terminal) and each one is marked over before it is closed: closing a pane whose
//! program is running hangs up the process group that its number stands for, which on a real computer is not this test's.

use super::*;
use crate::testkit::scratch;

/// Pane numbers key stores that every test of the binary shares, so these are unusual.
const MANAGER: u32 = 5200;
const FIRST_HELPER: u32 = 5201;

/// What a Manager that orchestrates opens in two days of work, a thousand times the week's pace.
const HELPERS: u32 = 1000;

/// A server with a Manager that is at work, and its keyboard.
fn server_with_manager(folder: &str) -> (Arc<Server>, mpsc::Receiver<Vec<u8>>) {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh(folder));
    let keyboard = server.add_test_pane(MANAGER, None, "claude", None);
    server.say_test_pane(MANAGER, AgentState::Working, Some("claude"), None);
    (server, keyboard)
}

/// A helper of the Manager that works, finishes while the Manager is not waiting for it, and whose program is over.
fn helper_that_finished(server: &Server, id: u32) -> mpsc::Receiver<Vec<u8>> {
    let keyboard = server.add_test_pane(id, Some(MANAGER), "codex", None);
    server.say_test_pane(id, AgentState::Working, Some("codex"), None);
    server.say_test_pane(id, AgentState::Done, Some("codex"), Some("done"));
    lock(&server.pane(id).expect("the helper").inner).exited = Some(0);
    keyboard
}

fn remembered(server: &Server, pair: (u32, u32)) -> bool {
    lock(&server.unwaited_wakes).contains(&pair)
}

fn count(server: &Server) -> usize {
    lock(&server.unwaited_wakes).len()
}

#[test]
fn a_manager_that_opens_and_closes_a_thousand_helpers_leaves_no_wake_behind() {
    let (server, _manager) = server_with_manager("unwaited-wakes-growth");
    let mut most = 0;
    for id in FIRST_HELPER..FIRST_HELPER + HELPERS {
        let _keyboard = helper_that_finished(&server, id);
        assert!(remembered(&server, (MANAGER, id)), "the Manager was not waiting, so the end of {id} is remembered");
        assert!(server.close_one(id));
        most = most.max(count(&server));
    }
    assert!(most <= 1, "{most} wakes were remembered at once, of helpers that were already closed");
    assert_eq!(count(&server), 0, "a thousand helpers were closed and none of their wakes is left");
}

#[test]
fn a_wake_goes_when_either_pane_of_it_is_closed_and_the_others_stay() {
    let (server, _manager) = server_with_manager("unwaited-wakes-either");
    let _keyboards: Vec<_> = (FIRST_HELPER..FIRST_HELPER + 3).map(|id| helper_that_finished(&server, id)).collect();
    assert_eq!(count(&server), 3);
    // A helper closed: its pair goes, the pairs of the other two stay (their Manager may still wait on them).
    assert!(server.close_one(FIRST_HELPER));
    assert!(!remembered(&server, (MANAGER, FIRST_HELPER)));
    assert!(remembered(&server, (MANAGER, FIRST_HELPER + 1)) && remembered(&server, (MANAGER, FIRST_HELPER + 2)));
    // The Manager closed: nobody is left to wait, and the rest go with it.
    lock(&server.pane(MANAGER).expect("the Manager").inner).exited = Some(0);
    assert!(server.close_one(MANAGER));
    assert_eq!(count(&server), 0, "the Manager is gone, and so are the wakes that were kept for it");
}

#[test]
fn a_manager_that_waits_for_a_helper_that_is_still_there_is_still_told_it_was_waited_for() {
    let (server, _manager) = server_with_manager("unwaited-wakes-waits");
    let _keyboard = helper_that_finished(&server, FIRST_HELPER);
    assert!(remembered(&server, (MANAGER, FIRST_HELPER)));
    server.mark_child_waited(MANAGER, FIRST_HELPER);
    assert!(!remembered(&server, (MANAGER, FIRST_HELPER)), "the wait takes the wake it was for");
}
