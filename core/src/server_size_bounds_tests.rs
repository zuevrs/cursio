//! The size of a pane is held to what a screen can be. A pane's grid is held whole (a row of cells for every line of the screen and of the history), so a size of
//! 65,535 by 65,535 asks a hundred gigabytes of the one server that every pane is in, and a window that cannot measure the cell of its font says no less (its
//! space divided by a cell of nothing). The window holds what it is shown to the same bound (`Sink::restore`); the server holds what it is asked for to it, at the
//! three doors that a size comes in at: a start (`Spawn`), a size that is said (`Resize`) and a size that comes with an attach (`Attach`).
//!
//! The sizes that are tried by a pane are one past the bound (a grid of two thousand and one columns by a thousand and one rows is some hundred megabytes to hold,
//! which a test can); what is above that is the rule's alone, which is tried on its own and holds no grid.

use super::light_tests::{pane_of, window};
use super::sizes::{MOST_COLS, MOST_ROWS, clamped};
use super::*;

fn size(cols: u16, rows: u16) -> Size {
    Size { cols, rows, cell_w: 8, cell_h: 17 }
}

/// The size the pane has, and the size of the grid that holds it.
fn held(pane: &Pane) -> ((u16, u16), (usize, usize)) {
    let inner = lock(&pane.inner);
    let grid = inner.term.grid();
    ((inner.size.cols, inner.size.rows), (grid.columns(), grid.screen_lines()))
}

#[test]
fn a_size_is_never_fewer_than_two_columns_and_one_row_and_never_more_than_a_screen_can_be() {
    assert_eq!(clamped(size(0, 0)), size(2, 1));
    assert_eq!(clamped(size(80, 24)), size(80, 24), "a size that a screen has is left as it is");
    assert_eq!(clamped(size(MOST_COLS, MOST_ROWS)), size(MOST_COLS, MOST_ROWS), "and so is the most there is");
    assert_eq!(clamped(size(MOST_COLS + 1, MOST_ROWS + 1)), size(MOST_COLS, MOST_ROWS));
    assert_eq!(clamped(size(u16::MAX, u16::MAX)), size(MOST_COLS, MOST_ROWS), "the largest size that a request can say is held to it");
    let wide = clamped(Size { cell_w: 9, cell_h: 18, ..size(u16::MAX, 24) });
    assert_eq!((wide.cols, wide.rows, wide.cell_w, wide.cell_h), (MOST_COLS, 24, 9, 18), "the size of a cell is not the size of the grid, and is let be");
}

#[test]
fn a_window_that_says_a_size_of_more_than_a_screen_can_be_is_given_the_most_there_is() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 4930, 100, 40, 10);
    assert_eq!(held(&pane), ((40, 10), (40, 10)), "the pane to begin with");
    let (client, _queue) = window(7);

    server.handle(&client, Request::Resize { pane: 4930, cols: MOST_COLS + 1, rows: MOST_ROWS + 1, cell_w: 8, cell_h: 17 });

    let most = (MOST_COLS, MOST_ROWS);
    assert_eq!(held(&pane), (most, (MOST_COLS as usize, MOST_ROWS as usize)), "the size that the pane has, and the grid that holds it, are the most there is");
}

#[test]
fn a_window_that_attaches_with_a_size_of_more_than_a_screen_can_be_is_given_the_most_there_is() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 4931, 100, 40, 10);
    let (client, _queue) = window(8);

    server.handle(&client, Request::Attach { pane: 4931, cols: MOST_COLS + 1, rows: MOST_ROWS + 1, cell_w: 8, cell_h: 17 });

    let most = (MOST_COLS, MOST_ROWS);
    assert_eq!(held(&pane), (most, (MOST_COLS as usize, MOST_ROWS as usize)), "the size that the pane has, and the grid that holds it, are the most there is");
}

/// A start opens a console of the size and a grid of it before any window can say a word, and a real start opens a program, which no test here does for a size
/// that is asked to be too large: what is looked at is the text of the start.
#[test]
fn a_pane_is_started_at_a_size_that_is_held_to_the_most_there_is() {
    let source = crate::testkit::tree::read("core/src/server.rs");
    let from = source.find("fn start_carrying(").expect("the start of a pane is in the server");
    let rest = &source[from..];
    let start = &rest[..rest.find("\n    }\n").expect("the start ends")];
    assert!(start.contains("sizes::clamped("), "the size that a start is given is not held to the most there is before the console and the grid are made of it");
    assert!(!start.contains("spec.cols.max(") && !start.contains("spec.rows.max("), "the size is cut below and not above");
}
