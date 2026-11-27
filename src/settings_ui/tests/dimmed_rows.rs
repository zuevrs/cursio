//! The words of a row that `This project` dims, as they are read (fix113 p3, b311 of `build59`): the title, the words under it and `Same for every
//! project` are inks of the theme over the settings card (`Tone::Card`), each at the part of its ink that `project_scope::dimmed` leaves, and words
//! are read at 4.5 to 1 or better (the floor of the table of `theme/contrast_tests.rs`). The row was drawn at 55 per cent as a whole: in Cursio Dark
//! the title came to 5.33, the words under it to 3.10 and the note to 2.58; in Cursio Light 3.68, 2.51 and 2.20. The words now keep their ink at
//! once and the control is what is faded. The floor of 4.5 is held for every scheme here; the exact numbers of the two Cursio looks were pinned here until Cursio Dark took
//! Cursor Dark's grey, which moved them (a pin of look, taken out).

use super::*;
use crate::design::{self, Tone};
use crate::theme::{Theme, contrast, over, schemes};

/// The contrast of an ink of the dimmed row over the settings card: the ink's own alpha times the part of it that the row leaves, as the pairs of
/// `theme/contrast_tests.rs` are worked out.
fn read(theme: &Theme, (ink, left): (Hsla, f32)) -> f32 {
    let card = Hsla { a: 1.0, ..design::fill(theme, Tone::Card) };
    contrast(over(Hsla { a: ink.a * left, ..ink }, card), card)
}

/// What the three parts of a dimmed row's words come to on the card, in the order the row has them: the title, the words under it, and
/// `Same for every project` (the words under it are given the ink that the pages give them, `text_dim`).
fn words_of(theme: &Theme) -> [f32; 3] {
    let dim = project_scope::dimmed(theme, theme.text_dim);
    [read(theme, dim.title), read(theme, dim.detail), read(theme, dim.note)]
}

#[test]
fn the_words_of_a_dimmed_row_are_read_at_four_and_a_half_to_one_or_better_in_every_scheme() {
    let mut under = Vec::new();
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for (part, got) in ["title", "words under it", "Same for every project"].into_iter().zip(words_of(&theme)) {
            if got < 4.5 {
                under.push(format!("{}: {part} {got:.2}", scheme.id));
            }
        }
    }
    assert!(under.is_empty(), "words of a dimmed row under 4.5 : 1 on the card: {under:?}");
}

#[test]
fn only_the_control_of_a_dimmed_row_is_faded_and_a_row_is_never_dimmed_below_its_words() {
    let theme = Theme::from_scheme(schemes::find(schemes::CURSIO_DARK).expect("Cursio Dark"));
    let dim = project_scope::dimmed(&theme, theme.text_dim);
    assert!(dim.control < 1.0, "the control is faded: it is what says that the row is not to be pressed");
    // A title is never dimmer than the words under it, and those never dimmer than the note, in the ink that each has.
    assert!(read(&theme, dim.title) >= read(&theme, dim.detail) && read(&theme, dim.detail) >= read(&theme, dim.note) - 0.001);
}
