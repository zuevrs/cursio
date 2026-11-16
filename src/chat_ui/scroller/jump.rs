//! The ways that the list of a Thread is taken to a place, as arithmetic: whether a jump glides or cuts and how far, and how a page key counts the pages it
//! gives. The move itself is `wheel`'s; the list that is read for the numbers is the state's (`scroller.rs`). Nothing here asks the window anything.
//!
//! A jump glides when the way to it is known and can be seen: the places are counted in the heights that the list has, and a row that was never drawn has
//! none, so a way that comes out shorter than the rows in it could be is not a way to glide over (the list is put on the place at once, as it always was).
//! A way of more than `FAR_PAGES` pages is too far to be seen: the list is put one page short of its end and that last page is the move, so the eye gets the
//! arrival and not a blur, and the move never has to be the length of a book.
//!
//! A page key gives a page of the list's height less a margin, so that the last line that was read stays on the screen as the first of the next (the
//! reference's page: 36 points). A key that is held gives pages at the pace of a held key, and quicker the longer it is held, not a page for each repeat of
//! the keyboard: the repeats are the keyboard's own and come at any rate from 30 to 120 ms. The window is told of presses and not of a key that goes up, so a
//! held key is known by its presses: the first of them is a page and so is the next one that comes within `HELD` (a hand can tap that fast, and a held key's
//! first repeat comes later than that), and the ones after those are repeats.

use std::time::{Duration, Instant};

/// A jump of more than this many pages is not carried the whole way: the list is put one page short of its end and the rest is the move.
pub(in crate::chat_ui) const FAR_PAGES: f32 = 40.0;

/// A way of less than this many points is not worth a move: the list is put on its place at once.
const NEAR: f32 = 1.0;

/// The least that a row of the Thread is tall, in points, taken well under what the rows are: the rows of a Thread measured at 33 points each over a run of turns
/// (a tool line and a note are a line and a gap of it, an answer and a message are more), so that a way that is counted in measured rows is never cut for being
/// short of this. A way shorter than this for each row it crosses has rows in it that were not measured and counted nothing.
const LEAST_ROW: f32 = 16.0;

/// The room that a page leaves of the last line that was read, in points.
pub(in crate::chat_ui) const MARGIN: f32 = 36.0;

/// How long a page takes at the pace of a key that has just been pressed.
pub(in crate::chat_ui) const PAGE_TIME: Duration = Duration::from_millis(150);

/// How long a key must be held for its pace to be doubled: it goes from one to two times in this time, evenly.
const ACCELERATION: Duration = Duration::from_millis(400);

/// How many times quicker the pace of a held key gets.
const MOST: f32 = 2.0;

/// The longest that two presses of one key may be apart for the second to be a repeat of a key that is held (the keyboard's slowest repeat is 120 ms), and not a
/// press of its own.
pub(in crate::chat_ui) const HELD: Duration = Duration::from_millis(140);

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

/// What a Thread remembers of the page keys between two presses: which way the last went and when, and since when the key has been held.
#[derive(Debug, Default)]
pub(in crate::chat_ui) struct Pager {
    last: Option<(bool, Instant)>,
    /// How many presses in a row came within `HELD` of the one before, the way they go.
    quick: u32,
    held_since: Option<Instant>,
}

impl Pager {
    /// How many pages the press of the key that goes `down` (later in the Thread) at `now` gives. The first press is one, and so is the next one if it comes within
    /// `HELD`. A press after those that comes within `HELD` of the one before is a repeat of a key that is held: it gives what a held key would have gone in the
    /// time between the two, at a pace of a page in `PAGE_TIME` that is doubled over `ACCELERATION` of being held, so that a key that is held goes at a steady
    /// pace and not at the rate of the keyboard.
    pub(in crate::chat_ui) fn pages(&mut self, down: bool, now: Instant) -> f32 {
        let before = self.last.replace((down, now));
        let repeat = before.filter(|(was_down, at)| *was_down == down && now.saturating_duration_since(*at) <= HELD);
        let Some((_, at)) = repeat else {
            self.quick = 0;
            self.held_since = None;
            return 1.0;
        };
        self.quick += 1;
        if self.quick < 2 {
            return 1.0;
        }
        let since = *self.held_since.get_or_insert(at);
        let held = now.saturating_duration_since(since).as_secs_f32() / ACCELERATION.as_secs_f32();
        let pace = 1.0 + held.min(1.0) * (MOST - 1.0);
        now.saturating_duration_since(at).as_secs_f32() / PAGE_TIME.as_secs_f32() * pace
    }
}
