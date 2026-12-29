//! Long output folded to its first and last lines, when a person asks for it (`OutputLens::Long`).
//!
//! The fold is a way of LOOKING and changes nothing in the terminal: every row of the output stays in the grid, whole, so the
//! selection, the find bar, the copy of a block and what an agent is asked about a failed one all read the whole output. What
//! changes is which rows the pane shows: the rows between the first `KEPT` and the last `KEPT` of a block's output are left
//! out, and ONE row says how many (`more_text`). A pane has no place to leave rows out of what it draws but here, so the
//! screen is rebuilt from these stretches (`Screen`) and everything that maps a row of the pane to a line of the grid asks it.
//!
//! This file is arithmetic: which rows a block of so many rows folds to (`fold_plan`), what each row of a pane shows once some
//! stretches are left out (`Screen`), how far a scroll goes over them (`scrolled`) and which pane size a verdict was given for
//! (`Seen`). It knows no window; `screen_of` is the one place it reads a terminal, to find the blocks that are folded.

use super::{Blocks, OutputLens, Tick};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::{Term, TermMode};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// How many rows of the output stay at each end of a fold. A third of a small pane and a fifth of a tall one: enough of the
/// head to see which command's output it is and enough of the tail to see how it ended (a build's last lines are its verdict),
/// and few enough that the fold is worth a click. Tern's own count is not in its changelog, only "first and last lines".
pub const KEPT: usize = 8;

/// The fewest rows a fold leaves out. With one the row that says so would say "1 more lines" and take the place of a row that
/// was already one row; the fold exists to save room, and it saves none below two.
pub const LEAST_HIDDEN: usize = 2;

/// What a block's output folds to: this many rows from its start, this many from its end, and this many left out between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    pub head: usize,
    pub tail: usize,
    pub hidden: usize,
}

/// How a block of `total_rows` rows of output folds, on a pane that had `screen_rows` rows: nothing when it is not longer than
/// two screens (exactly two is not long, two and a row is), nor when there are not `LEAST_HIDDEN` rows between the two ends
/// (a block shorter than `2 * KEPT + LEAST_HIDDEN` has no middle). A `screen_rows` of 0 asks only the second question: it is
/// what a fold that was already asked for is drawn by, when the pane has changed size since.
pub fn fold_plan(total_rows: usize, screen_rows: usize) -> Option<Fold> {
    if total_rows <= screen_rows.saturating_mul(2) {
        return None;
    }
    let hidden = total_rows.checked_sub(2 * KEPT)?;
    (hidden >= LEAST_HIDDEN).then_some(Fold { head: KEPT, tail: KEPT, hidden })
}

/// What the one row in the middle of a fold says.
pub fn more_text(hidden: usize) -> String {
    format!("{hidden} more lines")
}

/// A stretch of the grid that a fold leaves out: the lines `first..=last`, of the block that `started` at `key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub first: i32,
    pub last: i32,
    pub key: u64,
}

impl Hidden {
    /// How many rows it leaves out.
    pub fn count(&self) -> usize {
        usize::try_from(self.last - self.first + 1).unwrap_or(0)
    }

    /// Whether the fold leaves this line of the grid out.
    pub fn holds(&self, line: i32) -> bool {
        (self.first..=self.last).contains(&line)
    }
}

/// The stretch that a fold of the block `key` leaves out, when its output (the grid lines `first..=last`) folds at all.
pub fn stretch(key: u64, first: i32, last: i32) -> Option<Hidden> {
    let total = usize::try_from(last - first + 1).ok()?;
    let fold = fold_plan(total, 0)?;
    Some(Hidden { first: first + fold.head as i32, last: last - fold.tail as i32, key })
}

/// What one row of the pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// A line of the grid, as it is.
    Line(i32),
    /// The one row that says how many rows `Screen::hidden[n]` leaves out.
    More(usize),
}

