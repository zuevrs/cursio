//! The unchanged lines around the changes of a file, which `git diff` leaves out: it prints three of them on each side of a piece.
//!
//! A person who reads a change often wants a few more: the line above a changed condition, the end of the function under it. The lines are
//! asked of git and the file is not read here: `git diff --unified=N` with an N as big as the file is the whole file as one piece, and the
//! lines that lie between the pieces of the usual diff are taken out of it (`Wide`). So they are the lines of the very change that is shown, for
//! a staged change, an unstaged one and a change since the base alike, on this computer and on another one, and no second diff engine is
//! here. What is here is arithmetic: which numbers lie between which pieces (`gaps`), how much of each stretch a person opened (`Expansion`)
//! and what that comes to as rows (`plan`). The window draws the rows and knows none of the arithmetic.

use crate::diff::{self, Diff, Line, Side};

/// How many lines one press of a row opens.
pub const STEP: usize = 20;
/// A stretch of this many hidden lines or fewer can be opened whole, with one press.
pub const ALL_UP_TO: usize = 200;
/// A file of more lines than this is not opened up: it is not drawn well, and a person does not read it in a change.
pub const MOST_LINES: usize = 5000;
/// How many lines of context the wide read asks git for: more than a file that is opened up can have, so that such a file is one piece.
pub const WIDE: usize = MOST_LINES + 1;
/// How many lines of context `git diff` prints of its own on each side of a piece.
pub const USUAL: usize = 3;
/// The most lines that are opened around the changes of one file, all its stretches together. Each is a row of the window, drawn on top of the
/// lines of the change, and the change must never be pushed out of what is drawn by lines that were asked for around it.
pub const MOST_OPEN: usize = 600;

/// Where a piece lies in the file that was and in the file that is: its first line and how many lines it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reach {
    old: (usize, usize),
    new: (usize, usize),
}

impl Reach {
    /// From the line over the piece: `@@ -10,6 +12,8 @@ fn foo()`.
    fn of(head: &str) -> Option<Reach> {
        let rest = head.trim_end_matches('\r').strip_prefix("@@ -")?;
        let (old, rest) = rest.split_once(' ')?;
        let new = rest.strip_prefix('+')?.split(' ').next()?;
        Some(Reach { old: span(old)?, new: span(new)? })
    }

    /// The first line after the piece, in the file that was and in the file that is; none where the head has the piece begin so late that no number comes
    /// after it.
    fn ends(&self) -> Option<(usize, usize)> {
        Some((self.old.0.checked_add(self.old.1)?, self.new.0.checked_add(self.new.1)?))
    }
}

/// `10,6` is the lines 10 to 15 and `10` is the line 10 alone. `10,0` is no line at all: git names the line before it, so the first line
/// that it could have is the next one.
fn span(text: &str) -> Option<(usize, usize)> {
    let (first, len): (usize, usize) = match text.split_once(',') {
        Some((first, len)) => (first.parse().ok()?, len.parse().ok()?),
        None => (text.parse().ok()?, 1),
    };
    Some((if len == 0 { first.checked_add(1)? } else { first }, len))
}

/// A stretch of lines that the diff does not show: before the first piece, between two pieces, or after the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    /// Which stretch it is: 0 lies before the first piece and the last one (the number of pieces) after the last piece.
    pub at: usize,
    /// The first line it hides, by its number in the file as it is and in the file as it was.
    pub new: usize,
    pub old: usize,
    /// How many lines it hides. None for the stretch after the last piece until the file is known: that is as long as what is left of it.
    pub hidden: Option<usize>,
}

/// The stretches around the pieces of `shown`, and None when its numbers do not hold together (a head that cannot be read, or two sides that
/// disagree about how many unchanged lines lie between two pieces): nothing is then offered, for lines that are in the wrong place are worse
/// than none. `total` is how many lines the file has, when it is known; if it is not, the last stretch is told by what the last piece
/// shows: fewer than the usual three lines under the last change mean that the file ends there.
pub fn gaps(shown: &Diff, total: Option<usize>) -> Option<Vec<Gap>> {
    let reaches: Vec<Reach> = shown.hunks.iter().map(|hunk| Reach::of(&hunk.head)).collect::<Option<_>>()?;
    let first = reaches.first()?;
    if first.old.0 != first.new.0 {
        return None;
    }
    let mut found = vec![Gap { at: 0, new: 1, old: 1, hidden: Some(first.new.0.checked_sub(1)?) }];
    for (ix, pair) in reaches.windows(2).enumerate() {
        let ((old_end, new_end), next) = (pair[0].ends()?, pair[1]);
        let (hidden_new, hidden_old) = (next.new.0.checked_sub(new_end)?, next.old.0.checked_sub(old_end)?);
        if hidden_new != hidden_old {
            return None;
        }
        found.push(Gap { at: ix + 1, new: new_end, old: old_end, hidden: Some(hidden_new) });
    }
    let (old_end, new_end) = reaches.last()?.ends()?;
    let trailing = shown
        .hunks
        .last()?
        .lines
        .iter()
        .rev()
        .filter(|line| line.side != Side::Note)
        .take_while(|line| line.side == Side::Context)
        .count();
    let hidden = match total {
        Some(total) => Some((total + 1).saturating_sub(new_end)),
        None if trailing < USUAL => Some(0),
        None => None,
    };
    found.push(Gap { at: reaches.len(), new: new_end, old: old_end, hidden });
    Some(found)
}

