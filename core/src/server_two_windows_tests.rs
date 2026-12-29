//! Two windows of one server that have the same pane open, and the size that the pane has (b472; Tern 0.9.6 mended "a shared pane takes the size
//! of the window you're using"). A pane has ONE size (its terminal and the program in it are told one), so when two windows have it open somebody
//! gets a pane that does not fit. These pinned what was: the window that sent its size last got the fit and the other was not told. Since
//! build108 (t4, the hunt line b492; the rule and its tests are `server_sizes.rs` and `server_sizes_tests.rs`) the window that asked last still
//! has the size, the other is shown the pane at it by a picture, and the same words again from a window that does not hold the pane are no ask;
//! the two tests below are mended to that fact, each line that changed has its reason over it. The way back for the other window is an `Attach`
//! that says a size, which is what the click on its note sends (`size_note.rs`). The panes are the server's test panes (no program, no terminal),
//! as in `server_resize_tests.rs`; no agent runs and no pseudo-terminal opens.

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
fn the_window_that_sent_its_size_last_sets_the_size_of_a_pane_that_two_windows_look_at_and_the_other_is_shown_it() {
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

    // Its own space is laid out, and the pane becomes that size for both. Mended (t4): the first window is told, by a picture of the pane at the
    // new size, so that it draws the pane at the width the program has and says whose size it is; it used to go on with a pane that wraps at the
    // new width until its own space changed.
    resize(&server, &two, 80, 24);
    assert_eq!(size_of(&server), (80, 24), "the size that was sent last is the pane's");
    // A window of these tests has no writer thread: what the first window is owed is paid as that thread does it, when its queue is empty.
    assert!(server.pay_owed(&one), "the first window was owed the pane");
    assert_eq!(pictures(&heard_one), vec![(80, 24)], "the first window is shown that the pane changed under it");
    assert!(pictures(&heard_two).is_empty(), "and the window that asked is not told what it did");

    // The first window says its size again, as one that was shown a picture of another size did. Mended (t4): the same words again from a window
    // that does not hold the pane are no ask, so the pane stays as the second window has it and nobody is told; the pane used to go back to the
    // first window's size, and the two took it from each other for as long as either was shown a picture.
    resize(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (80, 24), "the same words again do not take the pane from the window that holds it");
    assert!(!server.pay_owed(&one) && !server.pay_owed(&two), "nobody is owed anything, for nothing changed");
    assert!(pictures(&heard_two).is_empty() && pictures(&heard_one).is_empty());

    // The first window takes the pane by an ask that says a size (what the click on its note sends): new, though the words are the same.
    attach(&server, &one, 100, 30);
    assert_eq!(size_of(&server), (100, 30), "an ask that says a size is taken from whichever window sends it");
    assert_eq!(pictures(&heard_one), vec![(100, 30)], "the window that took the pane is shown it, as every attach is");
    assert!(server.pay_owed(&two), "and the second window is owed the pane, which changed under it");
    assert_eq!(pictures(&heard_two), vec![(100, 30)]);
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
    // Mended (t4): the first window is shown the pane at its new size (paid by its writer thread, here by hand); it was not told before.
    assert!(server.pay_owed(&one), "and the first is owed it");
    assert_eq!(pictures(&heard_one), vec![(80, 24)], "and is shown it");
}
