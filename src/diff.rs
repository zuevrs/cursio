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

/// The most characters of a line that are read to be shown. A line of a minified bundle is one row of text that the window shapes
/// whole, and a row of a few megabytes stalls it; what is past this is not shown, and the line says so.
pub const MOST_SHOWN_LINE: usize = 4000;

/// What a line that was cut ends in.
const LINE_CUT: &str = " (line cut)";

/// The most comments that are handed to an agent in one go; what is past them is said as a number.
pub const MOST_COMMENTS: usize = 40;

/// The most characters of a line that is quoted to an agent, and of a comment.
pub(crate) const MOST_QUOTED: usize = 160;
const MOST_SAID: usize = 600;

/// The most characters of a line of a hunk, or of lines picked out of one, that are handed to an agent: the line of a minified
/// file is not put on an agent's line whole.
pub(crate) const MOST_SENT_LINE: usize = 2000;

/// How many lines of its hunk a comment keeps on each side of its line: what the line is in, and no more.
pub const AROUND: usize = 3;

/// What is put after the line that a comment is about, in the block that quotes it.
const HERE: &str = "  <-- here";

/// What an agent is told of a comment whose line is not in the change any more: the block that follows is from before.
const NO_LONGER: &str = "(this line is no longer in the change)";

/// The first line of the words that `review_for_agent` writes: the words of a review are known again by it, and a test reads what went to an
/// agent as a review by it.
pub const REVIEW_HEAD: &str = "Review comments on the uncommitted changes (git diff):";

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
    /// The line git put over the hunk that the line is in (`@@ -10,6 +10,8 @@ fn foo()`): where it is, and in what.
    /// Empty for a comment that was not given its surroundings (see `in_hunk`).
    pub head: String,
    /// Up to `AROUND` lines of the hunk just before the line, and just after it, as they were the last time the
    /// line was found in the change (see `follow`): what an agent that is told of the comment is shown the line in.
    pub before: Vec<Line>,
    pub after: Vec<Line>,
    /// The last look at the file did not find the line in its change (it was written over, or the file is as it was
    /// committed): the head and the lines around are from when it was found, and an agent is told so.
    pub gone: bool,
    /// Whether it was handed to an agent (`review_sent`): a comment stays on its line after that and says so.
    pub sent: Sent,
}

/// Where a comment stands with the agent it was written for: it stays on its line after it was handed over, says to whom and when, and
/// words written over it make it ready to be handed over again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Sent {
    /// Written, and not handed over yet.
    #[default]
    Not,
    /// Put on the line of an agent, called `who` there, at `at`.
    To { who: String, at: std::time::SystemTime },
    /// Handed over once, and its words are not what was handed over any more.
    Edited,
}

impl Comment {
    /// A comment on this line of a file, with no surroundings yet.
    pub fn on(path: &str, line: &Line, said: &str) -> Comment {
        Comment {
            path: path.to_string(),
            side: line.side,
            old: line.old,
            new: line.new,
            line: line.text.clone(),
            said: said.trim().to_string(),
            head: String::new(),
            before: Vec::new(),
            after: Vec::new(),
            gone: false,
            sent: Sent::Not,
        }
    }

    /// New words for the comment. Words that differ from what a comment that was handed over said make it ready to be handed over again
    /// (`Sent::Edited`); the same words, written down again, leave it as it was.
    pub fn rewrite(&mut self, said: String) {
        if said != self.said && matches!(self.sent, Sent::To { .. }) {
            self.sent = Sent::Edited;
        }
        self.said = said;
    }

    /// The comment was put on the line of the agent called `who` at `at`.
    pub fn hand_over(&mut self, who: &str, at: std::time::SystemTime) {
        self.sent = Sent::To { who: who.to_string(), at };
    }

    /// Whether it goes with the next hand-over: it was never handed over, or it was and has been written over since.
    pub fn is_ready(&self) -> bool {
        !matches!(self.sent, Sent::To { .. })
    }

    /// The number of its line and whether it counts the old file's lines (a line that was taken out has none in the new one): what the line
    /// over its words says as `line 5` or `old line 3`. None for a line that has no number.
    pub fn number(&self) -> Option<(usize, bool)> {
        match (self.side, self.old, self.new) {
            (Side::Removed, Some(old), _) | (_, Some(old), None) => Some((old, true)),
            (_, _, Some(new)) => Some((new, false)),
            _ => None,
        }
    }

