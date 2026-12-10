//! The colours of the block of a pane's cursor where a program has given the cursor a colour of its own (the escape code `OSC 12`, which Neovim's `guicursor` and zsh's vi mode send). The block is
//! that colour, and the letter under it is the look's letter colour while that reads on it, and else the one of black and white that reads better. A program that says nothing leaves the look's two.

use crate::theme::{TermPalette, contrast, to_hsla};
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::{Hsla, black, white};

/// How far apart the letter and the block that a program coloured are held, in the count of the web (`theme::contrast`: 1 for one colour, 21 for black on white); a block that no colour of the look
/// reads on has black or white, which always reach more than 4.
const LETTER_FLOOR: f32 = 3.0;

/// The block's colour, and the colour of the letter under it, where `set` is what the program set for the cursor (`Colors[NamedColor::Cursor]`).
pub fn block_and_letter(set: Option<Rgb>, palette: &TermPalette) -> (Hsla, Hsla) {
    let letter = to_hsla(palette.cursor_text);
    let Some(set) = set.filter(|set| *set != palette.cursor) else { return (to_hsla(palette.cursor), letter) };
    let block = to_hsla(set);
    if contrast(letter, block) >= LETTER_FLOOR {
        return (block, letter);
    }
    let (light, dark) = (white(), black());
    (block, if contrast(light, block) >= contrast(dark, block) { light } else { dark })
}