/// The rows of a pane when some stretches of the grid are left out: what each row shows, top to bottom. It has fewer rows than
/// the pane when what there is to show is less than the pane is tall.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Screen {
    /// The stretches left out, in the order of the grid, none touching another.
    pub hidden: Vec<Hidden>,
    pub rows: Vec<Shown>,
}

impl Screen {
    /// The pane's rows, `rows` of them at most, whose last row is the grid line `anchor` (`display_offset` says which one it is:
    /// the last line of the screen less how far back the pane looks). The grid reaches from `topmost` to `bottommost`. Counting
    /// up from the anchor puts what is below the folds where the unfolded pane has it and shows more of the history above them;
    /// where the top of the history is reached first, the rest of the pane is what lies below the anchor.
    pub fn new(mut hidden: Vec<Hidden>, topmost: i32, bottommost: i32, anchor: i32, rows: usize) -> Screen {
        hidden.sort_by_key(|stretch| stretch.first);
        // Two folds are two blocks, which do not overlap; a stretch that does is not trusted.
        let mut apart: Vec<Hidden> = Vec::with_capacity(hidden.len());
        for stretch in hidden {
            if apart.last().is_none_or(|last| last.last < stretch.first) {
                apart.push(stretch);
            }
        }
        let mut screen = Screen { hidden: apart, rows: Vec::new() };
        if rows == 0 || topmost > bottommost {
            return screen;
        }
        let mut up: Vec<Shown> = Vec::with_capacity(rows);
        let mut at = anchor.clamp(topmost, bottommost);
        let mut below = at + 1;
        loop {
            let shown = screen.shown_at(at);
            if up.is_empty() {
                below = screen.last_of(shown) + 1;
            }
            up.push(shown);
            let first = screen.first_of(shown);
            if up.len() == rows || first <= topmost {
                break;
            }
            at = first - 1;
        }
        up.reverse();
        let mut at = below;
        while up.len() < rows && at <= bottommost {
            let shown = screen.shown_at(at);
            up.push(shown);
            at = screen.last_of(shown) + 1;
        }
        screen.rows = up;
        screen
    }

    /// What the row for this grid line is: the line, or the row of the stretch that holds it.
    fn shown_at(&self, line: i32) -> Shown {
        match self.hidden.iter().position(|stretch| stretch.holds(line)) {
            Some(index) => Shown::More(index),
            None => Shown::Line(line),
        }
    }

    fn first_of(&self, shown: Shown) -> i32 {
        match shown {
            Shown::Line(line) => line,
            Shown::More(index) => self.hidden[index].first,
        }
    }

    fn last_of(&self, shown: Shown) -> i32 {
        match shown {
            Shown::Line(line) => line,
            Shown::More(index) => self.hidden[index].last,
        }
    }

    /// The row that shows this grid line, none when it is not shown: above or below the pane, or left out by a fold.
    pub fn row_of(&self, line: i32) -> Option<usize> {
        self.rows.iter().position(|shown| *shown == Shown::Line(line))
    }

    /// The row that shows this grid line, or the row of the fold that leaves it out; -1 for a line above the pane and one past the
    /// last row for a line below it: where a block's rows are laid against the pane, whatever of the block is in view.
    pub fn row_near(&self, line: i32) -> i32 {
        let found = self.rows.iter().position(|shown| match shown {
            Shown::Line(at) => *at == line,
            Shown::More(index) => self.hidden[*index].holds(line),
        });
        match (found, self.lines()) {
            (Some(row), _) => row as i32,
            (None, Some((first, _))) if line < first => -1,
            _ => self.rows.len() as i32,
        }
    }

    /// The grid line a pointer on this row is on: the line of a row that shows one, and the first of the lines that a fold's row
    /// stands for (a selection that goes on across the row goes through all of them).
    pub fn line_at(&self, row: usize) -> Option<i32> {
        self.rows.get(row).map(|shown| self.first_of(*shown))
    }

    /// The first and the last grid line that the pane covers, left-out ones in between included.
    pub fn lines(&self) -> Option<(i32, i32)> {
        let first = self.rows.first()?;
        let last = self.rows.last()?;
        Some((self.first_of(*first), self.last_of(*last)))
    }

