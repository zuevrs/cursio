//! The differences of whitespace at the edges of a line, hidden on a key (`W`, b3641): what another editor's diff calls ignoring trim whitespace. Git gives a change line by line,
//! lines taken out and lines put in, and some of them say the same once the whitespace at the start and at the end of each is dropped (an indent that moved, a line end that
//! became another). A pair of such lines is not shown as a change: the line that was is not drawn, and the line that is stands as a line that did not change. Nothing is taken out
//! of a piece (the lines keep their places in it), so the pieces and the lines that a comment, a hand-over or a staging names are the ones git gave, and so are the figures.

use crate::diff::{Line, Side};

/// How much of a run of changed lines is looked at for pairs: a run that is longer is shown as git has it, so that the walk through it stays short at each frame.
const MOST_RUN: usize = 400;

/// How a line of a piece is drawn while the differences of whitespace at the edges of a line are hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    /// As git gave it.
    Whole,
    /// As a line that did not change: the line that is, of a pair that differs in the whitespace at the edges of its line only.
    Plain,
    /// Not drawn: the line that was, of such a pair.
    Hidden,
}

/// How each line of a piece is drawn. In a run of lines taken out that is followed at once by a run of lines put in, each line taken out is paired, in order, with the first of the
/// lines put in after the last that was paired whose words are the same once the whitespace at both ends is dropped (inside a line a difference of whitespace is a difference).
/// A line of the end of the file (`\ No newline at end of file`) between the two runs breaks them: that is a change to be seen.
pub(super) fn drawn(lines: &[Line]) -> Vec<Drawn> {
    let mut out = vec![Drawn::Whole; lines.len()];
    let mut at = 0;
    while at < lines.len() {
        if lines[at].side != Side::Removed {
            at += 1;
            continue;
        }
        let first = at;
        while at < lines.len() && lines[at].side == Side::Removed {
            at += 1;
        }
        let between = at;
        while at < lines.len() && lines[at].side == Side::Added {
            at += 1;
        }
        let (removed, added) = (first..between, between..at);
        if removed.len() > MOST_RUN || added.len() > MOST_RUN {
            continue;
        }
        let mut next = added.start;
        for taken in removed {
            let words = lines[taken].text.trim();
            if let Some(put) = (next..added.end).find(|&put| lines[put].text.trim() == words) {
                out[taken] = Drawn::Hidden;
                out[put] = Drawn::Plain;
                next = put + 1;
            }
        }
    }
    out
}

/// How many lines are not drawn.
pub(super) fn hidden(kinds: &[Drawn]) -> usize {
    kinds.iter().filter(|kind| **kind == Drawn::Hidden).count()
}

/// The line as it is drawn when it stands as one that did not change.
pub(super) fn plain(line: &Line) -> Line {
    Line { side: Side::Context, ..line.clone() }
}

/// The line `ix` as it is drawn: the copy that was made for the piece (`plain` for the lines that stand as unchanged), or the line itself where no copy was made.
pub(super) fn pick<'a>(copies: &'a [Line], ix: usize, line: &'a Line) -> &'a Line {
    copies.get(ix).unwrap_or(line)
}

/// One side of a row of the side by side view as it is drawn: nothing where the line is not drawn.
pub(super) fn cell<'a>(kinds: &[Drawn], copies: &'a [Line], side: Option<(usize, &'a Line)>) -> Option<(usize, &'a Line)> {
    let (ix, line) = side?;
    if kinds.get(ix) == Some(&Drawn::Hidden) {
        return None;
    }
    Some((ix, pick(copies, ix, line)))
}

/// The copies of the lines of a piece for drawing, with the lines that stand as unchanged made so: none when nothing is hidden.
pub(super) fn copies(lines: &[Line], kinds: &[Drawn]) -> Vec<Line> {
    if hidden(kinds) == 0 {
        return Vec::new();
    }
    lines.iter().enumerate().map(|(ix, line)| if kinds.get(ix) == Some(&Drawn::Plain) { plain(line) } else { line.clone() }).collect()
}
