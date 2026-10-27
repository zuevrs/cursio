//! What `blocks` paints as rectangles of the cell, so that the lines and the blocks of a frame meet at any line height. Seen in offscreen
//! pictures of a pane at line heights 1.0, 1.2 and 1.4 (fix93, t4): the lines of a frame, double and heavy ones and the rounded box included, and
//! the full blocks are one unbroken run of pixels from the first row to the last (6 rows of 17, of 21 and of 24 px), with no seam between rows.

use super::{LINES, handles};

#[test]
fn every_box_drawing_and_block_character_but_the_three_diagonals_is_painted_here() {
    for code in 0x2500u32..=0x259f {
        let ch = char::from_u32(code).expect("a character");
        let diagonal = (0x2571..=0x2573).contains(&code);
        assert_eq!(handles(ch), !diagonal, "U+{code:04X}");
    }
}

#[test]
fn a_line_character_that_is_painted_here_has_arms_to_paint() {
    // `element` hands such a character over and puts a space in its place: a row of the table with no arm would make it vanish.
    for code in 0x2500u32..=0x257f {
        if handles(char::from_u32(code).expect("a character")) {
            assert_ne!(LINES[(code - 0x2500) as usize], [0, 0, 0, 0], "U+{code:04X} would be left blank");
        }
    }
}

#[test]
fn what_is_next_to_those_ranges_and_the_arrows_of_a_prompt_are_left_to_the_font() {
    // The shapes after the blocks are the font's, and so are the arrows of a prompt in a symbol font (Powerline, U+E0B0 to U+E0B3). A font
    // that has them draws them as tall as the font, not as the cell: that is not seen here, for the machine of the pictures has no font with them.
    for ch in ['\u{24ff}', '\u{25a0}', '\u{25b6}', '\u{e0a0}', '\u{e0b0}', '\u{e0b1}', '\u{e0b2}', '\u{e0b3}', 'x', ' '] {
        assert!(!handles(ch), "U+{:04X}", u32::from(ch));
    }
}
