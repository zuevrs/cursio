//! How far back a pane is scrolled, which the emulator library keeps beside its grid, and which a program's bytes can take past the history. A frame reads the
//! grid by it (`renderable_content`), and where it is past the history the library draws other rows than the ones that were meant or panics, and a panic in a
//! frame ends the whole program, not the pane.
//!
//! The scroll goes one row further back for each row that a program scrolls in a region of the screen that does not begin at the top (deleting a row of the
//! screen is one such scroll, a line feed at the foot of a region another), though no row is added to the history by it: so it passes the history.
//! Where a program's bytes have been given to the screen, it is put back (`keep`).

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::Term;

/// Puts a pane that is scrolled back past its history on the oldest row of it. Nothing moves when it is inside, which is always but when a program has made it
/// not be.
pub fn keep<T: EventListener>(term: &mut Term<T>) {
    let (back, history) = (term.grid().display_offset(), term.grid().history_size());
    if back > history {
        term.scroll_display(Scroll::Delta(-((back - history).min(i32::MAX as usize) as i32)));
    }
}

#[cfg(test)]
mod tests;
