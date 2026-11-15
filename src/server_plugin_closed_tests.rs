//! The server tells the plugin host when it closes a pane (`close_pane`, `b1614`): the plugin keeps the panes that it started in a list, and it heard
//! of nothing but their programs ending, so a pane that was closed stayed in the list for good. What the host does with the word is
//! `Engine::forget_pane` (`plugin_host/closed_panes_tests.rs`); this is that the word is sent, once, with the panes that live on.
//!
//! The panes are the server's test panes (no program, no terminal) and each one is marked over before it is closed: closing a pane whose program is
//! running hangs up the process group that its number stands for, which on a real computer is not this test's.

use super::*;
use crate::testkit::scratch;

/// Pane numbers key stores that every test of the binary shares, so these are unusual.
const PARENT: u32 = 5400;
const CHILD: u32 = 5401;
const OTHER_CHILD: u32 = 5402;

/// A server whose plugin host is a recording one, and the end that says what the server sent it.
fn server_with_recording_host(folder: &str) -> (Arc<Server>, crate::plugin_host::ClosesSent) {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh(folder));
    let (host, sent) = crate::plugin_host::Handle::recording();
    *lock(&server.plugins) = Some(host);
    (server, sent)
}

/// A pane of the server's whose program is over, so that closing it hangs nothing up.
fn pane_that_is_over(server: &Server, id: u32, parent: Option<u32>) -> mpsc::Receiver<Vec<u8>> {
    let keyboard = server.add_test_pane(id, parent, "claude", None);
    lock(&server.pane(id).expect("the pane").inner).exited = Some(0);
    keyboard
}

#[test]
fn closing_a_pane_tells_the_plugin_host_once_which_pane_went_and_which_of_its_children_live_on() {
    let (server, sent) = server_with_recording_host("plugin-closed-told");
    let _parent = pane_that_is_over(&server, PARENT, None);
    let _child = pane_that_is_over(&server, CHILD, Some(PARENT));
    let _other = pane_that_is_over(&server, OTHER_CHILD, Some(PARENT));
    assert!(sent.closes().is_empty(), "nothing is told while the panes are open");
    // The parent goes first: its two children live on, and are what a plugin that owned it is left with.
    assert!(server.close_one(PARENT));
    assert_eq!(sent.closes(), [(PARENT, vec![CHILD, OTHER_CHILD])]);
    // A child that goes after has none of its own.
    assert!(server.close_one(CHILD));
    assert_eq!(sent.closes(), [(CHILD, vec![])]);
    // A pane that is not there is closed by nobody and said to nobody; and the last one that is there goes as the others did.
    assert!(!server.close_one(PARENT));
    assert!(sent.closes().is_empty());
    assert!(server.close_one(OTHER_CHILD));
    assert_eq!(sent.closes(), [(OTHER_CHILD, vec![])]);
}

#[test]
fn a_pane_that_is_closed_with_its_whole_family_is_told_for_each_of_them_the_children_first() {
    let (server, sent) = server_with_recording_host("plugin-closed-family");
    let _parent = pane_that_is_over(&server, PARENT, None);
    let _child = pane_that_is_over(&server, CHILD, Some(PARENT));
    let closed = server.close_subtree(PARENT);
    assert_eq!(closed, [CHILD, PARENT]);
    assert_eq!(sent.closes(), [(CHILD, vec![]), (PARENT, vec![])], "the child went before its parent, so the parent had no child left to leave");
}

#[test]
fn a_server_whose_plugin_host_was_never_started_closes_a_pane_as_it_did() {
    let server = Server::new_test_server();
    server.remember_in(&scratch::fresh("plugin-closed-no-host"));
    let _pane = pane_that_is_over(&server, PARENT, None);
    assert!(lock(&server.plugins).is_none());
    assert!(server.close_one(PARENT), "no host, no word to send, and no start of a host for it");
    assert!(lock(&server.plugins).is_none(), "closing a pane does not start the host");
}
