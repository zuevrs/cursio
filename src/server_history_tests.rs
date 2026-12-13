//! What the width of a pane does to the history that the server keeps for it (`osc::rows_kept`): a pane made wider is given the rows that its width costs, one made narrower is let have more
//! again, and one that was lightened and is woken does not get back the rows that it was asked for when they are more than its width allows. The ceiling of these tests is a few kilobytes
//! (`with_ceiling`), so that a limit is reached by a few lines and not by a quarter of a gigabyte.

use super::light_tests::{feed, lighten, pane_of};
use super::*;
use crate::osc::with_ceiling;

/// Lines of output that are short enough not to wrap at 10 columns.
fn lines(count: usize) -> Vec<u8> {
    (0..count).flat_map(|n| format!("l {n}\r\n").into_bytes()).collect()
}

fn held(pane: &Pane) -> usize {
    lock(&pane.inner).term.history_size()
}

/// The pane is resized to `cols` as a window asks (`resize`), with the rows that it has.
fn made(pane: &Pane, cols: u16) {
    let mut inner = lock(&pane.inner);
    let size = Size { cols, ..inner.size };
    resize(pane, &mut inner, size);
}

/// A pane of `cols` by 5 that its person asked 1,000 rows of history for, as the server makes it: its terminal keeps what its width allows (`osc::rows_kept`).
fn pane_for(server: &Server, wanted: usize, cols: u16) -> Arc<Pane> {
    let (pane, _inputs) = pane_of(server, 1, osc::rows_kept(wanted, cols as usize), cols, 5);
    lock(&pane.inner).scrollback = wanted;
    pane
}

#[test]
fn a_pane_made_wider_holds_fewer_rows_and_made_narrower_may_hold_as_many_as_its_width_allows_again() {
    // 24,000 bytes hold 50 rows of 20 columns, 25 of 40, and 100 of 10.
    with_ceiling(24_000, || {
        let server = Server::new_test_server();
        let pane = pane_for(&server, 1000, 20);
        feed(&pane, &lines(300));
        assert_eq!(held(&pane), 50, "at 20 columns");

        made(&pane, 40);
        assert_eq!(held(&pane), 25, "the rows that the width of 40 columns cannot hold are let go of when the pane is made that wide");
        feed(&pane, &lines(300));
        assert_eq!(held(&pane), 25);

        made(&pane, 10);
        feed(&pane, &lines(300));
        assert_eq!(held(&pane), 100, "made narrower it grows to what 10 columns hold, and not to the 1,000 that were asked for");
    });
}

#[test]
fn a_pane_that_was_lightened_and_is_woken_has_no_more_rows_than_its_width_allows() {
    // 480,000 bytes hold 2,000 rows of 10 columns; 3,000 were asked for.
    with_ceiling(480_000, || {
        let server = Server::new_test_server();
        let pane = pane_for(&server, 3000, 10);
        feed(&pane, &lines(2600));
        assert_eq!(held(&pane), 2000);
        assert!(lighten(&pane) > 1000, "most of the history is let go of");
        assert!(held(&pane) < 1000);

        lock(&pane.inner).wake();
        assert_eq!(held(&pane), 2000, "the rows come back as they were");
        feed(&pane, &lines(1000));
        assert_eq!(held(&pane), 2000, "and the history is not let grow to the 3,000 that were asked for");
    });
}
