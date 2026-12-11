//! Which lines of a unified diff are changes. A line is read by what it begins with, and for two kinds of line that is not enough: a removed line whose own text begins with `-- ` (a Lua or SQL
//! comment, a Markdown rule) reads `--- note`, an added one that begins with `++ ` reads `+++ note`, and each looks like the line that names a file. The head of a hunk says how many lines the hunk
//! holds (`@@ -12,5 +12,6 @@`: five of the old side, six of the new), so a line that the count still owes is a line of the hunk, whatever it begins with, and only a line after the last one can name a file.
//!
//! A count that is wrong (a diff that an agent wrote by hand) must cost no more than the old reading did: a line that no hunk can hold (`diff `, `index `, a line that is none of a context, an
//! addition or a removal) ends the hunk, and what comes after is read on its own, as it was before there was a count.

/// What a line of a diff is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// A line about the change as a whole: `diff --git`, `index`, `new file mode`, a rename.
    Meta,
    /// `--- a/x` and `+++ b/x` outside a hunk: the names of the old and of the new file.
    Names,
    /// `@@ -12,5 +12,6 @@`: where a hunk begins.
    Hunk,
    Added,
    Removed,
    /// A line that is on both sides (it begins with a space), and anything that is none of the rest.
    Context,
    /// `\ No newline at end of file`: a note about the line before it.
    Note,
}

/// How many lines the hunk in hand still holds on each side, remembered from one line to the next. A reader that is new is outside every hunk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    old: u32,
    new: u32,
}

/// The lines that start a line about the change as a whole.
const META: [&str; 9] = ["diff ", "index ", "new file", "deleted file", "similarity ", "rename ", "old mode", "new mode", "Binary files"];

impl Reader {
    /// What the next line is, given without its newline; the reader then stands where that line leaves it.
    pub fn read(&mut self, line: &str) -> Line {
        let first = line.as_bytes().first().copied();
        if self.open() {
            match first {
                Some(b'-') if self.old > 0 => {
                    self.old -= 1;
                    return Line::Removed;
                }
                Some(b'+') if self.new > 0 => {
                    self.new -= 1;
                    return Line::Added;
                }
                // A line that is on both sides, which a tool that trims the ends of lines has made empty.
                Some(b' ') | None if self.old > 0 && self.new > 0 => {
                    self.old -= 1;
                    self.new -= 1;
                    return Line::Context;
                }
                // About the line before it, and no line of either side.
                Some(b'\\') => return Line::Note,
                // A line that this hunk cannot hold: its count was wrong, or the diff goes on with the next file.
                _ => *self = Reader::default(),
            }
        }
        if line.starts_with("+++ ") || line.starts_with("--- ") {
            Line::Names
        } else if META.iter().any(|head| line.starts_with(head)) {
            Line::Meta
        } else if let Some(rest) = line.strip_prefix("@@") {
            if let Some((old, new)) = counts(rest) {
                *self = Reader { old, new };
            }
            Line::Hunk
        } else if first == Some(b'+') {
            Line::Added
        } else if first == Some(b'-') {
            Line::Removed
        } else if first == Some(b'\\') {
            Line::Note
        } else {
            Line::Context
        }
    }

    /// Whether a hunk is in hand: the next line may be one of its lines.
    pub fn open(&self) -> bool {
        self.old > 0 || self.new > 0
    }
}

/// The lines that the head of a hunk holds on each side, from what follows its first two marks: `@@ -12,5 +12,6 @@ fn x` is five of the old and six of the new, and a range with no count (`-3`) is one
/// line. Nothing for a head of another shape (a merge's `@@@ -1,2 -1,2 +1,3 @@@` has a column for each parent) and for one that holds no line.
fn counts(after_marks: &str) -> Option<(u32, u32)> {
    let mut words = after_marks.split_whitespace();
    let old = lines_of(words.next()?.strip_prefix('-')?)?;
    let new = lines_of(words.next()?.strip_prefix('+')?)?;
    words.next()?.starts_with("@@").then_some(())?;
    (old > 0 || new > 0).then_some((old, new))
}

/// How many lines a range of a hunk's head holds: `12,5` is five, and `12` alone is one.
fn lines_of(range: &str) -> Option<u32> {
    match range.split_once(',') {
        Some((start, count)) => {
            start.parse::<u32>().ok()?;
            count.parse().ok()
        }
        None => range.parse::<u32>().ok().map(|_| 1),
    }
}
