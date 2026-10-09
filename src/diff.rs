//! What changed in a file, as git writes it, to be read in a window: its hunks,
//! the lines of each, and how many were put in and taken out.
//!
//! A hunk is also the piece that is handed to an agent: it says what changed
//! and where, in words an agent has seen a thousand times.

use std::collections::HashMap;

/// The most lines of a hunk that are handed to an agent; what is past them is said as a number.
const MOST_SENT: usize = 400;

/// The most lines of a file that is new that are shown as all put in.
pub const MOST_NEW: usize = 2000;

/// What a line of a hunk is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// As it was, and as it is.
    Context,
    Added,
    Removed,
    /// What git says of the end of the file (`\ No newline at end of file`).
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    pub text: String,
    /// Where it was and where it is, by the number of its line.
    pub old: Option<usize>,
    pub new: Option<usize>,
}

/// A piece of a file that changed, with the lines around it that did not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// The line git puts over it: `@@ -10,6 +10,8 @@ fn foo()`.
    pub head: String,
    pub lines: Vec<Line>,
}

/// What changed in one file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub hunks: Vec<Hunk>,
    /// It is not text: git says only that it differs.
    pub binary: bool,
}

/// How many lines were put in and taken out of a file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub added: usize,
    pub removed: usize,
    /// Not text, so there are no lines to count.
    pub binary: bool,
}

impl Hunk {
    pub fn counts(&self) -> (usize, usize) {
        let of = |side| self.lines.iter().filter(|line| line.side == side).count();
        (of(Side::Added), of(Side::Removed))
    }

    /// The hunk as an agent is told of it: where, and what changed, as a block
    /// of a diff. Not more of it than an agent is given in one go.
    pub fn for_agent(&self, path: &str) -> String {
        let mut out = format!("This change in `{path}` (git diff):\n```diff\n{}\n", self.head);
        for line in self.lines.iter().take(MOST_SENT) {
            out.push_str(match line.side {
                Side::Context => " ",
                Side::Added => "+",
                Side::Removed => "-",
                Side::Note => "",
            });
            out.push_str(&line.text);
            out.push('\n');
        }
        if self.lines.len() > MOST_SENT {
            out.push_str(&format!("... and {} more lines\n", self.lines.len() - MOST_SENT));
        }
        out.push_str("```\n");
        out
    }
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.hunks.is_empty()
    }

    pub fn counts(&self) -> (usize, usize) {
        self.hunks.iter().fold((0, 0), |(added, removed), hunk| {
            let (more_added, more_removed) = hunk.counts();
            (added + more_added, removed + more_removed)
        })
    }
}

/// Where a hunk starts, in the file that was and in the file that is, from the
/// line git puts over it: `@@ -10,6 +12,8 @@ fn foo()` is 10 and 12.
fn starts(head: &str) -> Option<(usize, usize)> {
    let rest = head.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(' ')?;
    let new = rest.strip_prefix('+')?.split(' ').next()?;
    let number = |text: &str| text.split(',').next().and_then(|first| first.parse::<usize>().ok());
    Some((number(old)?, number(new)?))
}

/// What git wrote for one file (`git diff`), as hunks. What comes before the
/// first hunk (the names, the modes) is not kept; it is told only whether the
/// file is not text.
pub fn parse(text: &str) -> Diff {
    let mut diff = Diff::default();
    let mut at: Option<(usize, usize)> = None;
    for line in text.lines() {
        if line.starts_with("@@ ") {
            at = starts(line);
            diff.hunks.push(Hunk { head: line.to_string(), lines: Vec::new() });
            continue;
        }
        let Some(hunk) = diff.hunks.last_mut() else {
            // Before the first hunk.
            if line.starts_with("Binary files ") || line.starts_with("GIT binary patch") {
                diff.binary = true;
            }
            continue;
        };
        // Another file's, which is not asked for: it is not a line of this one.
        if line.starts_with("diff --git ") {
            break;
        }
        let (old, new) = at.unwrap_or((0, 0));
        let (side, text, was, now) = match line.chars().next() {
            Some('+') => (Side::Added, &line[1..], None, Some(new)),
            Some('-') => (Side::Removed, &line[1..], Some(old), None),
            Some('\\') => (Side::Note, line, None, None),
            Some(' ') => (Side::Context, &line[1..], Some(old), Some(new)),
            // A line of context that an editor took the blank from.
            None => (Side::Context, "", Some(old), Some(new)),
            // Not a line of a hunk at all.
            Some(_) => continue,
        };
        at = Some((old + usize::from(was.is_some()), new + usize::from(now.is_some())));
        hunk.lines.push(Line { side, text: text.to_string(), old: was, new: now });
    }
    diff
}

