//! Two windows of one server that have the same pane open, and the size that the pane has (b472; Tern 0.9.6 mended "a shared pane takes the size
//! of the window you're using"). The test that the item asks for, "a second window's size does not reset the first's", is NOT written as one
//! that fails, because what it asks for is a rule that the code has not got and that is the owner's to choose, and the window would have to
//! follow it: a pane has ONE size (its terminal and the program in it are told one), so when two windows have it open somebody gets a pane that
//! does not fit. Today the window that sent its size last gets the fit, and the other draws what wraps at another width until it sends its own
//! (a window sends its size only when its own space changes: `Terminal::set_size`). The ways out are the size of the smallest window (tmux),
//! of the window that is in use (Tern), or of the first; each changes what a person sees in the other window, and the windows of one server do
//! not share a pane in ordinary use (each restores its own tabs). So these pin what is, to be mended to the new fact when a rule is chosen.
//! The panes are the server's test panes (no program, no terminal), as in `server_resize_tests.rs`; no agent runs and no pseudo-terminal opens.

use super::light_tests::{pane_of, window};
use super::*;

type Frame = Arc<Vec<u8>>;

/// A pane's number is the key of stores that every test of the binary shares, so it is an unusual one.
const PANE: u32 = 4330;

/// The way a window takes a pane that is there (`Terminal::attach`, and `resume` after a mend): it says no size, and is shown the pane as it is.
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

/// The size that the pane has at the server.
fn size_of(server: &Server) -> (u16, u16) {
    let pane = server.pane(PANE).expect("the pane");
    let inner = lock(&pane.inner);
    (inner.size.cols, inner.size.rows)
}

/// The size that each picture of the pane which the window was sent says, oldest first: a window is told the size only by the picture that
/// it is given when it attaches.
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

#[test]
fn the_window_that_sent_its_size_last_sets_the_size_of_a_pane_that_two_windows_look_at_and_the_other_is_not_told() {
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    let (one, heard_one) = window(1);
    let (two, heard_two) = window(2);

    look(&server, &one);
    assert_eq!(pictures(&heard_one), vec![(80, 24)], "a window that says no size is shown the pane as it is");
    resize(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30));

    // The second window takes the pane over: it is shown the pane at the first one's size, and that changes nothing.
    look(&server, &two);
    assert_eq!(size_of(&server), (100, 30), "looking at a pane takes no size");
    assert_eq!(pictures(&heard_two), vec![(100, 30)], "the second window is shown the pane at the size it has");

    // Its own space is laid out, and the pane becomes that size for both. The first window is not told: it goes on with a pane that wraps at
    // the new width until its own space changes.
    resize(&server, &two, 80, 24);
    assert_eq!(size_of(&server), (80, 24), "the size that was sent last is the pane's");
    assert!(pictures(&heard_one).is_empty(), "the first window is not told that the pane changed under it");

    // The first window changes its space: the pane goes back to that size, and the second is not told either.
    resize(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30), "a resize is taken from whichever window sends it");
    assert!(pictures(&heard_two).is_empty(), "the second window is not told that the pane changed under it");
}

#[test]
fn a_client_that_says_a_size_when_it_attaches_sets_it_as_the_one_that_resizes_does() {
    // Not the way a window of Cursio comes to a pane that is there, but the server takes a size that is said with the attach, and the one that
    // said it last wins here as well.
    let server = Server::new_test_server();
    let (_pane, _inputs) = pane_of(&server, PANE, 100, 80, 24);
    let (one, heard_one) = window(1);
    let (two, heard_two) = window(2);

    attach(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30));
    assert_eq!(pictures(&heard_one), vec![(100, 30)]);

    attach(&server, &two, 80, 24);
    assert_eq!(size_of(&server), (80, 24), "the pane takes the size of the client that spoke last");
    assert_eq!(pictures(&heard_two), vec![(80, 24)]);
    assert!(pictures(&heard_one).is_empty(), "and the first is not told");
}
