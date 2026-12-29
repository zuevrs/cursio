//! Parking a pane on the server (`t3`, `Request::Park`): what the server says of a parked pane, and that nothing else of the pane changes. A
//! parked pane is in no tab of any window and its program runs on; the word is kept so that a window that comes up later, or a second one, does
//! not give it a tab of its own. The windows' part is `workspace/park_window_tests.rs`.

use super::*;

#[test]
fn a_pane_that_is_parked_says_so_in_what_the_server_says_of_it_and_one_that_is_not_says_nothing() {
    let server = Server::new_test_server();
    let _agent = server.add_test_pane(1, None, "claude", None);
    let _shell = server.add_test_pane(2, None, "zsh", None);
    assert!(server.infos().iter().all(|info| !info.parked));
    server.set_parked(1, true).expect("a pane of this server");
    let infos = server.infos();
    assert!(infos.iter().find(|info| info.id == 1).unwrap().parked);
    assert!(!infos.iter().find(|info| info.id == 2).unwrap().parked);
    server.set_parked(1, false).expect("and the word goes again");
    assert!(server.infos().iter().all(|info| !info.parked));
    assert!(server.set_parked(99, true).is_err(), "a pane that is nobody's cannot be parked");
}

#[test]
fn parking_changes_nothing_else_of_a_pane_it_still_says_what_the_agent_does_and_keeps_its_helpers() {
    let server = Server::new_test_server();
    let _lead = server.add_test_pane(1, None, "claude", None);
    let _helper = server.add_test_pane(2, Some(1), "claude", None);
    server.say_test_pane(1, AgentState::Working, Some("claude"), Some("on it"));
    server.set_parked(1, true).unwrap();
    // The agent goes on while it is parked, and the server hears it as it hears any pane: a Manager's tools (`read`, `send`, `wait`) are not
    // refused for a pane that is parked.
    server.say_test_pane(1, AgentState::Waiting, Some("claude"), Some("May I run the tests?"));
    let infos = server.infos();
    let lead = infos.iter().find(|info| info.id == 1).unwrap();
    assert!(lead.parked);
    assert_eq!(lead.status.as_ref().map(|status| status.state), Some(AgentState::Waiting));
    assert_eq!(lead.children, vec![2], "its helpers are still under it");
    assert!(infos.iter().find(|info| info.id == 2).is_some_and(|info| info.parent == Some(1) && !info.parked));
    assert!(server.pane(1).is_some(), "the pane is still the server's own");
}
