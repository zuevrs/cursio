//! The page of one commit in the Branch view: what the commit changed, a line for each of its files with how it was changed and how many lines it took in and out, under a
//! head that says which commit it is and who made it. It is a plain value made from what git said (`gitops::Changes`), so the cut, the counts and the heights are tested
//! without a window; `commit_block` draws it where the block of the view stands, in the panel (every file, the list scrolls) and in the popover (a few, and how many more).

use super::branch_view::GAP;
use crate::diff::Count;
use crate::gitops::{self, Changes, Kind};

/// The heights of the parts, in points: the head (the way back, the commit and its words), the line of who made it and when, a file, and a line of plain words (the foot, what
/// is cut, why nothing is shown). Every part has one height and every line is cut with an ellipsis, so the height of a page is a sum.
pub(in crate::workspace) const HEAD: f32 = 28.0;
pub(in crate::workspace) const META: f32 = 22.0;
pub(in crate::workspace) const FILE: f32 = 24.0;
pub(in crate::workspace) const LINE: f32 = 22.0;

/// How many files the card of the popover lists: it has the height of its parts and no scroll, so a commit that changed more says how many it leaves out.
pub(in crate::workspace) const MOST_IN_CARD: usize = 8;

/// One file of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct File {
    pub path: String,
    pub kind: Kind,
    /// Where a file that was renamed came from (`path` is where it went).
    pub from: Option<String>,
    pub count: Option<Count>,
}

/// What the row of a file says besides its letter and its counts: its name, and after it in a fainter ink the folders it is in (none for a file at the top of the project).
/// A file that moved says where it was as well, with the path it had in full: one row names both.
pub(in crate::workspace) fn words_of(file: &File) -> (String, Option<String>) {
    let (name, folders) = match file.path.rsplit_once('/') {
        Some((folders, name)) => (name.to_string(), Some(format!("{folders}/"))),
        None => (file.path.clone(), None),
    };
    let rest = match (&file.from, folders) {
        (Some(from), Some(folders)) => Some(tr_f!("{folders} (was {from})", folders = folders, from = from)),
        (Some(from), None) => Some(tr_f!("(was {from})", from = from)),
        (None, folders) => folders,
    };
    (name, rest)
}

/// What stands under the head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Body {
    /// git is being asked.
    Reading,
    /// git could not say, and why in a sentence; or the commit changed no file.
    Said(String),
    /// The files, and how many more where the list was cut (here or by the answer).
    Files { rows: Vec<File>, left: usize },
}

/// What the commit came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Foot {
    /// How many files it changed, with the ones that are not listed.
    pub files: usize,
    /// How many lines went in and out, where git counted them all: not where a file is not text or the list was cut.
    pub lines: Option<(usize, usize)>,
    /// It is a merge: the files are what it brought in, against its first parent.
    pub merge: bool,
}

/// The page of a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Page {
    pub oid: String,
    pub short: String,
    pub subject: String,
    /// Who made it and how long ago; none until git has said.
    pub who: Option<String>,
    pub age: Option<String>,
    pub body: Body,
    pub foot: Option<Foot>,
}

/// What the commit's view has of it: the commit as the graph showed it, and what git said of its files once it did.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct Asked<'a> {
    pub oid: &'a str,
    pub short: &'a str,
    pub subject: &'a str,
    pub got: Option<&'a Result<Changes, gitops::Error>>,
}

/// How a file of the commit stands in the list of the Changes, by its mark (the letter and the colour that the rows of git use).
pub(in crate::workspace) fn mark(kind: Kind) -> crate::files::Mark {
    match kind {
        Kind::Added => crate::files::Mark::Added,
        Kind::Deleted => crate::files::Mark::Deleted,
        Kind::Renamed | Kind::Copied => crate::files::Mark::Renamed,
        Kind::Modified | Kind::TypeChanged => crate::files::Mark::Modified,
    }
}

/// One line of the menu of the base: what it says, the base that choosing it picks (none: the project's usual one) and whether it can be chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct BaseLine {
    pub words: String,
    pub pick: Option<String>,
    pub enabled: bool,
}