/// Why the whole file could not be had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It has more lines than `MOST_LINES`.
    TooLong,
    /// What git said is not the diff of a whole text file: it was cut, or it is not text.
    Unreadable,
}

/// One line of the file as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WideLine {
    text: String,
    /// The number it had before, for a line that was not put in by the change.
    old: Option<usize>,
}

/// The file as it is, line by line, read out of the diff that has all of it in one piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wide {
    lines: Vec<WideLine>,
}

impl Wide {
    /// From what `git diff --unified=WIDE` wrote of one file.
    pub fn read(text: &str) -> Result<Wide, Why> {
        let parsed = diff::parse(text);
        if parsed.binary {
            return Err(Why::Unreadable);
        }
        let [piece] = parsed.hunks.as_slice() else {
            // More than one piece: the changes are further apart than the context that was asked for, so the file is longer than it.
            return Err(if parsed.hunks.is_empty() { Why::Unreadable } else { Why::TooLong });
        };
        let reach = Reach::of(&piece.head).ok_or(Why::Unreadable)?;
        // A piece that does not begin at the first line leaves lines before it: the file is longer than the context.
        if reach.new.0 != 1 {
            return Err(Why::TooLong);
        }
        let mut lines: Vec<WideLine> = Vec::new();
        for line in &piece.lines {
            match (line.side, line.new) {
                (Side::Removed | Side::Note, _) => {}
                (side, Some(number)) if number == lines.len() + 1 => {
                    lines.push(WideLine { text: line.text.clone(), old: if side == Side::Context { line.old } else { None } });
                }
                _ => return Err(Why::Unreadable),
            }
        }
        // The head says how many lines the file has; fewer than that were read when the text was cut.
        if lines.len() != reach.new.1 {
            return Err(Why::Unreadable);
        }
        if lines.len() > MOST_LINES {
            return Err(Why::TooLong);
        }
        Ok(Wide { lines })
    }

    /// How many lines the file has.
    pub fn total(&self) -> usize {
        self.lines.len()
    }

    /// The unchanged lines from `first` for `count` of them, as lines of a piece: by their numbers in the file as it is and as it was.
    pub fn lines(&self, first: usize, count: usize) -> Vec<Line> {
        (first..first.saturating_add(count))
            .filter_map(|number| {
                let line = self.lines.get(number.checked_sub(1)?)?;
                Some(Line { side: Side::Context, text: line.text.clone(), old: line.old, new: Some(number) })
            })
            .collect()
    }

    /// Whether this is the file that `shown` was read of: every line of its pieces that is in the file as it is stands in this one, by its number, with
    /// the same words and the same kind (put in by the change, or not), and every line of the stretches between the pieces is a line that the change
    /// left alone, with the number it had before. A file that changed between the two readings is not, and what was opened of it must not be
    /// drawn between the pieces of the other: a line that was written over in a stretch would be shown as one that never changed.
    pub fn agrees_with(&self, shown: &Diff) -> bool {
        let pieces = shown.hunks.iter().flat_map(|hunk| &hunk.lines).all(|line| match line.new {
            Some(number) => number
                .checked_sub(1)
                .and_then(|ix| self.lines.get(ix))
                .is_some_and(|wide| wide.text == line.text && wide.old.is_some() == (line.side == Side::Context)),
            None => true,
        });
        pieces && gaps(shown, Some(self.total())).is_some_and(|stretches| stretches.iter().all(|gap| self.holds(gap)))
    }

    /// Whether every line that the stretch hides is here as a line that the change left alone, by the number it had before.
    fn holds(&self, gap: &Gap) -> bool {
        let Some(hidden) = gap.hidden else { return true };
        (0..hidden).all(|ix| {
            gap.new.checked_add(ix).and_then(|number| number.checked_sub(1)).and_then(|at| self.lines.get(at)).is_some_and(|line| line.old == Some(gap.old + ix))
        })
    }
}

/// How much of one stretch a person opened: from the piece before it, and from the piece after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub top: usize,
    pub bottom: usize,
}

/// What a person has opened of a change, by stretch. It is told nothing of the lines themselves, so it outlives a reading of the
/// change; the window starts it again when the pieces of the change are not the same in number (`gaps` of another size).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expansion {
    opened: Vec<Opened>,
}

impl Expansion {
    fn of(&self, at: usize) -> Opened {
        self.opened.get(at).copied().unwrap_or_default()
    }

    fn slot(&mut self, at: usize) -> &mut Opened {
        if self.opened.len() <= at {
            self.opened.resize(at + 1, Opened::default());
        }
        &mut self.opened[at]
    }

    /// Nothing is opened.
    pub fn is_empty(&self) -> bool {
        self.opened.iter().all(|opened| *opened == Opened::default())
    }

    pub fn clear(&mut self) {
        self.opened.clear();
    }