/// A file that is new to git, as what it would be: all of it put in. Not more
/// of it than `most` lines are kept; how many there were is in the head.
pub fn all_added(text: &str, most: usize) -> Diff {
    let total = text.lines().count();
    let lines: Vec<Line> = text
        .lines()
        .take(most)
        .enumerate()
        .map(|(ix, line)| Line { side: Side::Added, text: line.to_string(), old: None, new: Some(ix + 1) })
        .collect();
    if lines.is_empty() {
        return Diff::default();
    }
    Diff { hunks: vec![Hunk { head: format!("@@ -0,0 +1,{total} @@ new file"), lines }], binary: false }
}

/// What `git diff --numstat -z` said: for each file, how many lines were put in
/// and taken out, by its path.
pub fn parse_numstat(bytes: &[u8]) -> HashMap<String, Count> {
    let mut counts = HashMap::new();
    for record in bytes.split(|byte| *byte == 0).filter(|record| !record.is_empty()) {
        let record = String::from_utf8_lossy(record);
        let mut parts = record.trim_start_matches('\n').splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let count = match (added.parse::<usize>(), removed.parse::<usize>()) {
            (Ok(added), Ok(removed)) => Count { added, removed, binary: false },
            // `-` and `-`: not text.
            _ => Count { added: 0, removed: 0, binary: true },
        };
        counts.insert(path.to_string(), count);
    }
    counts
}

