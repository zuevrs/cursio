//! What changed in a file, as git writes it, to be read in a window: its hunks,
//! the lines of each, and how many were put in and taken out.
//!
//! A hunk is also the piece that is handed to an agent: it says what changed
//! and where, in words an agent has seen a thousand times. So is what a person
//! wrote about the lines of a change: a comment, with where it is and what is
//! there, so that an agent can find the place again.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The most lines of a hunk that are handed to an agent; what is past them is said as a number.
const MOST_SENT: usize = 400;

/// The most lines of a file that is new that are shown as all put in.
pub const MOST_NEW: usize = 2000;

/// The most comments that are handed to an agent in one go; what is past them is said as a number.
pub const MOST_COMMENTS: usize = 40;

/// The most characters of a line that is quoted to an agent, and of a comment.
const MOST_QUOTED: usize = 160;
const MOST_SAID: usize = 600;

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Count {
    pub added: usize,
    pub removed: usize,
    /// Not text, so there are no lines to count.
    #[serde(default)]
    pub binary: bool,
}

/// What a person wrote about a line of a change, and which line it is: the
/// file, the line as it is in the diff, and where it is in the file that was
/// and in the file that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// The file, from the root of the project.
    pub path: String,
    pub side: Side,
    pub old: Option<usize>,
    pub new: Option<usize>,
    /// The line, as it is in the change.
    pub line: String,
    pub said: String,
}

impl Comment {
    /// A comment on this line of a file.
    pub fn on(path: &str, line: &Line, said: &str) -> Comment {
        Comment {
            path: path.to_string(),
            side: line.side,
            old: line.old,
            new: line.new,
            line: line.text.clone(),
            said: said.trim().to_string(),
        }
    }

    /// Whether the two are about the same line of the same file.
    pub fn is_on_the_line_of(&self, other: &Comment) -> bool {
        self.path == other.path
            && self.side == other.side
            && self.old == other.old
            && self.new == other.new
            && self.line == other.line
    }

    /// Whether it is about this line of this file, and not one that looks like it.
    pub fn is_on(&self, path: &str, line: &Line) -> bool {
        self.path == path && self.side == line.side && self.old == line.old && self.new == line.new && self.line == line.text
    }

    /// Where it is, in words: `line 42 (added)`.
    pub fn place(&self) -> String {
        match (self.side, self.old, self.new) {
            (Side::Removed, Some(old), _) => format!("line {old} of the old file (removed)"),
            (Side::Added, _, Some(new)) => format!("line {new} (added)"),
            (_, _, Some(new)) => format!("line {new} (unchanged)"),
            (_, Some(old), None) => format!("line {old} of the old file"),
            _ => "a line".to_string(),
        }
    }
}

/// The comments on the lines of a file follow the lines when they move (what was written above them has
/// put them further down): a comment that is on no line of the change now goes to the one line that has the
/// same words on the same side, when there is one and no more.
pub fn follow(comments: &mut [Comment], path: &str, diff: &Diff) {
    let lines = || diff.hunks.iter().flat_map(|hunk| hunk.lines.iter());
    for comment in comments.iter_mut().filter(|comment| comment.path == path) {
        if lines().any(|line| comment.is_on(path, line)) {
            continue;
        }
        let mut same = lines().filter(|line| line.side == comment.side && line.text == comment.line);
        if let (Some(only), None) = (same.next(), same.next()) {
            comment.old = only.old;
            comment.new = only.new;
        }
    }
}

/// Text that is safe to hand to an agent as it is: what is not a character to
/// be read (a control, a bell, an escape) is a mark that says so, a tab is
/// a few spaces, and no more than `most` characters.
fn plain(text: &str, most: usize) -> String {
    let total = text.chars().count();
    let mut out = String::new();
    for (ix, ch) in text.chars().enumerate() {
        if total > most && ix + 1 >= most {
            out.push('\u{2026}');
            break;
        }
        match ch {
            '\t' => out.push_str("    "),
            ch if ch.is_control() => out.push('\u{fffd}'),
            ch => out.push(ch),
        }
    }
    out
}

