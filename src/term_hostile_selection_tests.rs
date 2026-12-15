//! A selection that the library cannot read to the end. For a block that begins in the right half of the last column and ends below it, in the left half of
//! that column, it reads a column past the last of the row and panics, in the thread of the window. The person's own hand makes such a block: a drag with Alt
//! held along the right edge of a pane. What is copied of it is nothing, which is what it holds.

use super::*;
use crate::lines::testing::{feed, terminal};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};

const TEXT: &str = "abcdefghij\r\nklmnopqrst\r\n";

/// A block from `from` to `to`, each a line, a column and the side of the cell that the pointer was on.
fn block(term: &mut Term<crate::lines::testing::Quiet>, from: (i32, usize, Side), to: (i32, usize, Side)) {
    let mut selection = Selection::new(SelectionType::Block, Point::new(Line(from.0), Column(from.1)), from.2);
    selection.update(Point::new(Line(to.0), Column(to.1)), to.2);
    term.selection = Some(selection);
}

#[test]
fn a_block_from_the_right_half_of_the_last_column_to_the_left_half_of_it_below_copies_nothing() {
    let mut term = terminal(10, 4);
    feed(&mut term, TEXT);
    block(&mut term, (0, 9, Side::Right), (1, 9, Side::Left));
    assert_eq!(selected_text(&term), None);
}

#[test]
fn the_library_still_panics_on_a_block_that_has_nothing_in_it_at_the_edge() {
    // This is the fault that `selected_text` guards against. When the library mends it, this test fails, and the guard can go.
    let mut term = terminal(10, 4);
    feed(&mut term, TEXT);
    block(&mut term, (0, 9, Side::Right), (1, 9, Side::Left));
    let read = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| term.selection_to_string()));
    assert!(read.is_err());
}

#[test]
fn a_block_that_the_library_reads_is_copied_as_it_was() {
    let mut term = terminal(10, 4);
    feed(&mut term, TEXT);
    block(&mut term, (0, 2, Side::Left), (1, 4, Side::Right));
    assert_eq!(selected_text(&term).as_deref(), Some("cde\nmno"));
    block(&mut term, (0, 9, Side::Left), (1, 9, Side::Right));
    assert_eq!(selected_text(&term).as_deref(), Some("j\nt"), "the last column, taken whole, is read");
}