    /// The comment, with the head of the hunk that its line is the `at`th of, and the lines around it: as many
    /// as the hunk has, up to `AROUND` on each side.
    pub fn in_hunk(mut self, hunk: &Hunk, at: usize) -> Comment {
        let end = at.min(hunk.lines.len());
        self.head = hunk.head.clone();
        self.before = hunk.lines[end.saturating_sub(AROUND)..end].to_vec();
        self.after = hunk.lines.iter().skip(at + 1).take(AROUND).cloned().collect();
        self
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

/// What a review holds, counted for the words that are said over it: how many comments, of how many files, and how many of them are new,
/// were handed over and are as they were, or were handed over and are written over since.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub total: usize,
    pub files: usize,
    pub new: usize,
    pub edited: usize,
    pub sent: usize,
}

impl Tally {
    /// How many go with the next hand-over.
    pub fn ready(&self) -> usize {
        self.new + self.edited
    }
}

/// The count of a review's comments (`Tally`).
pub fn tally(comments: &[Comment]) -> Tally {
    let mut files: Vec<&str> = comments.iter().map(|comment| comment.path.as_str()).collect();
    files.sort_unstable();
    files.dedup();
    let mut counted = Tally { total: comments.len(), files: files.len(), ..Tally::default() };
    for comment in comments {
        match comment.sent {
            Sent::Not => counted.new += 1,
            Sent::Edited => counted.edited += 1,
            Sent::To { .. } => counted.sent += 1,
        }
    }
    counted
}

/// The comments on the lines of a file follow the lines when they move (what was written above them has
/// put them further down): a comment that is on no line of the change now goes to the one line that has the
/// same words on the same side, when there is one and no more. A comment whose line is found, where it was
/// or where it went, takes the head of the hunk the line is in now and the lines around it as they are now:
/// they may have changed too, and an agent that is told of the comment is shown them. One whose line is not
/// found (written over, or the words are on two lines) is not guessed: it keeps what it had and is marked
/// `gone`, so that an agent is not shown a piece of a change that is not there as if it were.
pub fn follow(comments: &mut [Comment], path: &str, diff: &Diff) {
    let places = || {
        diff.hunks.iter().flat_map(|hunk| hunk.lines.iter().enumerate().map(move |(at, line)| (hunk, at, line)))
    };
    for comment in comments.iter_mut().filter(|comment| comment.path == path) {
        let found = places().find(|(_, _, line)| comment.is_on(path, line)).or_else(|| {
            let mut same = places().filter(|(_, _, line)| line.side == comment.side && line.text == comment.line);
            match (same.next(), same.next()) {
                (Some(only), None) => Some(only),
                _ => None,
            }
        });
        match found {
            Some((hunk, at, line)) => {
                *comment = Comment { old: line.old, new: line.new, gone: false, ..comment.clone() }.in_hunk(hunk, at)
            }
            None => comment.gone = true,
        }
    }
}

/// Text that is safe to hand to an agent as it is: what is not a character to
/// be read (a control, a bell, an escape) is a mark that says so, a tab is
/// a few spaces, and no more than `most` characters. A text that is cut ends where a whole cluster ends and says so with one mark, so the
/// name of a file with a family of emoji in it is not torn in two (build110, t4: `graphemes::head`, not a count of `char`s).
/// The characters that set a stretch of text to run the other way round (`wire::is_turning`, CVE-2021-42574) are taken out first, as they are from the
/// text of a page: a line of code that reads one way and means another is read from the left as it is (b3123), and the cut is of what is left, so that they
/// are not counted as letters.
pub(crate) fn plain(text: &str, most: usize) -> String {
    let text = crate::wire::without_turning(text);
    let text: &str = &text;
    let cut = text.chars().count() > most;
    let kept = if cut { crate::graphemes::head(text, most.saturating_sub(1)) } else { text };
    let mut out = String::new();
    for ch in kept.chars() {
        match ch {
            '\t' => out.push_str("    "),
            ch if ch.is_control() => out.push('\u{fffd}'),
            ch => out.push(ch),
        }
    }
    if cut {
        out.push('\u{2026}');
    }
    out
}

/// What a line of a hunk begins with, as git writes it.
fn sign(side: Side) -> &'static str {
    match side {
        Side::Context => " ",
        Side::Added => "+",
        Side::Removed => "-",
        Side::Note => "",
    }
}

/// The fence of a block of code that nothing in the block can end: three backticks, or one more than the longest run
/// of them in the block.
pub(crate) fn fence_for(block: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for ch in block.chars() {
        run = if ch == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat(longest.max(2) + 1)
}

/// A line of a block of a diff, safe to hand to an agent, with its sign and no line break.
fn quoted(side: Side, text: &str) -> String {
    format!("{}{}", sign(side), plain(text, MOST_QUOTED))
}

/// A line of a hunk as it is handed to an agent, with its sign and its line break: what is not a character to be read is a mark
/// (see `plain`), and not more than `MOST_SENT_LINE` characters of it. `cut` is counted up by one when the text was cut.
pub(crate) fn sent_line(line: &Line, cut: &mut usize) -> String {
    // What `plain` cuts is the text without the characters that turn a line round, and it is what is counted here.
    let text = crate::wire::without_turning(&line.text);
    if text.chars().nth(MOST_SENT_LINE).is_some() {
        *cut += 1;
    }
    format!("{}{}\n", sign(line.side), plain(&text, MOST_SENT_LINE))
}

/// A block of a diff as it is handed to an agent: after what is said of it (`told`, which ends in a line break), in a fence that no
/// line of it can end (a line of a markdown file may be a fence), and when lines were cut (`cut`, see `sent_line`) the end of the
/// block says how many, as it says when lines are missing.
pub(crate) fn fenced(told: &str, mut block: String, cut: usize) -> String {
    if cut > 0 {
        let (many, are) = if cut == 1 { ("line", "is") } else { ("lines", "are") };
        block.push_str(&format!("... {cut} {many} {are} cut at {MOST_SENT_LINE} characters\n"));
    }
    let fence = fence_for(&block);
    format!("{told}{fence}diff\n{block}{fence}\n")
}

/// The comments as an agent is told of them: for each, the file and the line, the piece of the change that the
/// line is in (the head of its hunk, the lines around it, and the line itself marked), and what was written about
/// it. Not more than `AROUND` lines on each side go with a comment, so that it takes a dozen lines at the most
/// (one more when the line is not in the change any more, and the comment says so).
pub fn review_for_agent(comments: &[Comment]) -> String {
    let mut out = format!("{REVIEW_HEAD}\n");
    for comment in comments.iter().take(MOST_COMMENTS) {
        let mut block = String::new();
        if !comment.head.is_empty() {
            block.push_str(&plain(&comment.head, MOST_QUOTED));
            block.push('\n');
        }
        for line in &comment.before {
            block.push_str(&quoted(line.side, &line.text));
            block.push('\n');
        }
        block.push_str(&quoted(comment.side, &comment.line));
        block.push_str(HERE);
        block.push('\n');
        for line in &comment.after {
            block.push_str(&quoted(line.side, &line.text));
            block.push('\n');
        }
        // A line of the change may be a fence itself (a markdown file's), and the block is not ended by it.
        let fence = fence_for(&block);
        let note = if comment.gone { format!("{NO_LONGER}\n") } else { String::new() };
        out.push_str(&format!(
            "\n`{}`, {}:\n{note}{fence}diff\n{block}{fence}\n",
            plain(&comment.path, MOST_QUOTED),
            comment.place()
        ));
        out.push_str(&plain(&comment.said, MOST_SAID));
        out.push('\n');
    }
    if comments.len() > MOST_COMMENTS {
        out.push_str(&format!("\n... and {} more comments\n", comments.len() - MOST_COMMENTS));
    }
    out
}

/// One comment of a review as the words of the review tell of it: the file and the line, which file the number counts in, and what was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub path: String,
    /// The number of the line, in the old file when `old` and in the new one when not; none where the words give none.
    pub number: Option<usize>,
    pub old: bool,
    pub said: String,
    /// The line is not in the change any more (`NO_LONGER`).
    pub gone: bool,
}

