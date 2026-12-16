//! What the scrollbar of the Thread knows of how tall its rows are, which the list does not tell it.
//!
//! The list measures the rows that it lays out (the ones in sight and about four hundred points of them each way) and none of the others: a row that was never drawn has no height of its own,
//! and one that the list measured and then forgot (the pane changed its width, so every row is to be measured again) has none until it is drawn again. The scrollbar's thumb is a box over
//! the list's content, and the content is the sum of what the list has measured, so in a Thread of thousands of rows the thumb was a fifth of its track or more when the Thread opened, and
//! two screens up it had shrunk by a third or more and stood far higher on its track than the climb said: it jumped under the hand that went up, and did not say how long the Thread was.
//!
//! Here the height that a row had when it was drawn is kept, by the width of the pane that drew it (a dock that opens and shuts, a split, goes back to a width that it had), and the
//! scrollbar is told the content as those heights and, for each row that was never drawn at this width, the mean of them. A width that begins takes the heights of the one before it, so a
//! pane that has another width in every frame (a dock that glides) keeps the numbers of the Thread from one frame to the next. The list itself is not told anything: it keeps its rows, its
//! place and its way of moving as it did, so no row of a Thread moves by any of this, and only the handle that the scrollbar reads (`Thumb`) says other numbers. Where every row is known
//! the numbers are the list's own, as they were.
//!
//! A thumb that is dragged puts the list where the thumb's place says in these numbers, as a row and a distance into it (the list's own way from a place of the scrollbar to a row counts
//! the rows it has measured and no others, so it could not reach a row that was never drawn), and the numbers are held as they were when the drag began, as the list holds its own height.

use gpui_kit::{IntoElement, ListState, Styled as _, canvas};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

/// Two widths this near are one width: the layout does not measure to the last bit.
const SAME_WIDTH: f32 = 0.01;

/// How many widths keep the heights of their rows: the one that the pane has and the ones that it had lately.
const MOST_WIDTHS: usize = 4;

/// The height that a drag to the very end of the content asks of the list: farther than any content goes, so that the list takes it as the end and follows it again.
pub(super) const BEYOND: f32 = 1.0e9;

#[cfg(test)]
thread_local! {
    /// Whether the scrollbar goes by the list alone in this thread: the tests that show what the hints change turn them off to see the thumb without them.
    static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The scrollbar goes by the list alone while the returned guard lives (a test that says what the hints change).
#[cfg(test)]
pub(in crate::chat_ui) fn leave_out(off: bool) -> impl Drop {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            OFF.with(|set| set.set(self.0));
        }
    }
    Back(OFF.with(|set| set.replace(off)))
}

/// Whether the scrollbar goes by the hints. It always does in the program that is used; a test, and a picture that shows the thumb with and without them, can say no.
#[cfg(any(test, feature = "offscreen"))]
pub(super) fn wanted() -> bool {
    #[cfg(test)]
    {
        if OFF.with(std::cell::Cell::get) {
            return false;
        }
    }
    !matches!(std::env::var("CURSIO_THUMB_HINTS").as_deref(), Ok("0"))
}

#[cfg(not(any(test, feature = "offscreen")))]
pub(super) fn wanted() -> bool {
    true
}

/// The heights that the rows had at one width of the pane: the rows that were drawn at it, and, for the rest, what they were at the width before (`guessed`).
#[derive(Clone, Default)]
struct Column {
    width: f32,
    heights: BTreeMap<usize, f32>,
    /// What the heights add up to, kept as they come and go (a sum of values that all have a few bits, so that it is exact).
    total: f64,
    /// The rows whose height is the one that they had at the width that was drawn before this one, not drawn at this one yet.
    guessed: BTreeSet<usize>,
    /// How tall each row was when a frame drew it at this width, wherever it stood in the list (`Hints::drew`): the rows that an engine paints over the top of the box, which the list does
    /// not lay out, are here. Nothing but `height_of` reads it, so the thumb goes by the heights above and none of these.
    painted: BTreeMap<usize, f32>,
}

impl Column {
    /// A width that begins: every row has the height that it had at `near`, a guess that is better than none while the pane goes on changing its width.
    fn after(near: &Column, width: f32) -> Column {
        Column { width, heights: near.heights.clone(), total: near.total, guessed: near.heights.keys().copied().collect(), painted: BTreeMap::new() }
    }

