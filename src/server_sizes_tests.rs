//! Two windows of two sizes on one pane (build108, t4, the hunt line b492): the rule that a pane has ONE size, which the window that asked for it
//! last holds, and that the other window is shown the pane at that size and not left to draw it at its own (`server_sizes.rs` says the rule).
//! `server_two_windows_tests.rs` pinned what the server did before it: the other window was not told and took the pane back when it said its
//! size again. The panes are the server's test panes (no program, no terminal), as there; no agent runs and no pseudo-terminal opens. A window of
//! these tests has no writer thread, so the picture it is owed is paid by `Server::pay_owed`, which is what that thread does when its queue is empty.

use super::light_tests::{pane_of, window};
use super::*;

type Frame = Arc<Vec<u8>>;

/// A pane's number is the key of stores that every test of the binary shares, so it is an unusual one.
const PANE: u32 = 4331;

/// The way a window takes a pane that is there (`Terminal::attach`): it says no size, and is shown the pane as it is.
fn look(server: &Arc<Server>, window: &Arc<Client>) {
    attach(server, window, 0, 0);
}

fn attach(server: &Arc<Server>, window: &Arc<Client>, cols: u16, rows: u16) {
    assert!(server.handle(window, Request::Attach { pane: PANE, cols, rows, cell_w: 8, cell_h: 16 }), "the connection goes on");
}

/// The size that a window sends when its own space for the pane is laid out (`Terminal::set_size`, only when what it wants has changed).
fn resize(server: &Arc<Server>, window: &Arc<Client>, cols: u16, rows: u16) {
    assert!(server.handle(window, Request::Resize { pane: PANE, cols, rows, cell_w: 8, cell_h: 16 }), "the connection goes on");
}

fn detach(server: &Arc<Server>, window: &Arc<Client>) {
    assert!(server.handle(window, Request::Detach { pane: PANE }), "the connection goes on");
}

/// The size that the pane has at the server.
fn size_of(server: &Server) -> (u16, u16) {
    let pane = server.pane(PANE).expect("the pane");
    let inner = lock(&pane.inner);
    (inner.size.cols, inner.size.rows)
}

/// The size that each picture of the pane which the window was sent says, oldest first.
fn pictures(heard: &mpsc::Receiver<Frame>) -> Vec<(u16, u16)> {
    std::iter::from_fn(|| heard.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Snapshot { cols, rows, .. } => Some((cols, rows)),
                _ => None,
            }
        })
        .collect()
}

/// What the window's writer thread does when its queue is empty: pays what it is owed. Whether a picture was queued.
fn pay(server: &Arc<Server>, window: &Arc<Client>) -> bool {
    server.pay_owed(window)
}

/// The server and the two windows that look at its pane, each with the queue of what the server said to it.
type TwoWindows = (Arc<Server>, Arc<Client>, mpsc::Receiver<Frame>, Arc<Client>, mpsc::Receiver<Frame>);

/// Two windows look at the pane: `one` asked for 100 x 30 and `two` came after it and asked for 80 x 24, so the pane is `two`'s. The queues
/// are emptied of what the attaches and the asks themselves said.
fn two_windows() -> TwoWindows {
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    let (one, heard_one) = window(1);
    let (two, heard_two) = window(2);
    look(&server, &one);
    resize(&server, &one, 100, 30);
    look(&server, &two);
    resize(&server, &two, 80, 24);
    // What the asks themselves cost: `two`'s took the pane from `one`, and what `one` is owed for it is paid by the tests that read it.
    let _ = pictures(&heard_two);
    (server, one, heard_one, two, heard_two)
}

#[test]
fn the_window_that_the_pane_was_taken_from_is_shown_it_at_the_new_size() {
    let (server, one, heard_one, two, _heard_two) = two_windows();
    assert_eq!(size_of(&server), (80, 24), "the window that asked last holds the pane");
    assert!(one.lag.owes(PANE), "the other window is owed the pane as it is now, so that it knows");
    assert!(!two.lag.owes(PANE), "the window that asked has the pane at its own size and is owed nothing");
    let _ = pictures(&heard_one);
    assert!(pay(&server, &one), "its writer thread pays the debt when its queue is empty");
    assert_eq!(pictures(&heard_one), vec![(80, 24)], "one picture, at the size that the pane has");
    assert!(!one.lag.owes(PANE), "and it is paid");
}

#[test]
fn a_window_that_says_what_it_said_before_does_not_take_the_pane_back() {
    let (server, one, heard_one, two, heard_two) = two_windows();
    let _ = pictures(&heard_one);
    // What a window of an older build does when it is shown a picture at another size: it says its own size again.
    for _ in 0..5 {
        resize(&server, &one, 100, 30);
        assert_eq!(size_of(&server), (80, 24), "the same words again are no ask, and the pane stays at the size it has");
    }
    assert!(!two.lag.owes(PANE), "so the window that holds the pane is not told that it changed");
    assert!(pictures(&heard_two).is_empty(), "and is sent no picture");
}

#[test]
fn a_window_whose_own_space_changed_takes_the_pane_and_the_other_is_told() {
    let (server, one, heard_one, two, heard_two) = two_windows();
    // The first window was taken from when the second one asked, and is owed the pane: it is paid before it asks again.
    assert!(pay(&server, &one));
    let _ = pictures(&heard_one);
    resize(&server, &one, 90, 28);
    assert_eq!(size_of(&server), (90, 28), "an ask that is new is taken");
    assert!(two.lag.owes(PANE), "and the window that held the pane is owed it");
    assert!(!one.lag.owes(PANE), "the window that asked is owed nothing");
    assert!(pay(&server, &two));
    assert_eq!(pictures(&heard_two), vec![(90, 28)]);
}

