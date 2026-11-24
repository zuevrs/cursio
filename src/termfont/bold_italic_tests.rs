//! `font.bold_italic` in what a pane draws (`Look::of`, `Look::drawn`): both faces for a file that says nothing, a word that leaves a face out takes that face's flag off a cell and nothing
//! else, and a cell that asks for neither is the same cell whatever the word says.

use super::*;
use crate::config::FontConfig;
use crate::font_cells::BoldItalic;
use alacritty_terminal::term::cell::Flags;

fn look_of(how: BoldItalic) -> Look {
    Look::of(&FontConfig { bold_italic: how, ..FontConfig::default() }, &[])
}

#[test]
fn a_pane_is_given_the_faces_that_the_setting_names() {
    for how in BoldItalic::ALL {
        let look = look_of(how);
        assert_eq!((look.draws_bold, look.draws_italic), (how.bold(), how.italic()), "{}", how.word());
    }
    assert_eq!((Look::default().draws_bold, Look::default().draws_italic), (true, true), "a look that was not made from a file draws what a program asks for");
    let from_nothing = Look::of(&FontConfig::default(), &[]);
    assert_eq!((from_nothing.draws_bold, from_nothing.draws_italic), (true, true), "a file that says nothing draws both");
}

#[test]
fn a_face_that_is_left_out_is_taken_off_the_cell_and_nothing_else_is() {
    let asked = Flags::BOLD | Flags::ITALIC | Flags::UNDERLINE | Flags::DIM | Flags::INVERSE | Flags::STRIKEOUT;
    let kept = asked - Flags::BOLD - Flags::ITALIC;
    assert_eq!(look_of(BoldItalic::Both).drawn(asked), asked, "both: the cell is drawn as the program asked");
    assert_eq!(look_of(BoldItalic::Bold).drawn(asked), kept | Flags::BOLD, "bold only: the italic goes");
    assert_eq!(look_of(BoldItalic::Italic).drawn(asked), kept | Flags::ITALIC, "italic only: the bold goes");
    assert_eq!(look_of(BoldItalic::Neither).drawn(asked), kept, "neither: both go, and the underline, the dimming, the inverse and the strike-out stay");
}

#[test]
fn a_cell_that_asks_for_neither_is_the_same_whatever_the_word_says() {
    let plain = Flags::UNDERLINE | Flags::DIM;
    for how in BoldItalic::ALL {
        assert_eq!(look_of(how).drawn(plain), plain, "{}", how.word());
        assert_eq!(look_of(how).drawn(Flags::empty()), Flags::empty(), "{}", how.word());
    }
}