/// What the words of a review say of it, read back from them (b2077, N22): the comments that are told in them, and how many more were left out
/// of the words at `MOST_COMMENTS`. The chip that stands for a review in the field and in the sent message is drawn from this.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub told: Vec<Told>,
    pub more: usize,
}

impl Reading {
    /// How many comments the review has, those that were left out of the words too. `more` is a number that the words say, and words may say any number
    /// there is: the sum stops at the largest and does not wrap round to a small one.
    pub fn total(&self) -> usize {
        self.told.len().saturating_add(self.more)
    }

    /// How many files the comments that are told are in.
    pub fn files(&self) -> usize {
        let mut files: Vec<&str> = self.told.iter().map(|told| told.path.as_str()).collect();
        files.sort_unstable();
        files.dedup();
        files.len()
    }
}

/// The number and the side that a place in words says (`Comment::place`): `line 5 (added)` and `line 5 (unchanged)` count the new file, `line 5 of the
/// old file (removed)` and `line 5 of the old file` the old one, and `a line` has none. None where the words are no place.
fn read_place(place: &str) -> Option<(Option<usize>, bool)> {
    if place == "a line" {
        return Some((None, false));
    }
    let rest = place.strip_prefix("line ")?;
    let (number, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let number: usize = number.parse().ok()?;
    match after {
        "(added)" | "(unchanged)" => Some((Some(number), false)),
        "of the old file (removed)" | "of the old file" => Some((Some(number), true)),
        _ => None,
    }
}

/// The line over a comment's block, `` `path`, line 5 (added): ``, as the file, the number and the side. The file is closed by the last `` `, `` that a
/// place follows, so that a name that has one in it is not torn.
fn read_head(line: &str) -> Option<(String, Option<usize>, bool)> {
    let body = line.strip_prefix('`')?.strip_suffix(':')?;
    body.rmatch_indices("`, ").find_map(|(at, _)| {
        let (number, old) = read_place(&body[at + 3..])?;
        Some((body[..at].to_string(), number, old))
    })
}

/// The comments that the words of a review tell of, read back from them: none where the words are not a review's (the first line is not its head) or tell
/// of no comment. The words are read the way `review_for_agent` wrote them: the head, and for each comment a line with the file and the place, the
/// note that the line is not in the change any more where it is not, a fenced block that no line of it can end, and the comment's words on the one line
/// after the fence (what the person wrote cannot pass for the line of another comment: it is read as words).
pub fn read_review(text: &str) -> Option<Reading> {
    let mut lines = text.lines();
    if lines.next()? != REVIEW_HEAD {
        return None;
    }
    let mut reading = Reading::default();
    while let Some(line) = lines.next() {
        if let Some(more) = line.strip_prefix("... and ").and_then(|rest| rest.strip_suffix(" more comments")).and_then(|count| count.parse::<usize>().ok()) {
            reading.more = more;
            continue;
        }
        let Some((path, number, old)) = read_head(line) else { continue };
        let mut next = lines.next();
        let gone = next == Some(NO_LONGER);
        if gone {
            next = lines.next();
        }
        let Some(fence) = next.and_then(|open| open.strip_suffix("diff")).filter(|ticks| ticks.len() >= 3 && ticks.chars().all(|ch| ch == '`')) else { break };
        for inside in lines.by_ref() {
            if inside == fence {
                break;
            }
        }
        let said = lines.next().unwrap_or_default().to_string();
        reading.told.push(Told { path, number, old, said, gone });
    }
    (!reading.told.is_empty()).then_some(reading)
}

/// The most bytes of the words of a review that are read back from a file: what `review_for_agent` writes is far under it.
const MOST_REVIEW_FILE: u64 = 512 * 1024;

/// Whether `path` is the file under the chip of a review that the window kept for a message in `dir`, by its name: `review-3fa2b1c4d5e6.md`.
pub fn is_review_file(path: &str, dir: &std::path::Path) -> bool {
    let path = std::path::Path::new(path);
    path.parent() == Some(dir) && path.extension().is_some_and(|extension| extension == "md") && path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| stem.starts_with("review-"))
}

/// The words of a review under a chip, read again from its file (bounded, and not trusted because the window wrote the file): none where the file is
/// gone, is too big, or does not hold a review's words.
pub fn review_text_of_file(path: &str) -> Option<String> {
    use std::io::Read as _;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MOST_REVIEW_FILE + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MOST_REVIEW_FILE && read_review(&text).is_some()).then_some(text)
}

/// What the file under a chip of a review tells of the review: none where it is not one (`review_text_of_file`).
pub fn read_review_file(path: &str) -> Option<Reading> {
    review_text_of_file(path).and_then(|text| read_review(&text))
}

impl Hunk {
    pub fn counts(&self) -> (usize, usize) {
        let of = |side| self.lines.iter().filter(|line| line.side == side).count();
        (of(Side::Added), of(Side::Removed))
    }