    fn put(&mut self, row: usize, height: f32) {
        self.guessed.remove(&row);
        if let Some(old) = self.heights.insert(row, height) {
            self.total -= f64::from(old);
        }
        self.total += f64::from(height);
    }

    /// How many rows were drawn at this width.
    fn drawn(&self) -> usize {
        self.heights.len() - self.guessed.len()
    }

    fn forget(&mut self, rows: Range<usize>) {
        let gone: Vec<usize> = self.heights.range(rows.clone()).map(|(row, _)| *row).collect();
        for row in gone {
            self.guessed.remove(&row);
            if let Some(old) = self.heights.remove(&row) {
                self.total -= f64::from(old);
            }
        }
        let painted: Vec<usize> = self.painted.range(rows).map(|(row, _)| *row).collect();
        for row in painted {
            self.painted.remove(&row);
        }
    }

    /// `old` rows were replaced by `count` others: what was known of the replaced ones is gone, and the rows after them are where they now are.
    fn splice(&mut self, old: Range<usize>, count: usize) {
        self.forget(old.clone());
        let after = self.heights.split_off(&old.end);
        self.heights.extend(after.into_iter().map(|(row, height)| (row - old.len() + count, height)));
        let guessed_after = self.guessed.split_off(&old.end);
        self.guessed.extend(guessed_after.into_iter().map(|row| row - old.len() + count));
        let painted_after = self.painted.split_off(&old.end);
        self.painted.extend(painted_after.into_iter().map(|(row, height)| (row - old.len() + count, height)));
    }

    /// The mean height of the rows that were drawn, less the one at `last`: that is the row that holds the room under the end of the Thread (the line of the agent at work, the
    /// hold of a plugin, the room a bar gives up), which is a measure of no row.
    fn mean(&self, last: usize) -> Option<f64> {
        let (sum, rows) = match self.heights.get(&last) {
            Some(height) => (self.total - f64::from(*height), self.heights.len() - 1),
            None => (self.total, self.heights.len()),
        };
        (rows > 0).then(|| sum / rows as f64)
    }

    /// How tall the rows before `row` are in all, the mean for each that was never drawn.
    fn above(&self, row: usize, mean: f64) -> f64 {
        let (mut sum, mut known) = (0.0, 0);
        for (_, height) in self.heights.range(..row) {
            sum += f64::from(*height);
            known += 1;
        }
        sum + (row - known) as f64 * mean
    }
}

/// The heights as they were when a drag of the thumb began.
struct Held {
    column: Column,
    count: usize,
}

/// How tall the content is, and how far the list stands in it, in points, as the heights that are known and the mean of them for the rest make it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Extent {
    pub content: f32,
    pub offset: f32,
}

/// Where a place of the thumb puts the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) enum Spot {
    /// At the end of the content, which the list follows.
    End,
    /// On a row, this far into it.
    Row { item: usize, inset: f32 },
}

/// What the scrollbar of a list of rows keeps of the heights of the rows that were drawn. Where a row stands is its number in the list.
#[derive(Default)]
pub(in crate::chat_ui) struct Hints {
    /// How many rows the list has.
    count: usize,
    /// One column for each width that was drawn lately, the one drawn last at the end.
    columns: Vec<Column>,
    /// The heights that a drag of the thumb goes by, from its first move to its last.
    held: Option<Held>,
}

impl Hints {
    pub fn new(count: usize) -> Self {
        Self { count, ..Self::default() }
    }

    /// The list was made again over `count` rows: none of the heights is of a row that is there.
    pub fn reset(&mut self, count: usize) {
        self.count = count;
        self.columns.clear();
        self.held = None;
    }

    /// `old` rows of the list were replaced by `count`: the rows after them kept their heights and have other numbers.
    pub fn splice(&mut self, old: Range<usize>, count: usize) {
        for column in &mut self.columns {
            column.splice(old.clone(), count);
        }
        self.count = self.count.saturating_sub(old.len()) + count;
    }

    /// The list drew the rows from `first` on, in a pane `width` points wide, and they were this tall: of a list of `count` rows.
    pub fn see(&mut self, width: f32, count: usize, first: usize, heights: impl IntoIterator<Item = f32>) {
        if count != self.count {
            // Rows that came and went without this being told (it is told by every way that the list is changed): what is known of the rows past the end is not of rows that are there.
            self.count = count;
            for column in &mut self.columns {
                column.forget(count..usize::MAX);
            }
        }
        let column = self.drawn_at(width);
        for (row, height) in (first..).zip(heights) {
            column.put(row, height);
        }
    }

