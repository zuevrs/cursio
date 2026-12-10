//! The block of a pane's cursor is the colour that a program gave it (`OSC 12`), and the letter under it reads on that colour; a program that gave none leaves the look's own block and letter.

use super::ink::block_and_letter;
use crate::theme::{contrast, schemes, to_hsla};
use alacritty_terminal::vte::ansi::Rgb;

#[test]
fn a_program_that_gave_no_colour_leaves_the_blocks_colour_and_the_letter_of_the_look() {
    for scheme in schemes::all() {
        let term = &scheme.term;
        assert_eq!(block_and_letter(None, term), (to_hsla(term.cursor), to_hsla(term.cursor_text)), "{}", scheme.id);
        // A colour that is the look's own is no other colour.
        assert_eq!(block_and_letter(Some(term.cursor), term), (to_hsla(term.cursor), to_hsla(term.cursor_text)), "{}", scheme.id);
    }
}

#[test]
fn a_colour_that_a_program_gave_is_the_block_and_the_letter_under_it_reads_on_it() {
    for scheme in schemes::all() {
        let term = &scheme.term;
        let given = [Rgb { r: 0xff, g: 0, b: 0 }, Rgb { r: 0, g: 0xff, b: 0 }, Rgb { r: 0x20, g: 0x20, b: 0x20 }, Rgb { r: 0xf0, g: 0xf0, b: 0xf0 }, Rgb { r: 0x80, g: 0x80, b: 0x80 }, term.cursor_text, term.bg, term.fg];
        for set in given {
            let (block, letter) = block_and_letter(Some(set), term);
            assert_eq!(block, to_hsla(set), "{}: the block is the colour the program gave", scheme.id);
            // The look's own colour keeps the look's own letter, which the table of the looks judges (`theme::cursor_letter_tests`).
            if set != term.cursor {
                assert!(contrast(letter, block) >= 3.0, "{}: the letter reads on {set:?}: {:.2} to 1", scheme.id, contrast(letter, block));
            }
        }
    }
}
