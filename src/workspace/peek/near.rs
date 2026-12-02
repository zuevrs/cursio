//! Which rows of a long change are built. The body of a change is one scroll of rows of one height, and the change of a lock file is fifteen hundred of them (`MOST_DRAWN`):
//! to lay out and paint all of them for every frame, when a screen shows forty, made it the dearest frame of any window, and the memory of the first one a hundred megabytes.
//! The rows that are far from what is seen are stood for by a gap of their height, so that the scroll is as long as it was, the rows that are built keep their places and their
//! names, and what comes into view is built by the frame that shows it.

use super::*;
use std::ops::Range;

/// The least air that is built above and below what is seen, in design points. More is built where the body is taller: a screen above and a screen below.
const AIR: f32 = 240.0;

/// The height of a line that says what is not there (`said`), as near as it is known: it is only used to tell where the first row stands, and the air covers what it is out by.
pub(super) const SAID: f32 = 32.0;

/// The rows of a piece of `count` rows that are to be built: the first of them stands at `from` in the body, each is `row` high, and `view` is what is to be built (its top and
/// bottom, with the air in it), all in the same points. A piece that lies wholly above `view` has none and `count..count` says so, one wholly below it has `0..0`.
pub(super) fn rows_near(view: (f32, f32), from: f32, count: usize, row: f32) -> Range<usize> {
    if row <= 0.0 {
        return 0..count;
    }
    let first = (((view.0 - from) / row).floor().max(0.0) as usize).min(count);
    let end = (((view.1 - from) / row).ceil().max(0.0) as usize).min(count);
    first..end.max(first)
}

/// What stands for `rows` rows of `row` high that are not built.
pub(super) fn stand_in(rows: usize, row: f32) -> gpui_kit::Div {
    div().flex_none().w_full().h(px(rows as f32 * row))
}

impl Workspace {
    /// What the body of the change shows, with the air round it, as its top and bottom in design points from the top of the body; none where every row is to be built: while a
    /// find is open (the row that it takes the body to must be there), with the lines picked, with a comment written or being written (their rows stand between the lines) and
    /// with lines hidden (`apart`, `W`: the rows are not a line each).
    pub(super) fn peek_near(&self, peek: &Peek, area_h: f32, apart: bool) -> Option<(f32, f32)> {
        if peek.find.is_open() || peek.all || peek.writing.is_some() || apart {
            return None;
        }
        // The first frame of a change has not been drawn, so its scroll has no bounds yet: the card is as tall as the body can be.
        let seen = f32::from(peek.scroll.bounds().size.height);
        let seen = if seen > 0.0 { crate::scale::design(seen) } else { area_h };
        let at = crate::scale::design(-f32::from(peek.scroll.offset().y));
        let air = seen.max(AIR);
        Some((at - air, at + seen + air))
    }
}

#[cfg(test)]
mod tests {
    use super::rows_near;

    #[test]
    fn the_rows_that_reach_the_view_are_the_ones_that_are_built() {
        // A hundred rows of ten, the first at 50: they stand from 50 to 1050. What is to be built is 200 to 500.
        assert_eq!(rows_near((200.0, 500.0), 50.0, 100, 10.0), 15..45);
        // A row that is cut by the edge is built whole.
        assert_eq!(rows_near((205.0, 495.0), 50.0, 100, 10.0), 15..45);
    }

    #[test]
    fn a_piece_wholly_above_the_view_builds_none_and_so_does_one_below_it_and_each_says_where_it_ends() {
        assert_eq!(rows_near((2000.0, 2500.0), 50.0, 100, 10.0), 100..100, "above the view: every row is before the built ones");
        assert_eq!(rows_near((-900.0, -400.0), 50.0, 100, 10.0), 0..0, "below the view: every row is after the built ones");
    }

    #[test]
    fn the_air_above_the_first_row_and_the_view_past_the_last_do_not_reach_outside_the_piece() {
        assert_eq!(rows_near((-300.0, 100.0), 50.0, 100, 10.0), 0..5);
        assert_eq!(rows_near((900.0, 5000.0), 50.0, 100, 10.0), 85..100);
        assert_eq!(rows_near((0.0, 100.0), 50.0, 0, 10.0), 0..0, "a piece with no rows has none");
    }
}