/// The comments as an agent is told of them: for each, the file and the line,
/// what is on the line, and what was written about it.
pub fn review_for_agent(comments: &[Comment]) -> String {
    let mut out = String::from("Review comments on the uncommitted changes (git diff):\n");
    for comment in comments.iter().take(MOST_COMMENTS) {
        out.push_str(&format!(
            "\n`{}`, {}:\n> {}\n{}\n",
            plain(&comment.path, MOST_QUOTED),
            comment.place(),
            plain(comment.line.trim(), MOST_QUOTED),
            plain(&comment.said, MOST_SAID),
        ));
    }
    if comments.len() > MOST_COMMENTS {
        out.push_str(&format!("\n... and {} more comments\n", comments.len() - MOST_COMMENTS));
    }
    out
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
    fn a_comment_is_on_a_line_and_not_on_one_that_looks_like_it() {
        let diff = parse(&modified());
        let lines = &diff.hunks[0].lines;
        let comment = Comment::on("src/a.rs", &lines[2], "  use a constant  ");
        assert_eq!(comment.said, "use a constant");
        assert!(comment.is_on("src/a.rs", &lines[2]));
        // The same words in another file, on the other side, or at another place, are another line.
        assert!(!comment.is_on("src/b.rs", &lines[2]));
        assert!(!comment.is_on("src/a.rs", &lines[1]));
        let mut moved = lines[2].clone();
        moved.new = Some(40);
        assert!(!comment.is_on("src/a.rs", &moved));
        assert_eq!(comment.place(), "line 4 (added)");
        assert_eq!(Comment::on("a", &lines[1], "x").place(), "line 4 of the old file (removed)");
        assert_eq!(Comment::on("a", &lines[0], "x").place(), "line 3 (unchanged)");
    }

    #[test]
    fn a_comment_goes_with_its_line_when_the_line_moves_and_stays_where_it_cannot_tell() {
        let before = parse(&modified());
        let mut comments = vec![
            Comment::on("src/a.rs", &before.hunks[0].lines[2], "use a constant"),
            Comment::on("src/a.rs", &before.hunks[1].lines[1], "why y"),
            Comment::on("src/b.rs", &before.hunks[0].lines[2], "another file"),
        ];
        // Something was written above: every line is one further down, and one line is there twice.
        let moved = modified().replace("@@ -3,5 +3,6 @@", "@@ -4,5 +4,6 @@").replace("@@ -20,2 +21,2 @@", "@@ -21,2 +22,2 @@");
        let after = parse(&moved);
        follow(&mut comments, "src/a.rs", &after);
        assert_eq!(comments[0].new, Some(5), "{:?}", comments[0]);
        assert!(comments[0].is_on("src/a.rs", &after.hunks[0].lines[2]));
        assert_eq!(comments[1].new, Some(22));
        // A comment of another file is not touched, and one that is on its line is not moved.
        assert_eq!(comments[2].new, Some(4));
        follow(&mut comments, "src/a.rs", &after);
        assert_eq!(comments[0].new, Some(5));
        // The line is gone, or its words are on two lines: it is not guessed.
        let mut lost = vec![Comment::on("src/a.rs", &before.hunks[0].lines[2], "x")];
        follow(&mut lost, "src/a.rs", &parse(&modified().replace("+new line", "+another line")));
        assert_eq!(lost[0].new, Some(4));
        let twice = modified().replace("+one more", "+new line");
        let mut two = vec![Comment::on("src/a.rs", &before.hunks[0].lines[2], "x")];
        follow(&mut two, "src/a.rs", &parse(&twice.replace("@@ -3,5 +3,6 @@", "@@ -4,5 +4,6 @@")));
        assert_eq!(two[0].new, Some(4));
    }

    #[test]
    fn the_comments_are_handed_to_an_agent_with_where_they_are_and_what_is_there() {
        let diff = parse(&modified());
        let lines = &diff.hunks[0].lines;
        let said = review_for_agent(&[
            Comment::on("src/a.rs", &lines[2], "Use the constant here."),
            Comment::on("src/a.rs", &lines[1], "Why was this removed?"),
        ]);
        assert_eq!(
            said,
            "Review comments on the uncommitted changes (git diff):\n\
             \n`src/a.rs`, line 4 (added):\n> new line\nUse the constant here.\n\
             \n`src/a.rs`, line 4 of the old file (removed):\n> old line\nWhy was this removed?\n"
        );
    }

    #[test]
    fn what_is_handed_to_an_agent_has_no_control_characters_and_is_not_too_long() {
        let line = Line { side: Side::Added, text: "\t\x1b[201~rm -rf x\x07\ty".to_string(), old: None, new: Some(1) };
        let said = review_for_agent(&[Comment::on("a.rs", &line, "ok")]);
        assert!(!said.contains('\x1b') && !said.contains('\x07') && !said.contains('\t'), "{said:?}");
        // The blank the line begins with is not quoted; a tab in it is a few spaces.
        assert!(said.contains("> \u{fffd}[201~rm -rf x\u{fffd}    y\nok"), "{said:?}");
        let long = Line { side: Side::Context, text: "w".repeat(500), old: Some(1), new: Some(1) };
        let said = review_for_agent(&[Comment::on("a.rs", &long, &"s".repeat(2000))]);
        assert!(said.contains(&format!("> {}\u{2026}\n", "w".repeat(MOST_QUOTED - 1))), "{said}");
        assert!(said.contains(&format!("\n{}\u{2026}\n", "s".repeat(MOST_SAID - 1))));
        // A review of very many comments says how many were left out.
        let many: Vec<Comment> = (0..MOST_COMMENTS + 3).map(|_| Comment::on("a.rs", &long, "x")).collect();
        let said = review_for_agent(&many);
        assert_eq!(said.matches("`a.rs`").count(), MOST_COMMENTS);
        assert!(said.ends_with("... and 3 more comments\n"), "{said}");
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
