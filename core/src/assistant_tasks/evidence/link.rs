//! Where a fact can be read, so that a window or a script can go there: a file of the diff at its line, the card of a command in the task's Thread, a page that a service named. A link says where.
//! It holds no text of a file and no output, and it is made from what the look and the Thread said, not from anything that is read again.

use super::*;
use std::collections::BTreeMap;

/// The most rows that one section of the details holds. What is beyond is counted, and the rest is read where it is.
pub const MOST_ROWS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "link", rename_all = "snake_case")]
pub enum Link {
    /// A file of the task's diff, from the root of the Worktree, and the line of the file as it is now where its first change begins (none for a file that has no lines of text).
    Diff { path: String, line: Option<u32> },
    /// The card of a command in the Thread that does the task, by the id of its call.
    Output { thread: String, call: String },
    /// A page that a service named.
    Page { url: String },
}

/// The first line of each file of a patch where something was changed, in the file as it is now.
pub fn first_lines(patch: &Patch) -> BTreeMap<String, u32> {
    blocks::split(&patch.text).iter().filter_map(|block| blocks::first_line(block).map(|line| (block.path.to_string(), line))).collect()
}

impl Link {
    /// The diff of one file, at the line where it first changes when the patch says so.
    pub fn diff(path: &str, lines: &BTreeMap<String, u32>) -> Link {
        Link::Diff { path: path.to_string(), line: lines.get(path).copied() }
    }

    /// Where the output of a check can be read in the Thread: only a command of that Thread has a card there.
    pub fn output_of(check: &Check, thread: &str) -> Option<Link> {
        match &check.seen.source {
            Source::Thread { call } if !thread.is_empty() => Some(Link::Output { thread: thread.to_string(), call: call.clone() }),
            _ => None,
        }
    }

    /// The page that a service gave for a check.
    pub fn page_of(check: &Check) -> Option<Link> {
        check.seen.page.as_ref().map(|url| Link::Page { url: url.clone() })
    }
}

/// A list that is cut to a bound: the rows that are kept, and how many were left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section<T> {
    pub rows: Vec<T>,
    pub more: usize,
}

impl<T> Default for Section<T> {
    fn default() -> Section<T> {
        Section { rows: Vec::new(), more: 0 }
    }
}

impl<T> Section<T> {
    pub fn of(mut all: Vec<T>, most: usize) -> Section<T> {
        let more = all.len().saturating_sub(most);
        all.truncate(most);
        Section { rows: all, more }
    }
}

/// A file of the change, with where its diff is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRow {
    pub change: Change,
    pub link: Link,
}

/// A check, with where its output is and the page that a service gave for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckRow {
    pub check: Check,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Link>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<Link>,
}

/// The files of a look, the largest changes first, each with a link to its diff. A patch that was cut has no line for some of them, and their links go to the file.
pub fn file_rows(changes: &Changes, patch: &Patch) -> Section<FileRow> {
    let lines = first_lines(patch);
    let mut rows: Vec<FileRow> = changes.files.iter().map(|change| FileRow { change: change.clone(), link: Link::diff(&change.path, &lines) }).collect();
    let size = |row: &FileRow| row.change.added.unwrap_or(0) + row.change.removed.unwrap_or(0);
    rows.sort_by(|one, other| size(other).cmp(&size(one)).then_with(|| one.change.path.cmp(&other.change.path)));
    Section::of(rows, MOST_ROWS)
}

/// The checks that count first, then the others, each with its links; those of the Thread `thread` have a card there.
pub fn check_rows(checks: &[Check], thread: &str) -> Section<CheckRow> {
    let rank = |check: &Check| match (&check.currency, check.outcome) {
        (Currency::Current, Outcome::Failed) => 0,
        (Currency::Current, Outcome::Unknown) => 1,
        (Currency::Current, Outcome::NotRun) => 2,
        (Currency::Current, Outcome::Skipped) => 3,
        (Currency::Current, Outcome::Passed) => 4,
        _ => 5,
    };
    let mut rows: Vec<CheckRow> = checks.iter().map(|check| CheckRow { output: Link::output_of(check, thread), page: Link::page_of(check), check: check.clone() }).collect();
    rows.sort_by_key(|row| rank(&row.check));
    Section::of(rows, MOST_ROWS)
}