    /// The rows in `rows` were drawn by a frame in a pane `width` points wide, and each was this tall: of any rows of the list, in sight or over it (an engine that keeps what it painted
    /// paints some rows over the top of the box, and the list lays out none of them). Nothing of the thumb is changed by this: see `Column::painted`.
    pub fn drew(&mut self, width: f32, rows: impl IntoIterator<Item = (usize, f32)>) {
        let column = self.drawn_at(width);
        for (row, height) in rows {
            column.painted.insert(row, height);
        }
    }

    /// The column of a pane `width` wide, which becomes the one that was drawn last: made, with the heights of the one before as guesses, where this width has none.
    fn drawn_at(&mut self, width: f32) -> &mut Column {
        match self.columns.iter().position(|column| (column.width - width).abs() <= SAME_WIDTH) {
            Some(at) => {
                let column = self.columns.remove(at);
                self.columns.push(column);
            }
            None => {
                if self.columns.len() == MOST_WIDTHS {
                    self.columns.remove(0);
                }
                let column = match self.columns.last() {
                    Some(near) => Column::after(near, width),
                    None => Column { width, ..Column::default() },
                };
                self.columns.push(column);
            }
        }
        self.columns.last_mut().expect("a column was just made")
    }

    /// The column that the numbers come from, how many rows the list has, and whether the column is of this very width: the held one while a drag goes on, else the one of this width, else the
    /// one that was drawn last. A pane that glides has another width in each frame, and the list's own numbers at a width that it has just been given are of the rows that it has measured
    /// there, a fraction of the Thread: the thumb that went by them was made small and large again in each frame of the glide.
    fn column(&self, width: f32) -> Option<(&Column, usize, bool)> {
        if let Some(held) = &self.held {
            return Some((&held.column, held.count, true));
        }
        match self.columns.iter().find(|column| (column.width - width).abs() <= SAME_WIDTH) {
            Some(column) => Some((column, self.count, true)),
            None => self.columns.last().map(|column| (column, self.count, false)),
        }
    }

    /// How tall the row `row` was when a frame drew it in a pane `width` wide: as it was last drawn (`drew`), else as the list laid it out at this width (`see`). None for a row that was never
    /// drawn at this width, for one that the list does not have any more, and where the width has no column: a number from another width is not what an engine that kept the row at this one
    /// painted. A drag of the thumb does not hold it.
    pub fn height_of(&self, width: f32, row: usize) -> Option<f32> {
        if row >= self.count {
            return None;
        }
        let column = self.columns.iter().find(|column| (column.width - width).abs() <= SAME_WIDTH)?;
        column.painted.get(&row).copied().or_else(|| (!column.guessed.contains(&row)).then(|| column.heights.get(&row).copied()).flatten())
    }

    /// How tall the content is, and how far the list stands in it, for a list at row `top` and `inset` points into it, in a pane `width` wide. None where every row was drawn at this width
    /// (the list's own numbers are then the right ones, and are used) or none is (nothing was drawn yet).
    pub fn extent(&self, width: f32, top: usize, inset: f32) -> Option<Extent> {
        let (column, count, here) = self.column(width)?;
        if here && column.drawn() >= count {
            return None;
        }
        let mean = column.mean(count.saturating_sub(1))?;
        let content = column.total + (count - column.heights.len()) as f64 * mean;
        let offset = column.above(top.min(count), mean) + f64::from(inset);
        Some(Extent { content: content as f32, offset: offset as f32 })
    }

    /// Where the list goes when the thumb is put at `offset` points of the content, in a pane `width` wide whose list is `viewport` tall: the row that is `offset` points from the start, and how
    /// far into it. None where `extent` is none.
    pub fn spot_at(&self, width: f32, viewport: f32, offset: f32) -> Option<Spot> {
        let (column, count, here) = self.column(width)?;
        if here && column.drawn() >= count {
            return None;
        }
        let mean = column.mean(count.saturating_sub(1))?;
        let content = column.total + (count - column.heights.len()) as f64 * mean;
        let offset = f64::from(offset).max(0.0);
        if offset >= (content - f64::from(viewport)).max(0.0) - 1.0 {
            return Some(Spot::End);
        }
        let mut known = column.heights.iter().peekable();
        let mut from = 0.0;
        for row in 0..count {
            let height = match known.peek() {
                Some(&(&at, &height)) if at == row => {
                    known.next();
                    f64::from(height)
                }
                _ => mean,
            };
            if from + height > offset || row + 1 == count {
                return Some(Spot::Row { item: row, inset: (offset - from).clamp(0.0, height) as f32 });
            }
            from += height;
        }
        None
    }