#[test]
fn an_attach_that_says_a_size_takes_the_pane_when_it_is_the_same_words_again() {
    let (server, one, heard_one, two, heard_two) = two_windows();
    let _ = pictures(&heard_one);
    // The click on the note of the window that was taken from: it says the size it wants, as an attach.
    attach(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30), "the click makes its size win");
    assert_eq!(pictures(&heard_one), vec![(100, 30)], "the attach is answered with the pane at its size, as always");
    assert!(two.lag.owes(PANE), "and the window that held the pane is told");
    assert!(pay(&server, &two));
    assert_eq!(pictures(&heard_two), vec![(100, 30)]);
}

#[test]
fn the_window_that_held_the_pane_leaving_gives_it_to_the_window_that_asked_before() {
    let (server, one, heard_one, two, _heard_two) = two_windows();
    let _ = pictures(&heard_one);
    detach(&server, &two);
    assert_eq!(size_of(&server), (100, 30), "the pane goes to the window that asked before and still looks");
    assert!(one.lag.owes(PANE), "which is told, with a picture, that the pane is at its size now");
    assert!(pay(&server, &one));
    assert_eq!(pictures(&heard_one), vec![(100, 30)]);
}

#[test]
fn a_window_that_did_not_hold_the_pane_leaving_changes_nothing() {
    let (server, one, heard_one, two, heard_two) = two_windows();
    let _ = pictures(&heard_one);
    detach(&server, &one);
    assert_eq!(size_of(&server), (80, 24));
    assert!(!two.lag.owes(PANE));
    assert!(pictures(&heard_two).is_empty());
}

#[test]
fn the_last_window_leaving_leaves_the_pane_at_the_size_it_had() {
    let (server, one, _heard_one, two, _heard_two) = two_windows();
    detach(&server, &one);
    detach(&server, &two);
    assert_eq!(size_of(&server), (80, 24), "nobody asks, nobody is told, and the program is not resized for it");
    let pane = server.pane(PANE).expect("the pane");
    assert_eq!(lock(&pane.inner).asks.owner(), None);
}

#[test]
fn a_pane_that_one_window_looks_at_is_resized_as_it_always_was_and_nobody_is_owed() {
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    let (one, heard_one) = window(1);
    look(&server, &one);
    let _ = pictures(&heard_one);
    for (cols, rows) in [(100, 30), (120, 40), (100, 30), (100, 30), (60, 20)] {
        resize(&server, &one, cols, rows);
        assert_eq!(size_of(&server), (cols, rows), "one window: each ask is taken, the same words again too");
    }
    assert!(!one.lag.owes(PANE), "a window is never told of its own asks");
    assert!(pictures(&heard_one).is_empty());
}

#[test]
fn two_windows_that_ask_for_the_same_size_change_nothing_and_nobody_is_told() {
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    let (one, heard_one) = window(1);
    let (two, heard_two) = window(2);
    look(&server, &one);
    look(&server, &two);
    let _ = (pictures(&heard_one), pictures(&heard_two));
    resize(&server, &one, 100, 30);
    assert!(two.lag.owes(PANE), "the first ask changes the pane, and the other window is owed it");
    assert!(pay(&server, &two));
    let _ = pictures(&heard_two);
    resize(&server, &two, 100, 30);
    assert_eq!(size_of(&server), (100, 30));
    assert!(!one.lag.owes(PANE), "an ask for the size that the pane has changes nothing, and so tells nobody");
    assert!(!two.lag.owes(PANE));
}

#[test]
fn a_window_that_asks_for_no_size_asks_for_the_smallest_and_is_not_asked_twice() {
    let (server, one, heard_one, _two, _heard_two) = two_windows();
    let _ = pictures(&heard_one);
    resize(&server, &one, 0, 0);
    assert_eq!(size_of(&server), (2, 1), "no columns and no rows are two and one, as before");
    resize(&server, &one, 2, 1);
    assert_eq!(size_of(&server), (2, 1));
}

#[test]
fn the_windows_that_were_are_not_kept_for_ever() {
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    for id in 1..=300u64 {
        let (window, _heard) = window(id);
        look(&server, &window);
        resize(&server, &window, 80 + (id % 9) as u16, 24);
        detach(&server, &window);
    }
    let pane = server.pane(PANE).expect("the pane");
    let inner = lock(&pane.inner);
    assert_eq!(inner.asks.remembered(), 0, "a window that left is forgotten");
    assert!(inner.subscribers.is_empty());
}

#[test]
fn a_pane_that_runs_a_thread_keeps_the_rule_that_the_last_word_is_the_pane() {
    let server = Server::new_test_server();
    // The pane of a Thread has a key (`chat::Token`); the grid it has is not what is shown, and its output cannot be shown less than all.
    let _inputs = server.add_test_pane(PANE, None, "zsh", Some("a thread"));
    let pane = server.pane(PANE).expect("the pane was added");
    if pane.chat.is_none() {
        // A machine with no random numbers makes no key, so no Thread: the rule is not what this test is about there.
        return;
    }
    let (one, heard_one) = window(1);
    let (two, _heard_two) = window(2);
    look(&server, &one);
    look(&server, &two);
    let _ = pictures(&heard_one);
    resize(&server, &one, 100, 30);
    resize(&server, &two, 80, 24);
    assert_eq!(size_of(&server), (80, 24));
    resize(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30), "the same words again are taken, as they always were");
    assert!(!one.lag.owes(PANE) && !two.lag.owes(PANE), "and nobody is owed a picture of a Thread");
}