/// The lines of the menu of the base, open where `Into main` was pressed: the usual base first where another was picked (the way back), then the branches that the view can be
/// compared with, the one it is read against now (`used`) not to be chosen, and one line that says there is none where there is nothing to list.
pub(in crate::workspace) fn base_lines(names: Vec<String>, used: Option<&str>, picked: Option<&str>) -> Vec<BaseLine> {
    let mut lines = Vec::new();
    if picked.is_some() {
        lines.push(BaseLine { words: tr!("The usual base").to_string(), pick: None, enabled: true });
    }
    for name in names {
        let enabled = used != Some(name.as_str());
        lines.push(BaseLine { words: name.clone(), pick: Some(name), enabled });
    }
    if lines.is_empty() {
        lines.push(BaseLine { words: tr!("No other branch to compare with").to_string(), pick: None, enabled: false });
    }
    lines
}

/// How long ago a commit was written, as `now` (the moment of the plan) sees it, in the one form the window has for a length of time; none where it has no time (0: an older
/// server did not say).
fn age_of(time: i64, now: i64) -> Option<String> {
    (time > 0).then(|| crate::elapsed::span(now.saturating_sub(time)))
}

/// What the commit came to: how many files, and how many lines where git counted them all.
fn foot_of(changes: &Changes) -> Foot {
    foot_of_files(&changes.files, changes.more, changes.merge)
}

/// What a list of changed files came to, with `more` files past the ones that are listed: how many, and how many lines where git counted them all (the page of a comparison says
/// the same as the page of a commit does).
pub(in crate::workspace) fn foot_of_files(files: &[gitops::Changed], more: usize, merge: bool) -> Foot {
    let listed = files.len();
    let counted: Vec<&Count> = files.iter().filter_map(|file| file.count.as_ref()).collect();
    let whole = more == 0 && counted.len() == listed && counted.iter().all(|count| !count.binary);
    let lines = (whole && listed > 0).then(|| counted.iter().fold((0, 0), |(added, removed), count| (added + count.added, removed + count.removed)));
    Foot { files: listed + more, lines, merge }
}

/// The page for a commit that was picked: the head is what the graph said of it, the rest comes from git when it has said. `most` is the number of files the page lists (none for
/// the panel, which lists what the answer holds, and `MOST_IN_CARD` for the card); `words` says in a sentence why git could not answer.
pub(in crate::workspace) fn page(asked: &Asked, words: impl Fn(&gitops::Error) -> String, now: i64, most: Option<usize>) -> Page {
    let (oid, short, subject) = (asked.oid.to_string(), asked.short.to_string(), asked.subject.to_string());
    match asked.got {
        None => Page { oid, short, subject, who: None, age: None, body: Body::Reading, foot: None },
        Some(Err(error)) => Page { oid, short, subject, who: None, age: None, body: Body::Said(words(error)), foot: None },
        Some(Ok(changes)) => {
            let shown = most.unwrap_or(usize::MAX).min(changes.files.len());
            let left = changes.files.len() - shown + changes.more;
            let rows: Vec<File> = changes.files.iter().take(shown).map(|file| File { path: file.path.clone(), kind: file.kind, from: file.from.clone(), count: file.count }).collect();
            let who = Some(changes.commit.author.trim().to_string()).filter(|who| !who.is_empty());
            let age = age_of(changes.commit.time, now);
            if rows.is_empty() {
                return Page { oid, short, subject, who, age, body: Body::Said(tr!("It changed no file.").to_string()), foot: None };
            }
            Page { oid, short, subject, who, age, body: Body::Files { rows, left }, foot: Some(foot_of(changes)) }
        }
    }
}

/// How tall the parts of the page are, in points.
fn parts(page: &Page) -> f32 {
    let body = match &page.body {
        Body::Reading | Body::Said(_) => LINE,
        Body::Files { rows, left } => rows.len() as f32 * FILE + if *left > 0 { LINE } else { 0.0 },
    };
    HEAD + META + body + if page.foot.is_some() { LINE } else { 0.0 }
}

/// How tall the page is in the panel, with the gap that the block of the view keeps below its last part (`branch_view::GAP`).
pub(in crate::workspace) fn height(page: &Page) -> f32 {
    parts(page) + GAP
}

/// How tall the card of the popover is for the page: its parts with the room of a card above and below them.
pub(in crate::workspace) fn card_height(page: &Page) -> f32 {
    parts(page) + 2.0 * crate::design::card::PAD
}

#[cfg(test)]
mod tests;