    /// Whether the hunk has fewer lines than its head says it has (`@@ -10,6 +12,8 @@`: six lines of the file as it was and eight of the file as it is), which is
    /// what a text that ended inside it looks like. A head that does not say (a merge's) is taken as whole.
    fn has_fewer_lines(&self) -> bool {
        let Some((was, now)) = lengths(&self.head) else { return false };
        let (mut old, mut new) = (0, 0);
        for line in &self.lines {
            old += usize::from(matches!(line.side, Side::Context | Side::Removed));
            new += usize::from(matches!(line.side, Side::Context | Side::Added));
        }
        old < was || new < now
    }

    /// The hunk as an agent is told of it: where, and what changed, as a block
    /// of a diff. Not more of it than an agent is given in one go: not more than `MOST_SENT` lines, and of each not more than
    /// `MOST_SENT_LINE` characters.
    pub fn for_agent(&self, path: &str) -> String {
        let mut block = format!("{}\n", plain(&self.head, MOST_QUOTED));
        let mut cut = 0;
        for line in self.lines.iter().take(MOST_SENT) {
            block.push_str(&sent_line(line, &mut cut));
        }
        if self.lines.len() > MOST_SENT {
            block.push_str(&format!("... and {} more lines\n", self.lines.len() - MOST_SENT));
        }
        fenced(&format!("This change in `{}` (git diff):\n", plain(path, MOST_SENT_LINE)), block, cut)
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

    /// Whether this is the first part of a change and not all of it: the text it was read from ended inside the last hunk, which then has fewer lines than its
    /// head says (git's own head, or the one `all_added` writes for a file of which only the first lines are kept). A text that was read to its end has them
    /// all, so the readers of git (each stops at a most of bytes) and of a new file need no word of their own to say that they stopped.
    pub fn is_cut(&self) -> bool {
        self.hunks.last().is_some_and(Hunk::has_fewer_lines)
    }

    /// For a change that is cut: how many of its changed lines are shown, and how many there are in all by `all`, the count that the list of changes has of the file. None
    /// for a change that is whole, and where the list has no count of the file, or none that is more than what is shown (then there is no whole number to say beside it).
    pub fn cut_at(&self, all: Option<&Count>) -> Option<(usize, usize)> {
        let all = all.filter(|count| !count.binary)?;
        let (added, removed) = self.counts();
        let (shown, whole) = (added + removed, all.added + all.removed);
        (self.is_cut() && whole > shown).then_some((shown, whole))
    }
}

/// A line of no more than `MOST_SHOWN_LINE` characters: the line as it is, or its first characters (cut where a whole cluster ends, so
/// that a flag or a family of emoji is not torn in two) and the note that the rest is not shown.
pub fn cut_line(line: &str) -> std::borrow::Cow<'_, str> {
    match line.char_indices().nth(MOST_SHOWN_LINE) {
        None => std::borrow::Cow::Borrowed(line),
        Some(_) => std::borrow::Cow::Owned(format!("{}{LINE_CUT}", crate::graphemes::head(line, MOST_SHOWN_LINE))),
    }
}

/// A text with each of its lines cut so (see `cut_line`), and its line breaks as they were: the same text when no line is long.
pub fn cut_lines(text: String) -> String {
    // A line of no more bytes than the most has no more characters: a text of short lines is told so without counting them.
    if text.split('\n').all(|line| line.len() <= MOST_SHOWN_LINE) {
        return text;
    }
    let mut out = String::new();
    for part in text.split_inclusive('\n') {
        let (line, end) = part.strip_suffix('\n').map_or((part, ""), |line| (line, "\n"));
        out.push_str(&cut_line(line));
        out.push_str(end);
    }
    out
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

/// How many lines a hunk has, in the file that was and in the file that is, from the line git puts over it: `@@ -10,6 +12,8 @@ fn foo()` is 6 and 8, and a side
/// that has no count (`@@ -10 +12 @@`) is one line.
fn lengths(head: &str) -> Option<(usize, usize)> {
    let rest = head.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(' ')?;
    let new = rest.strip_prefix('+')?.split(' ').next()?;
    let length = |text: &str| match text.split_once(',') {
        Some((_, count)) => count.parse::<usize>().ok(),
        None => Some(1),
    };
    Some((length(old)?, length(new)?))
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
        // A hunk that git says starts at the largest number has no line after it that is numbered again from 0: the numbers stay at the end.
        at = Some((old.saturating_add(usize::from(was.is_some())), new.saturating_add(usize::from(now.is_some()))));
        hunk.lines.push(Line { side, text: cut_line(text).into_owned(), old: was, new: now });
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
        .map(|(ix, line)| Line { side: Side::Added, text: cut_line(line).into_owned(), old: None, new: Some(ix + 1) })
        .collect();
    if lines.is_empty() {
        return Diff::default();
    }
    Diff { hunks: vec![Hunk { head: format!("@@ -0,0 +1,{total} @@ new file"), lines }], binary: false }
}

/// What `git diff --numstat -z` said: for each file, how many lines were put in
/// and taken out, by its path. A file that git was asked to look for renames of
/// (`-M`) and found one is a record with no path, and the two paths after it
/// (the one it had, the one it has): its lines are by the second, and once.
pub fn parse_numstat(bytes: &[u8]) -> HashMap<String, Count> {
    let mut counts = HashMap::new();
    let mut records = bytes.split(|byte| *byte == 0).filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        let record = String::from_utf8_lossy(record);
        let mut parts = record.trim_start_matches('\n').splitn(3, '\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let count = match (added.parse::<usize>(), removed.parse::<usize>()) {
            (Ok(added), Ok(removed)) => Count { added, removed, binary: false },
            // `-` and `-`: not text.
            _ => Count { added: 0, removed: 0, binary: true },
        };
        if path.is_empty() {
            let (_was, now) = (records.next(), records.next());
            if let Some(now) = now {
                counts.insert(String::from_utf8_lossy(now).into_owned(), count);
            }
            continue;
        }
        counts.insert(path.to_string(), count);
    }
    counts
}

