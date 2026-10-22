//! The numbers of the strip at the pane's LEFT edge (way A of `design12_message_rail_left`, built by `build13_message_rail_left`), with no
//! window: the strip's frame stands 8 points in, the words give up room at the left (24 at most) and the table of what the words keep in the
//! panes that the study measured. That the right edge gives up nothing is a thing of how the rows are drawn, so it is measured in a window:
//! `window_tests/strip_left.rs`, which draws the strip, its panel and the words. The narrow panes are `strip_narrow.rs`.

use super::strip_narrow::words_span;
use super::*;
use crate::chat_ui::history_rail::*;

/// The panes that the study measured, each with the width of the words that it keeps: a window of 1440 and one of 990 with its docks shut
/// (the column is whole), a window of 990 with Sessions open, one of 750, and the narrowest pane that has a strip.
const TABLE: [(f32, f32); 5] = [(1390.0, 780.0), (940.0, 780.0), (688.0, 632.0), (700.0, 644.0), (400.0, 344.0)];

#[test]
fn the_numbers_of_the_left_edge() {
    assert_eq!(INSET, 8.0, "the frame stands 8 points in from the pane's left edge");
    assert_eq!(REACH, 40.0, "so the words keep 40 from it: the inset, the frame of 28 and 4 of air");
    assert_eq!(roomy_from(), 860.0, "and a column of 780 in the middle of a pane has that free from 860 up");
    assert_eq!(gutter(0.0), 24.0, "the words give up at most 24 at the left, the reach less the margin of the rows, however narrow the pane");
    assert_eq!(gutter(NARROWEST), 24.0);
}

#[test]
fn the_words_keep_what_the_study_of_the_strip_at_the_left_measured() {
    for (pane, kept) in TABLE {
        let (left, right) = words_span(pane);
        assert_eq!(right - left, kept, "a pane of {pane} points");
    }
}

#[test]
fn the_words_begin_at_the_reach_in_every_pane_from_400_to_860_and_in_the_middle_from_there() {
    for width in 400..=860 {
        let (left, _) = words_span(width as f32);
        assert_eq!(left, REACH, "a pane of {width} points");
    }
    for width in [861.0_f32, 900.0, 1390.0, 1800.0] {
        let (left, right) = words_span(width);
        assert_eq!((left, right - left), ((width - COLUMN) / 2.0, COLUMN), "a pane of {width} points");
    }
}