    /// How many lines are opened, all stretches together.
    pub fn total(&self) -> usize {
        self.opened.iter().map(|opened| opened.top + opened.bottom).sum()
    }

    /// As many lines are opened as `MOST_OPEN` allows: no more are, and no row offers any.
    pub fn is_full(&self) -> bool {
        self.total() >= MOST_OPEN
    }

    /// How many more lines may be opened.
    fn room(&self) -> usize {
        MOST_OPEN.saturating_sub(self.total())
    }

    /// How many lines of the stretch are still hidden.
    fn rest(&self, gap: &Gap) -> usize {
        let opened = self.of(gap.at);
        gap.hidden.unwrap_or(0).saturating_sub(opened.top + opened.bottom)
    }

    /// One press of the row of a stretch: `STEP` lines more. Before the first piece they are the ones just above it, after the last piece the ones
    /// just under it, and between two pieces half of them come from each, so that each change has more around it.
    pub fn more(&mut self, gaps: &[Gap], at: usize) {
        let Some(gap) = gaps.get(at) else { return };
        let step = self.rest(gap).min(STEP).min(self.room());
        if step == 0 {
            return;
        }
        let last = at + 1 == gaps.len();
        let slot = self.slot(at);
        if at == 0 {
            slot.bottom += step;
        } else if last {
            slot.top += step;
        } else {
            slot.top += step.div_ceil(2);
            slot.bottom += step / 2;
        }
    }

    /// The whole of a stretch, or as much of it as `MOST_OPEN` leaves room for.
    pub fn all_of(&mut self, gaps: &[Gap], at: usize) {
        let Some(gap) = gaps.get(at) else { return };
        let all = self.rest(gap).min(self.room());
        if all == 0 {
            return;
        }
        let slot = self.slot(at);
        if at == 0 {
            slot.bottom += all;
        } else {
            slot.top += all;
        }
    }

    /// `STEP` more lines on each side of one piece: the key `z`. The stretch before the piece reaches it from above, the one after it from under.
    pub fn around(&mut self, gaps: &[Gap], piece: usize) {
        for (at, from_below) in [(piece, true), (piece + 1, false)] {
            let Some(gap) = gaps.get(at) else { continue };
            let more = self.rest(gap).min(STEP).min(self.room());
            if more == 0 {
                continue;
            }
            let slot = self.slot(at);
            if from_below {
                slot.bottom += more;
            } else {
                slot.top += more;
            }
        }
    }

    /// Every stretch whole, as far as `MOST_OPEN` goes, from the top of the file: the key `shift-z`.
    pub fn everything(&mut self, gaps: &[Gap]) {
        for at in 0..gaps.len() {
            self.all_of(gaps, at);
        }
    }
}

/// The row that stands for what is still hidden of a stretch, and says how to open it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub at: usize,
    /// How many lines are hidden; None for a stretch whose length is not known yet.
    pub rest: Option<usize>,
}

impl Row {
    /// The words of the button that opens `STEP` lines. None when that would be all that is hidden: the other button says it.
    pub fn step_words(&self) -> Option<String> {
        match self.rest {
            Some(rest) if rest <= STEP => None,
            _ => Some(tr_n!(STEP, "Show {n} more line", "Show {n} more lines")),
        }
    }

    /// The words of the button that opens it whole, when it is `ALL_UP_TO` lines or fewer.
    pub fn all_words(&self) -> Option<String> {
        let rest = self.rest.filter(|rest| *rest <= ALL_UP_TO)?;
        Some(if rest == 1 { tr!("Show 1 line").to_string() } else { tr_f!("Show all {} lines", diff::thousands(rest)) })
    }
}

/// What one stretch comes to now: the lines opened under the piece before it, the row, and the lines opened above the piece after it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub top: Vec<Line>,
    pub row: Option<Row>,
    pub bottom: Vec<Line>,
}

/// What each stretch comes to. Without the file (`wide` is None) nothing is open, whatever `opened` says, and each stretch is a row. When as
/// many lines are open as `MOST_OPEN` allows there is no row: it would offer what cannot be given.
pub fn plan(gaps: &[Gap], opened: &Expansion, wide: Option<&Wide>) -> Vec<Shown> {
    let full = wide.is_some() && opened.is_full();
    gaps.iter()
        .map(|gap| {
            let Some(hidden) = gap.hidden else {
                return Shown { row: Some(Row { at: gap.at, rest: None }), ..Shown::default() };
            };
            if hidden == 0 {
                return Shown::default();
            }
            let open = if wide.is_some() { opened.of(gap.at) } else { Opened::default() };
            let (top, bottom) = (open.top.min(hidden), open.bottom.min(hidden - open.top.min(hidden)));
            let rest = hidden - top - bottom;
            let lines = |first: usize, count: usize| wide.map(|wide| wide.lines(first, count)).unwrap_or_default();
            Shown {
                top: lines(gap.new, top),
                row: (rest > 0 && !full).then_some(Row { at: gap.at, rest: Some(rest) }),
                bottom: lines(gap.new + hidden - bottom, bottom),
            }
        })
        .collect()
}