/// A number with its thousands told apart: `1007` is `1,007`.
pub fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What git writes for a file that changed in two places.
    fn modified() -> String {
        [
            "diff --git a/src/a.rs b/src/a.rs",
            "index 1111111..2222222 100644",
            "--- a/src/a.rs",
            "+++ b/src/a.rs",
            "@@ -3,5 +3,6 @@ fn first()",
            " keep one",
            "-old line",
            "+new line",
            "+one more",
            " keep two",
            "",
            "@@ -20,2 +21,2 @@",
            "-x",
            "+y",
            " z",
            "\\ No newline at end of file",
        ]
        .join("\n")
            + "\n"
    }

    #[test]
    fn a_diff_is_its_hunks_with_the_numbers_of_the_lines() {
        let diff = parse(&modified());
        assert!(!diff.binary);
        assert_eq!(diff.hunks.len(), 2);
        assert_eq!(diff.hunks[0].head, "@@ -3,5 +3,6 @@ fn first()");
        let told: Vec<(Side, &str, Option<usize>, Option<usize>)> =
            diff.hunks[0].lines.iter().map(|line| (line.side, line.text.as_str(), line.old, line.new)).collect();
        assert_eq!(
            told,
            [
                (Side::Context, "keep one", Some(3), Some(3)),
                (Side::Removed, "old line", Some(4), None),
                (Side::Added, "new line", None, Some(4)),
                (Side::Added, "one more", None, Some(5)),
                (Side::Context, "keep two", Some(5), Some(6)),
                // A blank where an editor took the space of an empty line of context.
                (Side::Context, "", Some(6), Some(7)),
            ]
        );
        // The second hunk starts where its head says, and notes how the file ends.
        assert_eq!((diff.hunks[1].lines[0].old, diff.hunks[1].lines[1].new), (Some(20), Some(21)));
        assert_eq!(diff.hunks[1].lines.last().map(|line| line.side), Some(Side::Note));
        assert_eq!(diff.counts(), (3, 2));
        assert_eq!(diff.hunks[0].counts(), (2, 1));
    }

    #[test]
    fn what_is_not_text_and_what_is_not_there_are_told_apart() {
        let binary = parse("diff --git a/x.png b/x.png\nindex 1..2 100644\nBinary files a/x.png and b/x.png differ\n");
        assert!(binary.binary && binary.is_empty());
        assert!(parse("").is_empty() && !parse("").binary);
        // Words that are no hunk are not made one, and a line that is no line of a hunk is let go.
        let odd = parse("@@ -1 +1 @@\n?what is this\n+a\n");
        assert_eq!(odd.hunks[0].lines.len(), 1);
        assert_eq!(odd.hunks[0].lines[0].new, Some(1));
        // A head that cannot be read still holds the lines under it.
        let headless = parse("@@ nonsense @@\n+a\n");
        assert_eq!(headless.hunks[0].lines[0].new, Some(0));
    }

    #[test]
    fn the_start_of_a_hunk_is_read_from_its_head() {
        assert_eq!(starts("@@ -10,6 +12,8 @@ fn foo()"), Some((10, 12)));
        assert_eq!(starts("@@ -1 +1 @@"), Some((1, 1)));
        assert_eq!(starts("@@ -0,0 +1,3 @@ new file"), Some((0, 1)));
        assert_eq!(starts("@@@ -1,2 -1,2 +1,2 @@@"), None);
        assert_eq!(starts("not a head"), None);
    }

    #[test]
    fn a_file_that_is_new_is_all_put_in() {
        let diff = all_added("one\ntwo\nthree\n", 10);
        assert_eq!(diff.counts(), (3, 0));
        assert_eq!(diff.hunks[0].head, "@@ -0,0 +1,3 @@ new file");
        assert_eq!(diff.hunks[0].lines[2].new, Some(3));
        // Not more than is asked for is kept, and the head says how many there were.
        let cut = all_added("a\nb\nc\nd\n", 2);
        assert_eq!((cut.counts(), cut.hunks[0].head.as_str()), ((2, 0), "@@ -0,0 +1,4 @@ new file"));
        assert!(all_added("", 5).is_empty());
    }

    #[test]
    fn a_hunk_is_handed_to_an_agent_as_a_block_of_a_diff_with_where_it_is() {
        let diff = parse(&modified());
        let said = diff.hunks[0].for_agent("src/a.rs");
        assert_eq!(
            said,
            "This change in `src/a.rs` (git diff):\n```diff\n@@ -3,5 +3,6 @@ fn first()\n keep one\n-old line\n+new line\n+one more\n keep two\n \n```\n"
        );
        // A hunk that is too long for one go says how much of it is not there.
        let long = Hunk {
            head: "@@ -1,500 +1,500 @@".to_string(),
            lines: (0..MOST_SENT + 25)
                .map(|ix| Line { side: Side::Added, text: format!("l{ix}"), old: None, new: Some(ix + 1) })
                .collect(),
        };
        let said = long.for_agent("x");
        assert!(said.contains(&format!("+l{}\n", MOST_SENT - 1)) && !said.contains(&format!("+l{MOST_SENT}\n")), "{said}");
        assert!(said.ends_with("... and 25 more lines\n```\n"), "{said}");
    }

    #[test]
    fn what_numstat_counts_is_read_for_each_file() {
        let said = b"12\t3\tsrc/a.rs\0-\t-\tlogo.png\x00141\t0\tdir with space/b.rs\0\n5\t0\tc.rs\0";
        let counts = parse_numstat(said);
        assert_eq!(counts["src/a.rs"], Count { added: 12, removed: 3, binary: false });
        assert!(counts["logo.png"].binary);
        assert_eq!(counts["dir with space/b.rs"].added, 141);
        // A stray line break before a record is not a part of its numbers.
        assert_eq!(counts["c.rs"].added, 5);
        assert_eq!(counts.len(), 4);
        assert!(parse_numstat(b"").is_empty());
        assert!(parse_numstat(b"nonsense\0\0only\ttwo\0").is_empty());
    }

    #[test]
    fn a_number_has_its_thousands_told_apart() {
        for (number, said) in [(0, "0"), (7, "7"), (63, "63"), (999, "999"), (1000, "1,000"), (1007, "1,007"), (1_234_567, "1,234,567")] {
            assert_eq!(thousands(number), said);
        }
    }
}
