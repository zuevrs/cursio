//! The ways that the list of a Thread is taken to a place, as arithmetic: whether a jump glides or cuts and how far, and how long a page is. The move itself is
//! `wheel`'s; the list that is read for the numbers is the state's (`scroller.rs`). Nothing here asks the window anything.
//!
//! A jump glides when the way to it is known and can be seen: the places are counted in the heights that the list has, and a row that was never drawn has
//! none, so a way that comes out shorter than the rows in it could be is not a way to glide over (the list is put on the place at once, as it always was).
//! A way of more than `FAR_PAGES` pages is too far to be seen: the list is put one page short of its end and that last page is the move, so the eye gets the
//! arrival and not a blur, and the move never has to be the length of a book.

/// A jump of more than this many pages is not carried the whole way: the list is put one page short of its end and the rest is the move.
pub(in crate::chat_ui) const FAR_PAGES: f32 = 40.0;

/// A way of less than this many points is not worth a move: the list is put on its place at once.
const NEAR: f32 = 1.0;

/// The least that a row of the Thread is tall, in points: every row but the last is padded by 32 below it (`pb_8` in the row's wrapper, `scroller.rs`) and has some
/// content over that. A way shorter than this for each row it crosses has rows in it that were not measured.
const LEAST_ROW: f32 = 40.0;

/// The room that a page leaves of the last line that was read, in points.
pub(in crate::chat_ui) const MARGIN: f32 = 36.0;

/// What a jump does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) enum Way {
    /// The list is put on the place at once: the way is too short to be worth a move, or is not known.
    Cut,
    /// A move of `by` points (later in the Thread when it is more than nothing). Where `first` is set, the list is put at that place (counted from the start of
    /// the rows) at once and the move begins there: the way was longer than `FAR_PAGES` pages.
    Glide { first: Option<f32>, by: f32 },
}

/// How a jump from the place `from` to the place `to` (both counted from the start of the rows, in points) goes, in a list that shows `page` points and has
/// `rows` rows between the two.
pub(in crate::chat_ui) fn way(from: f32, to: f32, page: f32, rows: usize) -> Way {
    let by = to - from;
    if !by.is_finite() || !page.is_finite() || page <= 0.0 || by.abs() < NEAR {
        return Way::Cut;
    }
    // A way that has more rows in it than its length could hold has rows that were never drawn, which count nought.
    if by.abs() < LEAST_ROW * rows.saturating_sub(1) as f32 {
        return Way::Cut;
    }
    if by.abs() > FAR_PAGES * page {
        let last = page.copysign(by);
        return Way::Glide { first: Some(to - last), by: last };
    }
    Way::Glide { first: None, by }
}

/// How far a page key takes the list: the height of the list less the margin, and never less than half of it (a pane of a few lines still pages).
pub(in crate::chat_ui) fn page_length(height: f32) -> f32 {
    if !height.is_finite() || height <= 0.0 {
        return 0.0;
    }
    (height - MARGIN).max(height * 0.5)
}