    /// Each fold's row in the pane, with its stretch.
    pub fn more_rows(&self) -> impl Iterator<Item = (usize, &Hidden)> + '_ {
        self.rows.iter().enumerate().filter_map(|(row, shown)| match shown {
            Shown::More(index) => Some((row, &self.hidden[*index])),
            Shown::Line(_) => None,
        })
    }
}

/// The grid line that the last row of the pane stands on once the pane has been scrolled `up` rows (down when it is negative),
/// the pane being what `Screen::new` makes of `hidden`: a fold is one row and scrolls as one, however many lines it leaves out.
/// A row that is a fold stands on the last line of its stretch. The pane does not go past the ends of the grid.
pub fn scrolled(hidden: &[Hidden], topmost: i32, bottommost: i32, anchor: i32, up: i32) -> i32 {
    let held = |line: i32| hidden.iter().find(|stretch| stretch.holds(line));
    let mut at = anchor.clamp(topmost, bottommost);
    if let Some(stretch) = held(at) {
        at = stretch.last;
    }
    for _ in 0..up.unsigned_abs() {
        if up > 0 {
            let first = held(at).map_or(at, |stretch| stretch.first);
            if first <= topmost {
                break;
            }
            at = first - 1;
        } else {
            let last = held(at).map_or(at, |stretch| stretch.last);
            if last >= bottommost {
                break;
            }
            at = last + 1;
        }
        if let Some(stretch) = held(at) {
            at = stretch.last;
        }
    }
    at.clamp(topmost, bottommost)
}

/// What `Scroll::Delta` is to be given, in lines of the grid (it counts those, up into the history being positive), to scroll a
/// pane that has these folds by `up` rows: how many lines the last row's place moves by (`scrolled`).
pub fn lines_for(hidden: &[Hidden], topmost: i32, bottommost: i32, anchor: i32, up: i32) -> i32 {
    anchor.clamp(topmost, bottommost) - scrolled(hidden, topmost, bottommost, anchor, up)
}

/// The blocks that are folded, as far as the pane draws them: each fold's stretch, in a `Screen` of the terminal as it is now. None
/// when nothing is folded or can be: no folded block is in the history any more, or the program has a screen of its own (an editor,
/// a pager) or takes the mouse, whose rows are reported to it as the pane shows them. This reads the rows for the blocks each time it is
/// called; the window asks `screen_with` for the blocks that `Found` keeps (g3), so this one is for the tests of the fold only.
#[cfg(any(test, test_support))]
pub fn screen_of<T: EventListener>(term: &Term<T>, keys: &[u64]) -> Option<Screen> {
    screen_with(term, keys, || Arc::new(Blocks::of(term)))
}

/// The same, with the blocks of the terminal given by whoever keeps them for the state its rows are in (`Found`): a frame that asks three times
/// reads the rows once. `blocks` is not called when nothing can be folded.
pub fn screen_with<T: EventListener>(term: &Term<T>, keys: &[u64], blocks: impl FnOnce() -> Arc<Blocks>) -> Option<Screen> {
    let hidden = hidden_with(term, keys, blocks);
    if hidden.is_empty() {
        return None;
    }
    let grid = term.grid();
    let rows = term.screen_lines();
    let anchor = rows as i32 - 1 - grid.display_offset() as i32;
    Some(Screen::new(hidden, grid.topmost_line().0, grid.bottommost_line().0, anchor, rows))
}

/// The stretches that the folds of these `keys` leave out of the grid as it is now, none when nothing is folded or can be (`screen_of`).
pub fn hidden_with<T: EventListener>(term: &Term<T>, keys: &[u64], blocks: impl FnOnce() -> Arc<Blocks>) -> Vec<Hidden> {
    if keys.is_empty() || term.mode().intersects(TermMode::ALT_SCREEN | TermMode::MOUSE_MODE) {
        return Vec::new();
    }
    let blocks = blocks();
    keys.iter()
        .filter_map(|&key| {
            // Two commands that were said within one millisecond have one key (a paste of several lines does that): the fold is of the one
            // of them that has enough output to fold, so a short block never stands in the place of a long one.
            blocks.list.iter().filter(|block| block.started == Some(key) && !block.running).find_map(|block| {
                let (first, last) = block.output_range?;
                stretch(key, first.0, last.0)
            })
        })
        .collect()
}

