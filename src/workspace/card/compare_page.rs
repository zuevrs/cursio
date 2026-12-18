//! The page of a comparison of two commits in the Branch view: which commit the change is FROM and which it is TO, how the two stand to each other in history, and a line for
//! each file that differs, under a head that has the way back and the swap of the two. It is a plain value made from what git said (`gitops::Compare`), so the order, the
//! cut, the counts and the heights are tested without a window; `compare_block` draws it where the block of the view stands, in the panel (every file, the list scrolls)
//! and in the popover (a few, and how many more). The rows of its files are those of the page of one commit (`commit_page::File`).

use super::commit_page::{self, Body, File, Foot, FILE, HEAD, LINE, META};
use crate::gitops::{self, Compare, Standing};

/// One of the two commits as the page names it: the hash that git is asked about, and the words the row has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct End {
    pub oid: String,
    pub short: String,
    pub subject: String,
}

impl End {
    /// A commit as git said it.
    fn of(commit: &gitops::Commit) -> End {
        End { oid: commit.oid.clone(), short: commit.short.clone(), subject: commit.subject.clone() }
    }
}

/// The page of a comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Page {
    /// What the change is from: the first of the two, whatever their dates.
    pub from: End,
    /// What the change is to.
    pub to: End,
    /// How the two stand to each other; none until git has said.
    pub standing: Option<Standing>,
    pub body: Body,
    pub foot: Option<Foot>,
}

/// What the page has to go on: the two commits as the graph showed them, in the order they were picked, and what git said once it did.
#[derive(Clone, Debug)]
pub(in crate::workspace) struct Asked<'a> {
    pub from: End,
    pub to: End,
    pub got: Option<&'a Result<Compare, gitops::Error>>,
}

/// The sentence that says how the two stand to each other, in the order of the two rows (the first commit is the one the change is from).
pub(in crate::workspace) fn standing_words(standing: &Standing) -> &'static str {
    match standing {
        Standing::Same => tr!("These are the same commit."),
        Standing::After => tr!("The second commit builds on the first."),
        Standing::Before => tr!("The first commit builds on the second."),
        Standing::Parted { base: Some(_) } => tr!("The two commits have gone separate ways."),
        Standing::Parted { base: None } => tr!("The two commits share no history."),
    }
}

/// The page for two commits that were picked: the two rows are what the graph said of them (git's own words once it has answered: a commit that the graph does not show has
/// its short hash and nothing else until then), the rest comes from git when it has said. `most` is the number of files the page lists (none for the panel, which lists what
/// the answer holds, and `commit_page::MOST_IN_CARD` for the card); `words` says in a sentence why git could not answer.
pub(in crate::workspace) fn page(asked: &Asked, words: impl Fn(&gitops::Error) -> String, most: Option<usize>) -> Page {
    let (from, to) = (asked.from.clone(), asked.to.clone());
    match asked.got {
        None => Page { from, to, standing: None, body: Body::Reading, foot: None },
        Some(Err(error)) => Page { from, to, standing: None, body: Body::Said(words(error)), foot: None },
        Some(Ok(compare)) => {
            let (from, to) = (End::of(&compare.from), End::of(&compare.to));
            let standing = Some(compare.standing.clone());
            let shown = most.unwrap_or(usize::MAX).min(compare.files.len());
            let left = compare.files.len() - shown + compare.more;
            let rows: Vec<File> = compare.files.iter().take(shown).map(|file| File { path: file.path.clone(), kind: file.kind, from: file.from.clone(), count: file.count }).collect();
            if rows.is_empty() {
                return Page { from, to, standing, body: Body::Said(tr!("No file differs between them.").to_string()), foot: None };
            }
            let foot = commit_page::foot_of_files(&compare.files, compare.more, false);
            Page { from, to, standing, body: Body::Files { rows, left }, foot: Some(foot) }
        }
    }
}

/// How tall the parts of the page are, in points: the head, the two rows of the commits, the line of how they stand, the files and the foot.
fn parts(page: &Page) -> f32 {
    let body = match &page.body {
        Body::Reading | Body::Said(_) => LINE,
        Body::Files { rows, left } => rows.len() as f32 * FILE + if *left > 0 { LINE } else { 0.0 },
    };
    HEAD + 2.0 * META + LINE + body + if page.foot.is_some() { LINE } else { 0.0 }
}

/// How tall the page is in the panel, with the gap that the block of the view keeps below its last part (`branch_view::GAP`).
pub(in crate::workspace) fn height(page: &Page) -> f32 {
    parts(page) + super::branch_view::GAP
}

/// How tall the card of the popover is for the page: its parts with the room of a card above and below them.
pub(in crate::workspace) fn card_height(page: &Page) -> f32 {
    parts(page) + 2.0 * crate::design::card::PAD
}

#[cfg(test)]
mod tests;
