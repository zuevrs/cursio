//! What a card keeps of a change that is longer than it holds. The cut kept the first lines only and said how many more there were, which is
//! right for a long file that was written and wrong for a rewrite: 3,000 lines taken away and 3,000 put in come as the 3,000 first and then the
//! 3,000 others, so what was kept was lines taken away alone, the row said `-39` and the card had none of the new lines. Here every stretch of
//! lines of one kind that is longer than its fair share keeps its first lines, a `Detail::Cut` says how many it leaves out (of each kind, so that
//! the size of the change is the true one), and what comes after the last entry that fits is said the same way, file by file.

use super::{Detail, MOST_DETAIL};

/// How many entries a change keeps: five cards' worth, as it has always kept.
pub(super) const MOST_CHANGE: usize = MOST_DETAIL * 5;

/// How many files of a change that is cut keep their name in what is left out of it: the rest are counted in the last of the lines that say
/// what was left out. A patch of thousands of files is a Thread's worst day, and a name for each is not what a card is for.
const MOST_NAMED: usize = 64;

/// What the words of a cut say: how many lines were put in and taken away, and how many files were left out whole (their lines are in the
/// first two).
#[derive(Clone, Copy, Default)]
struct Left {
    added: usize,
    removed: usize,
    files: usize,
}

impl Left {
    fn is_empty(&self) -> bool {
        self.added == 0 && self.removed == 0 && self.files == 0
    }

    /// What an entry stands for: one line for a line, and what the words say for the words of a cut that was made before. The name of a file is
    /// no line and counts for nothing here: `left_out` counts the files whose names it does not keep.
    fn of(detail: &Detail) -> Left {
        match detail {
            Detail::Added(_) => Left { added: 1, ..Left::default() },
            Detail::Removed(_) => Left { removed: 1, ..Left::default() },
            Detail::Cut { added, removed, files } => Left { added: *added, removed: *removed, files: *files },
            _ => Left::default(),
        }
    }

    fn take(&mut self, other: Left) {
        self.added += other.added;
        self.removed += other.removed;
        self.files += other.files;
    }
}

/// How a count is written, with its thousands told apart and the noun in the number it takes.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{} {}", crate::diff::thousands_en(count), if count == 1 { one } else { many })
}

impl Detail {
    /// What stands after the name of a file that changed and has no line that differs: only its line ends, its last line break or the blanks at the ends of its lines are
    /// not what they were (`transcript::diff_lines` takes those for nothing). It is a `Cut` that leaves out no line and no file, so what counts lines or says how many were
    /// left out (`place_after`, the figures of a row) takes it for what it is, and an older window that reads it says `0 lines not shown`; a window that knows it says `line ends only`.
    pub fn ends_only() -> Detail {
        Detail::Cut { added: 0, removed: 0, files: 0 }
    }

    /// Whether this is the entry that `ends_only` makes.
    pub fn is_ends_only(&self) -> bool {
        matches!(self, Detail::Cut { added: 0, removed: 0, files: 0 })
    }

    /// The line that says what a `Detail::Cut` left out (`2,981 lines not shown`, `128 more files not shown`, `3,000 lines in 128 more files
    /// not shown`), for the places that show a cut as a line of the change; none for any other entry. For `ends_only` it says that the file changed and no line did.
    pub fn cut_words(&self) -> Option<String> {
        if self.is_ends_only() {
            return Some(tr!("line ends only").to_string());
        }
        let Detail::Cut { added, removed, files } = self else { return None };
        let (lines, files) = (added + removed, *files);
        Some(match (lines, files) {
            (lines, 0) => format!("{} not shown", counted(lines, "line", "lines")),
            (0, files) => format!("{} not shown", counted(files, "more file", "more files")),
            (lines, files) => format!("{} in {} not shown", counted(lines, "line", "lines"), counted(files, "more file", "more files")),
        })
    }
}

/// Whether the entry is a line that was put in or taken away.
fn is_line(detail: &Detail) -> bool {
    matches!(detail, Detail::Added(_) | Detail::Removed(_))
}