/// The `display_offset` of a pane that has these folds and begins on the grid line `first` (the row of a fold when `first` is one of the lines
/// it leaves out): what keeps the first row of the pane where it is when a fold comes or goes in a pane that is scrolled back. The pane is
/// counted down from that row (a fold is one row, however many lines it leaves out), and its last row is where the offset is taken from, as
/// `screen_of` takes it. A pane that has not `rows` rows below `first` is the pane at the foot of the grid: offset 0.
pub fn offset_keeping_top(hidden: &[Hidden], topmost: i32, bottommost: i32, rows: usize, first: i32) -> usize {
    if rows == 0 || topmost > bottommost {
        return 0;
    }
    // The stretches as the screen keeps them (in order, none touching another), and the rows counted down from the row that holds `first`.
    let screen = Screen::new(hidden.to_vec(), topmost, bottommost, bottommost, 0);
    let mut at = screen.first_of(screen.shown_at(first.clamp(topmost, bottommost)));
    let mut last = at;
    for row in 0..rows {
        last = screen.last_of(screen.shown_at(at));
        if row + 1 < rows {
            if last >= bottommost {
                return 0;
            }
            at = last + 1;
        }
    }
    usize::try_from(rows as i32 - 1 - last).unwrap_or(0)
}

/// The block that the palette's `Fold or unfold long output` acts on, among the blocks of a pane (`ticks`, the oldest first): the one
/// that has `pointer` (a line of the grid) among its rows, when that one has the fold; else the last one that has it, which is the one
/// that ended most lately. A block the pointer is on that has no fold is no reason to leave the others alone, as the command that
/// selects an output does when the pointer is on a block with none. The block's `started` is what its fold is kept by, so a block
/// whose start the shell did not say, which never has the lens, is never the one.
pub fn pick(ticks: &[Tick], pointer: Option<Line>) -> Option<u64> {
    let long = || ticks.iter().filter(|tick| tick.lens == Some(OutputLens::Long));
    let under = pointer.and_then(|line| long().find(|tick| (tick.rows().0..=tick.rows().1).contains(&line)));
    under.or_else(|| long().next_back()).and_then(|tick| tick.started)
}

/// A block, as far as a verdict given to it has to outlast a resize of the pane: what a shell said of it, which no reflow changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockId {
    pub started: Option<u64>,
    pub ended: Option<u64>,
    pub exit: Option<i32>,
}

/// The output as text with its middle left out, by the lines of the text (a line that wraps is one): the first `KEPT`, the row
/// that says how many are left out, and the last `KEPT`. A text that does not fold is given back as it is. The pane folds by its
/// rows (`Screen`); this is the same fold for a text, which is what a lens is asked for (`apply_lens`).
pub fn folded_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(fold) = fold_plan(lines.len(), 0) else {
        return text.to_string();
    };
    let mut out: Vec<String> = lines[..fold.head].iter().map(|line| (*line).to_string()).collect();
    out.push(more_text(fold.hidden));
    out.extend(lines[lines.len() - fold.tail..].iter().map(|line| (*line).to_string()));
    out.join("\n")
}

/// How tall the pane was when a block was first looked at once it had ended, for each block that has been (the most recent
/// `Seen::CAP`). "Longer than two screens" is said of the screen the output ended on: a pane that is made taller afterwards
/// does not take the lens away from a block, or the fold from one that is folded.
#[derive(Default)]
pub struct Seen {
    rows: HashMap<BlockId, usize>,
    order: VecDeque<BlockId>,
}

impl Seen {
    pub const CAP: usize = 256;

