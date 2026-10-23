//! What a person composes with an input method (Russian, Chinese, an emoji, a letter and its accent typed apart) is laid out on the grid of the terminal:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_in_any_script_is_laid_out_on_the_grid_and_nothing_is_put_past_its_right_edge() {
    hostile::each_cut(0, |text, _| {
        for (rows, cols) in [(0, 0), (1, 2), (3, 5), (24, 80), (2, 1000)] {
            for from in [(0, 0), (0, 3), (2, 79), (5, 1000)] {
                let laid = lay_out(text, from, rows, cols);
                let wide = cols.max(2);
                assert!(laid.placed.len() <= text.chars().count(), "{text:?}");
                assert!(laid.end.1 < wide, "{text:?} ends at column {} of {wide}", laid.end.1);
                assert!(laid.placed.iter().all(|p| p.cells == 0 || p.col + p.cells <= wide), "{text:?} in {cols} columns");
            }
        }
    });
}