    /// Whether the heights that are kept add up to more than `held` points, which is all that the list holds: the list has then forgotten rows that were drawn, and its own numbers are of a
    /// part of the Thread (a pane that changes its width in every frame makes the list measure its rows again, and it holds a box and a little over it).
    pub fn knows_more_than(&self, width: f32, held: f32) -> bool {
        self.column(width).is_some_and(|(column, ..)| column.total > f64::from(held))
    }

    /// A drag of the thumb began: the numbers stay as they are until it ends, as the list's own height does, so that the thumb does not run from under the hand while rows are drawn.
    pub fn hold(&mut self, width: f32) {
        self.held = self.column(width).map(|(column, count, _)| Held { column: column.clone(), count });
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    #[cfg(test)]
    pub fn known(&self, width: f32) -> usize {
        self.columns.iter().find(|column| (column.width - width).abs() <= SAME_WIDTH).map_or(0, Column::drawn)
    }
}

/// The mark that reads the heights of the rows after the list has laid them out in a frame and keeps them. It stands after the list among the children of its box, so that it is prepared
/// after the list is, and it draws and takes nothing.
pub(super) fn watch(list: ListState, hints: Rc<RefCell<Hints>>) -> impl IntoElement {
    canvas(
        move |_, _, _| {
            let width = f32::from(list.viewport_bounds().size.width);
            if width <= 0.0 {
                return;
            }
            let first = list.logical_scroll_top().item_ix;
            let mut heights = Vec::new();
            for row in first..list.item_count() {
                let Some(at) = list.bounds_for_item(row) else { break };
                heights.push(f32::from(at.size.height));
            }
            hints.borrow_mut().see(width, list.item_count(), first, heights);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// What the scrollbar of `list` is given: how tall the list is in its box, and how tall its content is and how far it stands in it, by the hints where they say and by the list itself where they do
/// not. The blank under the end is not taken off here.
pub(super) fn numbers(list: &ListState, hints: &Hints) -> (f32, f32, f32) {
    let viewport = list.viewport_bounds().size;
    let own = (f32::from(viewport.height), f32::from(viewport.height + list.max_offset_for_scrollbar().y), -f32::from(list.scroll_px_offset_for_scrollbar().y));
    if !wanted() || has_every_row(list, hints) {
        return own;
    }
    let top = list.logical_scroll_top();
    match hints.extent(f32::from(viewport.width), top.item_ix, f32::from(top.offset_in_item)) {
        Some(extent) => (own.0, extent.content.max(own.0), extent.offset),
        None => own,
    }
}

/// Whether the list has measured every one of its rows. It has where what it holds is less than its box and the overdraw (`LIST_OVERDRAW`) together: it measures its box and that much more
/// below the row at its top, and that much above it, so a list that holds less has run out of rows on both sides. Its own numbers are then the Thread's, to the point. Not where the hints
/// know of more rows than it holds by the overdraw: it has forgotten them (the pane has another width in every frame of a glide, and what the list holds then falls and rises about the
/// line that this counts by), and the thumb that went by it in one frame and by the hints in the next was made small and large again.
fn has_every_row(list: &ListState, hints: &Hints) -> bool {
    let size = list.viewport_bounds().size;
    let held = size.height + list.max_offset_for_scrollbar().y;
    held < size.height + super::LIST_OVERDRAW && !hints.knows_more_than(f32::from(size.width), f32::from(held + super::LIST_OVERDRAW))
}

/// Where the list goes when the thumb of the scrollbar is put at `offset` points of the content that `numbers` gives: by the hints where they say, and none where the list's own way is the right one.
pub(super) fn spot(list: &ListState, hints: &Hints, offset: f32) -> Option<Spot> {
    if !wanted() || has_every_row(list, hints) {
        return None;
    }
    let viewport = list.viewport_bounds().size;
    hints.spot_at(f32::from(viewport.width), f32::from(viewport.height), offset)
}

/// A drag of the thumb begins: the hints that it goes by are held where they are until it ends (`Hints::hold`).
pub(super) fn hold(list: &ListState, hints: &mut Hints) {
    if wanted() {
        hints.hold(f32::from(list.viewport_bounds().size.width));
    }
}