    /// The height of the pane for this block: what it was the first time it was asked, `now` if this is the first.
    pub fn screen_rows(&mut self, id: BlockId, now: usize) -> usize {
        if let Some(&rows) = self.rows.get(&id) {
            return rows;
        }
        while self.rows.len() >= Self::CAP {
            match self.order.pop_front() {
                Some(old) => {
                    self.rows.remove(&old);
                }
                None => break,
            }
        }
        self.order.push_back(id);
        self.rows.insert(id, now);
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretch_of(first: i32, last: i32) -> Hidden {
        Hidden { first, last, key: 1 }
    }

    #[test]
    fn a_block_folds_only_above_two_screens_and_only_with_a_middle() {
        // (total rows, screen rows, what it folds to)
        let table = [
            (48, 24, None),                // exactly two screens is not long
            (49, 24, Some((8, 8, 33))),    // two screens and a row is
            (3000, 24, Some((8, 8, 2984))),
            (0, 24, None),
            (10, 5, None),                 // exactly two screens
            (11, 5, None),                 // long, but shorter than the two ends
            (15, 5, None),
            (16, 5, None),                 // the two ends are all of it
            (17, 5, None),                 // one row left out would say "1 more lines"
            (18, 5, Some((8, 8, 2))),      // the fewest
            (5, 0, None),                  // no screen asked: only the middle matters
            (18, 0, Some((8, 8, 2))),
            (17, 0, None),
            (1, 0, None),
        ];
        for (total, screen, want) in table {
            let got = fold_plan(total, screen).map(|fold| (fold.head, fold.tail, fold.hidden));
            assert_eq!(got, want, "{total} rows on a pane of {screen}");
        }
    }

    #[test]
    fn the_row_in_the_middle_never_says_one_line() {
        for total in 0..200 {
            for screen in 0..30 {
                if let Some(fold) = fold_plan(total, screen) {
                    assert!(fold.hidden >= 2, "{total} on {screen}");
                    assert_eq!(fold.head + fold.hidden + fold.tail, total);
                }
            }
        }
        assert_eq!(more_text(2984), "2984 more lines");
        assert_eq!(more_text(2), "2 more lines");
    }

    #[test]
    fn a_stretch_is_what_lies_between_the_two_ends_of_the_output() {
        // An output on the grid lines 3 to 3002: the first 8 (3 to 10) and the last 8 (2995 to 3002) stay.
        let hidden = stretch(7, 3, 3002).unwrap();
        assert_eq!((hidden.first, hidden.last, hidden.count()), (11, 2994, 2984));
        assert_eq!(hidden.key, 7);
        // A block of rows in the history, with negative line numbers.
        let hidden = stretch(7, -50, -1).unwrap();
        assert_eq!((hidden.first, hidden.last, hidden.count()), (-42, -9, 34));
        assert_eq!(stretch(7, 0, 16), None, "17 rows leave one out");
        assert!(stretch(7, 0, 17).is_some());
    }

    #[test]
    fn without_a_fold_the_screen_is_what_the_grid_has() {
        // 24 rows, 100 lines of history: the lines 0 to 23 at the bottom, and further up when the pane is scrolled back.
        let screen = Screen::new(Vec::new(), -100, 23, 23, 24);
        let want: Vec<Shown> = (0..24).map(Shown::Line).collect();
        assert_eq!(screen.rows, want);
        let back = Screen::new(Vec::new(), -100, 23, 13, 24);
        assert_eq!(back.rows.first(), Some(&Shown::Line(-10)));
        assert_eq!(back.rows.last(), Some(&Shown::Line(13)));
        assert_eq!(back.lines(), Some((-10, 13)));
    }

    #[test]
    fn a_fold_is_one_row_and_the_pane_shows_more_history_above_it() {
        // The lines 5 to 14 are left out; the last row is the last line of the screen.
        let screen = Screen::new(vec![stretch_of(5, 14)], -100, 23, 23, 24);
        assert_eq!(screen.rows.len(), 24);
        assert_eq!(screen.rows[23], Shown::Line(23));
        assert_eq!(screen.rows[15], Shown::Line(15));
        assert_eq!(screen.rows[14], Shown::More(0));
        assert_eq!(screen.rows[13], Shown::Line(4));
        assert_eq!(screen.rows[0], Shown::Line(-9), "the nine rows that the fold saved are more of the history above it");
        assert_eq!(screen.row_of(15), Some(15));
        assert_eq!(screen.row_of(4), Some(13));
        assert_eq!(screen.row_of(9), None, "a line that is left out has no row of its own");
        let folds: Vec<(usize, &Hidden)> = screen.more_rows().collect();
        assert_eq!(folds.iter().map(|(row, stretch)| (*row, stretch.count())).collect::<Vec<_>>(), vec![(14, 10)]);
        assert!(folds[0].1.holds(9) && !folds[0].1.holds(4), "the fold's row stands for line 9 and not for line 4");
        assert_eq!(screen.line_at(14), Some(5), "a pointer on the fold's row is at the first line it leaves out");
        assert_eq!(screen.line_at(13), Some(4));
        assert_eq!(screen.line_at(24), None);
        assert_eq!(screen.lines(), Some((-9, 23)));
        assert_eq!(screen.more_rows().map(|(row, _)| row).collect::<Vec<_>>(), vec![14]);
    }

    #[test]
    fn a_line_has_a_row_near_it_even_when_it_is_out_of_the_pane() {
        let screen = Screen::new(vec![stretch_of(5, 14)], -100, 23, 23, 24);
        assert_eq!(screen.row_near(23), 23);
        assert_eq!(screen.row_near(4), 13);
        assert_eq!(screen.row_near(9), 14, "a line that is left out is on the row of its fold");
        assert_eq!(screen.row_near(-50), -1, "above the pane");
        assert_eq!(screen.row_near(40), 24, "below the pane: the row after the last");
        assert_eq!(Screen::default().row_near(3), 0);
    }

    #[test]
    fn a_fold_above_the_pane_changes_nothing_in_it() {
        let screen = Screen::new(vec![stretch_of(-60, -20)], -100, 23, 23, 24);
        let want: Vec<Shown> = (0..24).map(Shown::Line).collect();
        assert_eq!(screen.rows, want);
        assert_eq!(screen.more_rows().count(), 0);
    }

    #[test]
    fn a_pane_that_reaches_the_top_of_the_history_is_filled_from_below() {
        // The history ends at -5, the fold hides 5 to 14: counting up from 23 gives 9 + 1 + 10 rows, and there is nothing below.
        let screen = Screen::new(vec![stretch_of(5, 14)], -5, 23, 23, 24);
        assert_eq!(screen.rows.len(), 20);
        assert_eq!(screen.rows[0], Shown::Line(-5));
        assert_eq!(screen.rows[10], Shown::More(0));
        // The pane is scrolled back to the fold itself: its row is the last, and what lies below it fills the rest.
        let back = Screen::new(vec![stretch_of(5, 14)], -5, 23, 10, 24);
        assert_eq!(back.rows[10], Shown::More(0));
        assert_eq!(back.rows[11], Shown::Line(15));
        assert_eq!(back.rows.last(), Some(&Shown::Line(23)));
        assert_eq!(back.rows.len(), 20);
    }

    #[test]
    fn two_folds_and_a_stretch_that_is_not_trusted() {
        let two = Screen::new(vec![stretch_of(30, 40), stretch_of(5, 14)], -100, 59, 59, 40);
        assert_eq!(two.hidden.iter().map(|stretch| stretch.first).collect::<Vec<_>>(), vec![5, 30]);
        assert_eq!(two.more_rows().count(), 2, "both are in a pane of 40 rows: 19 + 1 + 15 + 1 + 4");
        assert_eq!(two.rows.len(), 40);
        // Two stretches that overlap are two folds of one block's rows: the second is dropped.
        let overlapping = Screen::new(vec![stretch_of(5, 20), stretch_of(10, 30)], -100, 59, 59, 24);
        assert_eq!(overlapping.hidden.len(), 1);
        assert_eq!(Screen::new(vec![stretch_of(5, 14)], -100, 23, 23, 0).rows.len(), 0);
    }

    #[test]
    fn a_scroll_counts_a_fold_as_one_row() {
        let hidden = [stretch_of(5, 14)];
        // From the line 16 up: 15, then the fold (standing on its last line, 14), then 4.
        assert_eq!(scrolled(&hidden, -100, 23, 16, 1), 15);
        assert_eq!(scrolled(&hidden, -100, 23, 16, 2), 14);
        assert_eq!(scrolled(&hidden, -100, 23, 16, 3), 4);
        assert_eq!(scrolled(&hidden, -100, 23, 16, 4), 3);
        // And back down: from 4 the fold is the next row, then 15.
        assert_eq!(scrolled(&hidden, -100, 23, 4, -1), 14);
        assert_eq!(scrolled(&hidden, -100, 23, 4, -2), 15);
        // The last row on a line inside the fold stands on the fold, and goes up from its first line.
        assert_eq!(scrolled(&hidden, -100, 23, 9, 0), 14);
        assert_eq!(scrolled(&hidden, -100, 23, 9, 1), 4);
        // Nothing past the ends.
        assert_eq!(scrolled(&hidden, -100, 23, 16, 1_000), -100);
        assert_eq!(scrolled(&hidden, -100, 23, 16, -1_000), 23);
        assert_eq!(scrolled(&[], -100, 23, 23, 5), 18, "with no fold a row is a line");
        // The grid's own scroll is counted in lines: from 16 up three rows is 12 lines.
        assert_eq!(lines_for(&hidden, -100, 23, 16, 3), 12);
        assert_eq!(lines_for(&hidden, -100, 23, 16, -3), -3);
        assert_eq!(lines_for(&hidden, -100, 23, 16, -1_000), -(23 - 16), "down to the end of the grid and no further");
        assert_eq!(lines_for(&[], -100, 23, 23, 5), 5);
    }

    #[test]
    fn a_verdict_keeps_the_height_of_the_pane_it_was_given_on() {
        let mut seen = Seen::default();
        let id = BlockId { started: Some(1), ended: Some(2), exit: Some(0) };
        assert_eq!(seen.screen_rows(id, 24), 24);
        assert_eq!(seen.screen_rows(id, 60), 24, "a taller pane afterwards does not change it");
        let other = BlockId { started: Some(3), ..id };
        assert_eq!(seen.screen_rows(other, 60), 60);
    }

    #[test]
    fn the_text_of_a_fold_is_its_ends_and_the_row_between() {
        let text: String = (1..=40).map(|n| format!("line {n}\n")).collect();
        let folded = folded_text(&text);
        let lines: Vec<&str> = folded.lines().collect();
        assert_eq!(lines.len(), 8 + 1 + 8);
        assert_eq!(lines[0], "line 1");
        assert_eq!(lines[7], "line 8");
        assert_eq!(lines[8], "24 more lines");
        assert_eq!(lines[9], "line 33");
        assert_eq!(lines[16], "line 40");
        let short: String = (1..=17).map(|n| format!("line {n}\n")).collect();
        assert_eq!(folded_text(&short), short, "17 lines leave one out: not folded");
        assert_eq!(folded_text(""), "");
    }

    #[test]
    fn the_blocks_that_are_kept_in_mind_are_bounded() {
        let mut seen = Seen::default();
        let id = |n: u64| BlockId { started: Some(n), ended: Some(n + 1), exit: Some(0) };
        for n in 0..(Seen::CAP as u64 + 10) {
            seen.screen_rows(id(n), 24);
        }
        assert_eq!(seen.rows.len(), Seen::CAP);
        assert_eq!(seen.screen_rows(id(0), 99), 99, "the oldest was let go, and is asked as new");
        assert_eq!(seen.screen_rows(id(Seen::CAP as u64 + 9), 99), 24, "the newest is still there");
    }
}