/// The stretches of a change: how long each run of lines of one kind is, and 0 for each entry that is no line.
fn stretches(details: &[Detail]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut last: Option<std::mem::Discriminant<Detail>> = None;
    for detail in details {
        if is_line(detail) {
            let kind = std::mem::discriminant(detail);
            match out.last_mut() {
                Some(run) if last == Some(kind) => *run += 1,
                _ => out.push(1),
            }
            last = Some(kind);
        } else {
            out.push(0);
            last = None;
        }
    }
    out
}

/// The most lines that a stretch keeps: the largest share with which the change fits in `most` entries, counting for each stretch that is
/// longer than the share the words that say what it leaves out, and at least one. A stretch shorter than the share is kept whole, so what the
/// short ones leave over goes to the long.
fn fair_share(details: &[Detail], most: usize) -> usize {
    let stretches = stretches(details);
    let size = |share: usize| -> usize {
        stretches
            .iter()
            .map(|&run| match run {
                0 => 1,
                run if run <= share => run,
                _ => share + 1,
            })
            .sum()
    };
    (1..=most).rev().find(|&share| size(share) <= most).unwrap_or(1)
}

/// The words that say what a stretch left out, when it left out any.
fn say_left(out: &mut Vec<Detail>, left: &mut Left) {
    if !left.is_empty() {
        out.push(Detail::Cut { added: left.added, removed: left.removed, files: left.files });
    }
    *left = Left::default();
}

/// The change with each stretch of lines that is longer than `share` cut to its first `share` lines, and a `Detail::Cut` in the place of the rest.
fn shortened(details: Vec<Detail>, share: usize) -> Vec<Detail> {
    let mut out: Vec<Detail> = Vec::new();
    // The kind of the stretch that is being read, how many of its lines were kept, and what it has left out so far.
    let mut kind: Option<std::mem::Discriminant<Detail>> = None;
    let (mut kept, mut left) = (0usize, Left::default());
    for detail in details {
        if is_line(&detail) {
            let this = std::mem::discriminant(&detail);
            if kind != Some(this) {
                say_left(&mut out, &mut left);
                (kind, kept) = (Some(this), 0);
            }
            if kept < share {
                kept += 1;
                out.push(detail);
            } else {
                left.take(Left::of(&detail));
            }
        } else {
            say_left(&mut out, &mut left);
            (kind, kept) = (None, 0);
            out.push(detail);
        }
    }
    say_left(&mut out, &mut left);
    out
}

/// What is left out of the end of a change, said file by file: the name of each file that has lines in it, with the words that say how many it
/// put in and took away. Lines that stand after the name of a file that was kept are the words that follow it, and the files past `MOST_NAMED`
/// have no name and are counted in the last of them.
fn left_out(rest: Vec<Detail>) -> Vec<Detail> {
    let mut out: Vec<Detail> = Vec::new();
    let (mut pending, mut named) = (Left::default(), 0usize);
    for detail in rest {
        match detail {
            Detail::File(_) if named < MOST_NAMED => {
                say_left(&mut out, &mut pending);
                named += 1;
                out.push(detail);
            }
            other => {
                pending.take(Left::of(&other));
                if matches!(other, Detail::File(_)) {
                    pending.files += 1;
                }
            }
        }
    }
    say_left(&mut out, &mut pending);
    out
}

/// A change cut to what a card keeps: `MOST_CHANGE` entries, and a few more where it names the files that it leaves out.
pub(super) fn cut_change(details: Vec<Detail>) -> Vec<Detail> {
    if details.len() <= MOST_CHANGE {
        return details;
    }
    let share = fair_share(&details, MOST_CHANGE);
    let mut kept = shortened(details, share);
    if kept.len() > MOST_CHANGE {
        // More stretches than the budget holds: the first of them are kept, and what is after them is told as what it comes to.
        let mut rest = left_out(kept.split_off(MOST_CHANGE - 1));
        // The words that say what was left out are said once where the part that was kept ends in some.
        if let (Some(Detail::Cut { added, removed, files }), Some(&Detail::Cut { added: more_added, removed: more_removed, files: more_files })) = (kept.last_mut(), rest.first()) {
            *added += more_added;
            *removed += more_removed;
            *files += more_files;
            rest.remove(0);
        }
        kept.extend(rest);
    }
    kept
}