/// A number with its thousands told apart the way the window's language writes them: `1007` is `1,007` in English and `1 007` in Russian, which sets the groups apart with a space. This is
/// the one way the program writes a count (b340): a count that comes as a `u64` (tokens, bytes, MiB) goes in as `as usize`, the same number on a 64-bit target.
pub fn thousands(number: usize) -> String {
    thousands_in(crate::i18n::lang(), number)
}

/// `thousands` for a language that is named, which is what a table test and a line that is written for a reader of another language ask for. Russian writes the space as a no-break space, so a
/// count is never broken in two at the end of a line.
pub fn thousands_in(lang: crate::i18n::Lang, number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    match lang {
        crate::i18n::Lang::En => out,
        crate::i18n::Lang::Ru => out.replace(',', "\u{a0}"),
    }
}

/// `thousands` for a sentence that is English whatever the window speaks (a brief or a review that is sent to another agent, a note of the engine): the comma, in every window.
pub fn thousands_en(number: usize) -> String {
    thousands_in(crate::i18n::Lang::En, number)
}

/// A count that may be a lower bound: of a list that is whole it is the number with its thousands told apart, `2,999`, and of a list that
/// was cut at the most that is kept (`gitops::Status::more`, `disk::is_cut`) it is the same number with a plus, `3,000+`, since there are at
/// least that many and the person is told so (b52). A whole count said `2999` until b205, where the Branch view and every other count of the
/// window said `2,999`: one number is one writing. Every place that shows a count made from such a list takes it from here: none writes the
/// plus itself.
pub fn at_least(count: usize, cut: bool) -> String {
    if cut { format!("{}+", thousands(count)) } else { thousands(count) }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod turning_tests;
#[cfg(test)]
mod at_least_tests;
#[cfg(test)]
mod crlf_tests;
#[cfg(test)]
mod sent_tests;
#[cfg(test)]
mod review_read_tests;
#[cfg(test)]
mod review_count_tests;
// A change that was read in part is known by its last hunk.
#[cfg(test)]
mod cut_tests;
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
    fn a_line_of_a_megabyte_is_not_handed_to_an_agent_whole_and_no_key_goes_with_it() {
        let hunk = Hunk {
            head: "@@ -1,3 +1,3 @@".to_string(),
            lines: vec![
                Line { side: Side::Context, text: "x".repeat(1 << 20), old: Some(1), new: Some(1) },
                Line { side: Side::Added, text: "a\u{1b}[31m\u{3}b\tc".to_string(), old: None, new: Some(2) },
                Line { side: Side::Removed, text: "y".repeat(5000), old: Some(2), new: None },
            ],
        };
        let said = hunk.for_agent("min.js");
        assert!(said.len() < 10_000, "{} bytes were handed over", said.len());
        assert!(said.lines().all(|row| row.chars().count() <= 2_100), "a row is longer than a line may be");
        assert!(!said.chars().any(|ch| ch.is_control() && ch != '\n'), "a control character went with it: {said:?}");
        assert!(said.contains("+a\u{fffd}[31m\u{fffd}b    c\n"), "{said:?}");
        assert!(said.contains("\u{2026}\n"), "a line that was cut ends in the mark of it");
        assert!(said.contains("... 2 lines are cut at"), "and the end says how many were: {said:?}");
        // Lines that are all short say nothing of the kind.
        assert!(!parse(&modified()).hunks[0].for_agent("a").contains("cut"));
    }

    #[test]
    fn a_line_of_a_minified_file_is_cut_where_the_change_is_read() {
        let long = "y".repeat(2 << 20);
        let text = format!("@@ -1,2 +1,2 @@\n-{long}\n+{long}z\n context\n");
        let diff = parse(&text);
        let lines = &diff.hunks[0].lines;
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|line| line.text.chars().count() <= 4_100), "a line was kept whole");
        assert!(lines[0].text.ends_with("(line cut)") && lines[1].text.ends_with("(line cut)"));
        assert_eq!(lines[2].text, "context");
        // The same for a file that is new, which is all put in.
        let added = all_added(&format!("{long}\nshort\n"), 10);
        assert!(added.hunks[0].lines.iter().all(|line| line.text.chars().count() <= 4_100));
        assert_eq!(added.hunks[0].lines[1].text, "short");
    }

    #[test]
    fn a_line_is_cut_at_a_character_and_a_line_that_is_not_long_is_not_touched() {
        let most = MOST_SHOWN_LINE;
        assert!(matches!(cut_line("short"), std::borrow::Cow::Borrowed("short")));
        let exact = "a".repeat(most);
        assert_eq!(cut_line(&exact), exact.as_str(), "exactly the most is not a cut");
        let over = "a".repeat(most + 1);
        assert_eq!(cut_line(&over), format!("{exact} (line cut)"));
        // Letters of more than one byte: the cut is after a whole one.
        let wide = "\u{1f600}".repeat(most + 5);
        let cut = cut_line(&wide);
        assert_eq!(cut.chars().count(), most + " (line cut)".chars().count());
        assert!(cut.starts_with('\u{1f600}') && cut.ends_with(" (line cut)"));
        // Each line of a text, and the line breaks as they were.
        let text = format!("one\r\n{over}\n\n{over}");
        assert_eq!(cut_lines(text), format!("one\r\n{exact} (line cut)\n\n{exact} (line cut)"));
        assert_eq!(cut_lines("a\nb\n".to_string()), "a\nb\n");
        assert_eq!(cut_lines(String::new()), "");
    }

    #[test]
    fn a_line_that_is_a_fence_does_not_end_the_block_it_is_handed_in() {
        let line = |side, text: &str, new| Line { side, text: text.to_string(), old: None, new: Some(new) };
        let hunk = Hunk {
            head: "@@ -1,2 +1,3 @@".to_string(),
            lines: vec![line(Side::Context, "intro", 1), line(Side::Added, "```", 2), line(Side::Added, "text after it", 3)],
        };
        let said = hunk.for_agent("README.md");
        assert!(said.contains("\n````diff\n") && said.ends_with("\n+text after it\n````\n"), "{said}");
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

    /// A hunk of twelve lines that did not change, for the comments that are near its ends and in its middle.
    fn twelve() -> Hunk {
        Hunk {
            head: "@@ -1,12 +1,12 @@ fn long()".to_string(),
            lines: (0..12)
                .map(|ix| Line { side: Side::Context, text: format!("l{ix}"), old: Some(ix + 1), new: Some(ix + 1) })
                .collect(),
        }
    }

    fn texts(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn a_comment_keeps_the_head_of_its_hunk_and_three_lines_either_side_of_its_line() {
        let hunk = twelve();
        let middle = Comment::on("a.rs", &hunk.lines[6], "x").in_hunk(&hunk, 6);
        assert_eq!(middle.head, "@@ -1,12 +1,12 @@ fn long()");
        assert_eq!((texts(&middle.before), texts(&middle.after)), (vec!["l3", "l4", "l5"], vec!["l7", "l8", "l9"]));
        // Near the ends of a hunk, what there is of it: nothing before the first line, a line after the last but one.
        let first = Comment::on("a.rs", &hunk.lines[0], "x").in_hunk(&hunk, 0);
        assert_eq!((texts(&first.before), texts(&first.after)), (vec![], vec!["l1", "l2", "l3"]));
        let second = Comment::on("a.rs", &hunk.lines[1], "x").in_hunk(&hunk, 1);
        assert_eq!((texts(&second.before), texts(&second.after)), (vec!["l0"], vec!["l2", "l3", "l4"]));
        let last_but_one = Comment::on("a.rs", &hunk.lines[10], "x").in_hunk(&hunk, 10);
        assert_eq!((texts(&last_but_one.before), texts(&last_but_one.after)), (vec!["l7", "l8", "l9"], vec!["l11"]));
        let last = Comment::on("a.rs", &hunk.lines[11], "x").in_hunk(&hunk, 11);
        assert_eq!((texts(&last.before), texts(&last.after)), (vec!["l8", "l9", "l10"], vec![]));
        // A place that is not in the hunk is not an error either.
        let off = Comment::on("a.rs", &hunk.lines[0], "x").in_hunk(&hunk, 40);
        assert_eq!((texts(&off.before), texts(&off.after)), (vec!["l9", "l10", "l11"], vec![]));
        // What is around a line does not make it another line.
        assert!(middle.is_on_the_line_of(&Comment::on("a.rs", &hunk.lines[6], "y")));
        assert!(middle.is_on("a.rs", &hunk.lines[6]));
    }

    /// The first hunk of `modified()` after something was written above it: it starts further down, and a line of
    /// context came above the line that was commented.
    fn grown_above() -> String {
        [
            "diff --git a/src/a.rs b/src/a.rs",
            "--- a/src/a.rs",
            "+++ b/src/a.rs",
            "@@ -4,6 +6,7 @@ fn first()",
            " keep zero",
            " keep one",
            "-old line",
            "+new line",
            "+one more",
            " keep two",
        ]
        .join("\n")
            + "\n"
    }

    /// A comment on `+new line` of the first hunk of `modified()`, as it is written.
    fn on_new_line() -> Comment {
        let diff = parse(&modified());
        Comment::on("src/a.rs", &diff.hunks[0].lines[2], "Use the constant here.").in_hunk(&diff.hunks[0], 2)
    }

    #[test]
    fn a_comment_that_moves_takes_the_piece_of_the_change_it_is_in_now() {
        let mut comments = vec![on_new_line()];
        assert_eq!(comments[0].head, "@@ -3,5 +3,6 @@ fn first()");
        assert_eq!(texts(&comments[0].before), ["keep one", "old line"]);
        // The hunk grew above the line and starts further down: the line is further down, and the head and the
        // lines round it are the ones of the hunk now, not those of when it was written.
        let now = parse(&grown_above());
        follow(&mut comments, "src/a.rs", &now);
        let moved = &comments[0];
        assert_eq!(moved.new, Some(8));
        assert_eq!(moved.head, "@@ -4,6 +6,7 @@ fn first()");
        assert_eq!(texts(&moved.before), ["keep zero", "keep one", "old line"]);
        assert_eq!(texts(&moved.after), ["one more", "keep two"]);
        assert!(!moved.gone && moved.is_on("src/a.rs", &now.hunks[0].lines[3]));
    }

    #[test]
    fn a_comment_that_stays_where_it_is_takes_the_lines_that_changed_round_it() {
        let mut comments = vec![on_new_line()];
        let edited = modified().replace("\n keep one\n", "\n keep 1\n").replace("\n keep two\n", "\n keep two, edited\n");
        follow(&mut comments, "src/a.rs", &parse(&edited));
        assert_eq!(comments[0].new, Some(4));
        assert_eq!(texts(&comments[0].before), ["keep 1", "old line"]);
        assert_eq!(texts(&comments[0].after), ["one more", "keep two, edited", ""]);
        assert!(!comments[0].gone);
        // Nothing round it changed since: nothing is different.
        let seen = comments.clone();
        follow(&mut comments, "src/a.rs", &parse(&edited));
        assert_eq!(comments, seen);
    }

    #[test]
    fn a_comment_whose_line_is_gone_keeps_what_it_had_and_is_marked() {
        let written = on_new_line();
        let mut comments = vec![written.clone()];
        follow(&mut comments, "src/a.rs", &parse(&modified().replace("+new line", "+another line")));
        assert_eq!(comments[0], Comment { gone: true, ..written.clone() });
        // A file that is as it was committed has no line in its change.
        let mut none = vec![written.clone()];
        follow(&mut none, "src/a.rs", &Diff::default());
        assert_eq!(none[0], Comment { gone: true, ..written });
        // The line may come back: the comment is on it, with what is round it now.
        follow(&mut comments, "src/a.rs", &parse(&grown_above()));
        assert_eq!((comments[0].gone, comments[0].new), (false, Some(8)));
        assert_eq!(texts(&comments[0].before), ["keep zero", "keep one", "old line"]);
    }

    #[test]
    fn a_comment_on_words_that_are_on_two_lines_does_not_move_and_is_marked() {
        let written = on_new_line();
        let mut comments = vec![written.clone()];
        let twice = modified().replace("+one more", "+new line").replace("@@ -3,5 +3,6 @@", "@@ -4,5 +4,6 @@");
        follow(&mut comments, "src/a.rs", &parse(&twice));
        // Nothing moves, as before: it is only said that the line is not where it was.
        assert_eq!(comments[0], Comment { gone: true, ..written });
    }

    #[test]
    fn what_an_agent_is_told_of_a_comment_is_the_change_as_it_is_now_or_that_it_is_not_there() {
        let mut comments = vec![on_new_line()];
        follow(&mut comments, "src/a.rs", &parse(&grown_above()));
        let block = "```diff\n\
                     @@ -4,6 +6,7 @@ fn first()\n\
                     \x20keep zero\n\
                     \x20keep one\n\
                     -old line\n\
                     +new line  <-- here\n\
                     +one more\n\
                     \x20keep two\n\
                     ```\n\
                     Use the constant here.\n";
        assert_eq!(
            review_for_agent(&comments),
            format!("Review comments on the uncommitted changes (git diff):\n\n`src/a.rs`, line 8 (added):\n{block}")
        );
        // The line is written over: what is told is from before, and the agent is told that it is.
        follow(&mut comments, "src/a.rs", &parse(&grown_above().replace("+new line", "+another line")));
        assert_eq!(
            review_for_agent(&comments),
            format!(
                "Review comments on the uncommitted changes (git diff):\n\n`src/a.rs`, line 8 (added):\n\
                 (this line is no longer in the change)\n{block}"
            )
        );
    }

    #[test]
    fn a_comment_is_handed_to_an_agent_with_its_piece_of_the_change_and_the_line_marked() {
        let diff = parse(&modified());
        let hunk = &diff.hunks[0];
        let said = review_for_agent(&[Comment::on("src/a.rs", &hunk.lines[2], "  Use the constant here.  ").in_hunk(hunk, 2)]);
        assert_eq!(
            said,
            "Review comments on the uncommitted changes (git diff):\n\
             \n`src/a.rs`, line 4 (added):\n\
             ```diff\n\
             @@ -3,5 +3,6 @@ fn first()\n\
             \x20keep one\n\
             -old line\n\
             +new line  <-- here\n\
             +one more\n\
             \x20keep two\n\
             \x20\n\
             ```\n\
             Use the constant here.\n"
        );
    }

    #[test]
    fn the_comments_of_two_files_are_handed_over_each_with_its_own_piece() {
        let diff = parse(&modified());
        let said = review_for_agent(&[
            Comment::on("src/a.rs", &diff.hunks[0].lines[1], "Why was this removed?").in_hunk(&diff.hunks[0], 1),
            Comment::on("src/b.rs", &diff.hunks[1].lines[1], "Say what y is.").in_hunk(&diff.hunks[1], 1),
        ]);
        assert_eq!(
            said,
            "Review comments on the uncommitted changes (git diff):\n\
             \n`src/a.rs`, line 4 of the old file (removed):\n\
             ```diff\n\
             @@ -3,5 +3,6 @@ fn first()\n\
             \x20keep one\n\
             -old line  <-- here\n\
             +new line\n\
             +one more\n\
             \x20keep two\n\
             ```\n\
             Why was this removed?\n\
             \n`src/b.rs`, line 21 (added):\n\
             ```diff\n\
             @@ -20,2 +21,2 @@\n\
             -x\n\
             +y  <-- here\n\
             \x20z\n\
             \\ No newline at end of file\n\
             ```\n\
             Say what y is.\n"
        );
    }

    #[test]
    fn a_comment_near_the_start_or_the_end_of_a_hunk_is_handed_over_with_what_there_is() {
        let diff = parse(&modified());
        // The first line of a hunk: nothing above it. The last of a file that does not end with a line break: the note
        // that git makes of it is the last line of the piece.
        let first = Comment::on("src/b.rs", &diff.hunks[1].lines[0], "Why x?").in_hunk(&diff.hunks[1], 0);
        let last = Comment::on("src/b.rs", &diff.hunks[1].lines[2], "And z?").in_hunk(&diff.hunks[1], 2);
        let said = review_for_agent(&[first, last]);
        assert_eq!(
            said,
            "Review comments on the uncommitted changes (git diff):\n\
             \n`src/b.rs`, line 20 of the old file (removed):\n\
             ```diff\n\
             @@ -20,2 +21,2 @@\n\
             -x  <-- here\n\
             +y\n\
             \x20z\n\
             \\ No newline at end of file\n\
             ```\n\
             Why x?\n\
             \n`src/b.rs`, line 22 (unchanged):\n\
             ```diff\n\
             @@ -20,2 +21,2 @@\n\
             -x\n\
             +y\n\
             \x20z  <-- here\n\
             \\ No newline at end of file\n\
             ```\n\
             And z?\n"
        );
        // A comment that was not given its surroundings is the line alone, and no head.
        let alone = review_for_agent(&[Comment::on("a.rs", &diff.hunks[0].lines[0], "ok")]);
        assert!(alone.ends_with("`a.rs`, line 3 (unchanged):\n```diff\n keep one  <-- here\n```\nok\n"), "{alone}");
    }

    #[test]
    fn what_is_handed_to_an_agent_has_no_control_characters_and_is_not_too_long() {
        let line = Line { side: Side::Added, text: "\t\x1b[201~rm -rf x\x07\ty".to_string(), old: None, new: Some(1) };
        let hunk = Hunk { head: "@@ -0,0 +1 @@ fn \x1b[201~()".to_string(), lines: vec![line.clone()] };
        let said = review_for_agent(&[Comment::on("a\x1b.rs", &line, "ok").in_hunk(&hunk, 0)]);
        assert!(!said.contains('\x1b') && !said.contains('\x07') && !said.contains('\t'), "{said:?}");
        // The blank that the line begins with is kept, as it is code that is indented; a tab in it is a few spaces.
        assert!(said.contains("\n+    \u{fffd}[201~rm -rf x\u{fffd}    y  <-- here\n```\nok\n"), "{said:?}");
        // What git put over the hunk, and the name of the file, are made safe as well.
        assert!(said.contains("\n@@ -0,0 +1 @@ fn \u{fffd}[201~()\n") && said.contains("`a\u{fffd}.rs`"), "{said:?}");
        // What is around the line is as safe, and as short, as the line.
        let around = Hunk { head: "@@ -1,2 +1,2 @@".to_string(), lines: vec![
            Line { side: Side::Context, text: "\x07".to_string(), old: Some(1), new: Some(1) },
            Line { side: Side::Context, text: "w".repeat(500), old: Some(2), new: Some(2) },
        ] };
        let said = review_for_agent(&[Comment::on("a.rs", &around.lines[1], "ok").in_hunk(&around, 1)]);
        assert!(said.contains("\n \u{fffd}\n"), "{said:?}");
        assert!(said.contains(&format!("\n {}\u{2026}  <-- here\n", "w".repeat(MOST_QUOTED - 1))), "{said}");
        let long = Line { side: Side::Context, text: "w".repeat(500), old: Some(1), new: Some(1) };
        let said = review_for_agent(&[Comment::on("a.rs", &long, &"s".repeat(2000))]);
        assert!(said.contains(&format!("\n{}\u{2026}\n", "s".repeat(MOST_SAID - 1))));
    }

    #[test]
    fn a_line_of_the_change_that_is_a_fence_does_not_end_the_block_that_quotes_it() {
        // A comment on a line of a markdown file, between the two lines that open and close a block of code there.
        let line = |side, text: &str, old, new| Line { side, text: text.to_string(), old, new };
        let hunk = Hunk {
            head: "@@ -1,4 +1,4 @@".to_string(),
            lines: vec![
                line(Side::Context, "```", Some(1), Some(1)),
                line(Side::Removed, "old", Some(2), None),
                line(Side::Added, "new", None, Some(2)),
                line(Side::Context, "```", Some(3), Some(3)),
            ],
        };
        let said = review_for_agent(&[Comment::on("README.md", &hunk.lines[2], "Say why.").in_hunk(&hunk, 2)]);
        assert_eq!(
            said,
            "Review comments on the uncommitted changes (git diff):\n\
             \n\
             `README.md`, line 2 (added):\n\
             ````diff\n\
             @@ -1,4 +1,4 @@\n\
             \x20```\n\
             -old\n\
             +new  <-- here\n\
             \x20```\n\
             ````\n\
             Say why.\n"
        );
        // Where no line has backticks, the fence is the usual three.
        let usual = review_for_agent(&[Comment::on("a.rs", &hunk.lines[1], "ok")]);
        assert!(usual.contains("\n```diff\n-old  <-- here\n```\n"), "{usual}");
    }

    #[test]
    fn a_review_of_very_many_comments_takes_a_dozen_lines_for_each_and_says_how_many_were_left_out() {
        let hunk = twelve();
        let many: Vec<Comment> =
            (0..MOST_COMMENTS + 3).map(|_| Comment::on("a.rs", &hunk.lines[6], "x").in_hunk(&hunk, 6)).collect();
        let said = review_for_agent(&many);
        assert_eq!(said.matches("`a.rs`").count(), MOST_COMMENTS);
        assert!(said.ends_with("\n... and 3 more comments\n"), "{said}");
        // The most that a comment takes: a blank line, the file, the fence, the head, three lines, the line, three lines,
        // the fence, and the words. And the header, and the blank line and the line that say how many were left out.
        assert_eq!(said.lines().count(), 1 + MOST_COMMENTS * 13 + 2);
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

    /// One count is one writing in each language: English sets the groups apart with a comma and Russian with a no-break space, and a number under a thousand is the same in both.
    #[test]
    fn a_count_is_written_the_way_the_language_of_the_window_writes_it() {
        use crate::i18n::Lang;
        let table = [
            (0, "0", "0"),
            (999, "999", "999"),
            (1_000, "1,000", "1\u{a0}000"),
            (5_000, "5,000", "5\u{a0}000"),
            (12_345, "12,345", "12\u{a0}345"),
            (1_234_567, "1,234,567", "1\u{a0}234\u{a0}567"),
        ];
        for (number, english, russian) in table {
            assert_eq!(thousands_in(Lang::En, number), english, "{number}");
            assert_eq!(thousands_in(Lang::Ru, number), russian, "{number}");
        }
        // The count that a window writes asks the window's language, and a test's is English unless it asks for another.
        assert_eq!(thousands(1_234), "1,234");
        let _speaking = crate::i18n::forced::speak(Lang::Ru);
        assert_eq!(thousands(1_234), "1\u{a0}234");
        assert_eq!(at_least(3_000, true), "3\u{a0}000+");
        assert_eq!(thousands_en(1_234), "1,234", "a sentence that stays English keeps the English comma in a Russian window");
    }
}
