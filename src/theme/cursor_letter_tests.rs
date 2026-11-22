//! The letter under the block of the cursor (`TermPalette::cursor_text`) is the background of the pane, unless the scheme says another colour, and a scheme says
//! one only where the background does not read on its cursor. The judge is the one the selection look already has for words on a fill (`selection_look::verdict`,
//! the floor of "text in the selection"): a letter that does not read there is the reason to give the scheme its own letter colour, and no scheme is a reason for a
//! check of another kind.

use super::*;
use crate::selection_look::{Keys, verdict};

/// Whether `letter` reads on the block of the scheme's cursor, as the selection look judges words on a fill that is laid over the pane.
fn reads_on_the_cursor(scheme: &Scheme, letter: Rgb) -> bool {
    let keys = Keys { fill: Some(to_hsla(scheme.term.cursor)), text: Some(to_hsla(letter)), ..Keys::default() };
    let said = verdict(&keys, &scheme.term);
    // A cursor that is not told from the pane is no block to read on: the pane's own table has that pair (`scheme_contrast`), and it is not judged again here.
    said.fill_left_out.is_none() && said.text_left_out.is_none()
}

#[test]
fn a_scheme_has_a_letter_colour_of_its_own_for_the_cursor_only_where_the_background_does_not_read_on_its_cursor() {
    let (mut not_read, mut not_needed) = (Vec::new(), Vec::new());
    for scheme in schemes::all() {
        let term = &scheme.term;
        if !reads_on_the_cursor(scheme, term.cursor_text) {
            not_read.push(scheme.id);
        }
        if term.cursor_text != term.bg && reads_on_the_cursor(scheme, term.bg) {
            not_needed.push(scheme.id);
        }
    }
    assert!(not_read.is_empty(), "the letter under the cursor does not read on it in {not_read:?}: give each of them a letter colour of its own");
    assert!(not_needed.is_empty(), "{not_needed:?} have a letter colour of their own where the background reads on the cursor: take it away");
}
