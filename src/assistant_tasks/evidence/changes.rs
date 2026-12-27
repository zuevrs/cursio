//! The files that a task changed, as git's own lists say them (`gitops::look`): what each is (renamed or not, text or binary, a link, a submodule), how many lines it gained and lost, and whether the
//! change is committed yet. Nothing is read from a file here: the names, the modes and the counts are what git said, and a list that was cut is a list that says so. A file that git lists only because
//! its time is not the one that the index holds is no change when the whole patch has no header for it (git is asked not to write the index, so it cannot mend the time and say).

use super::*;
use crate::gitops::Kind;
use crate::gitops::look::Looked;
use std::collections::{BTreeMap, BTreeSet};

/// The most files that one look names. A Worktree with more is read as far as this, and the result says that it is a part.
pub const MOST_FILES: usize = 3000;

/// What a file is, as far as git said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Text,
    /// Git says it is not text, so it has no lines to count or to show.
    Binary,
    /// A symbolic link: it is a name that points somewhere, and what it points at is not read.
    Link,
    /// A folder of another repository: only the commit it stands on is said, and nothing of it is entered.
    Submodule,
    /// Git has not looked at what it holds (it does not know the file yet).
    Unread,
}

/// Whether a change is in a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Held {
    /// Every difference is in the commits that were made since the Worktree was.
    Committed,
    /// The difference is in the folder (staged or not), and no commit holds it.
    Uncommitted,
    /// A commit holds some of it, and there is more in the folder.
    Both,
    /// Git does not know the file yet.
    Untracked,
    /// The lists that tell were cut, or were not read: it cannot be said.
    Unknown,
}

/// One file of the change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// From the root of the Worktree, with `/` between the names.
    pub path: String,
    /// Where a renamed or copied file came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    pub kind: Kind,
    pub form: Form,
    /// Lines put in and taken out; none for a file that is not text, and for one that git did not count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<usize>,
    pub held: Held,
}

/// The change added up.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    pub binary: usize,
    pub renamed: usize,
    pub deleted: usize,
    /// Files with something that no commit holds (it includes the ones that git does not know yet).
    pub uncommitted: usize,
    pub untracked: usize,
    /// Entries of git's lists that name no file of the Worktree (a path that goes out of it, or an absolute one): they are left out and counted.
    pub odd: usize,
}

/// The files of a task, by path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    pub files: Vec<Change>,
    pub totals: Totals,
    /// Some of what the Worktree holds is not in `files`: a list was cut at its bound or the time ran out. The totals are then least counts.
    pub partly: bool,
}

impl Changes {
    /// The change at `path`, where there is one.
    #[cfg(test)]
    pub fn at(&self, path: &str) -> Option<&Change> {
        self.files.binary_search_by(|change| change.path.as_str().cmp(path)).ok().map(|at| &self.files[at])
    }
}

/// An entry of `git diff --raw -z`: how a file differs, its modes before and after, and its name (and the one it had, for a rename or a copy).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub kind: Kind,
    pub path: String,
    pub was: Option<String>,
    pub old_mode: u32,
    pub mode: u32,
    /// Git named no content for the file as it is now: its time is not the one that the index holds, and the index is not mended from here (a look writes nothing), so git does not say whether the file
    /// still holds what it did. The patch has a header for each file whose content differs, and says.
    pub unhashed: bool,
}

/// What a list said.
#[derive(Debug, Default)]
pub(super) struct Listed {
    pub entries: Vec<Entry>,
    /// The list ended where a record was not whole (it was cut): that record is left out.
    pub partly: bool,
    /// Records that name no file of the Worktree.
    pub odd: usize,
}

/// Whether `path` names a file inside a Worktree: it is relative, goes up no folder, and is not the name of a drive.
pub(super) fn within(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') || path.contains('\0') {
        return false;
    }
    let drive = path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
    !drive && path.split(['/', '\\']).all(|part| part != ".." && part != "." && !part.is_empty())
}

fn word(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn kind_of(letter: char) -> Kind {
    match letter {
        'A' => Kind::Added,
        'D' => Kind::Deleted,
        'R' => Kind::Renamed,
        'C' => Kind::Copied,
        'T' => Kind::TypeChanged,
        // `M`, a file in conflict (`U`) and what git may say later: the file differs.
        _ => Kind::Modified,
    }
}

/// Reads `git diff --raw -z`: a record is `:OLDMODE NEWMODE OLDHASH NEWHASH STATUS`, a NUL, the path and a NUL, and for a rename or a copy another path and another NUL. A record that is not whole at
/// the end (the list was cut) is left out and said.
pub(super) fn parse_raw(bytes: &[u8]) -> Listed {
    let mut listed = Listed::default();
    let mut tokens: Vec<&[u8]> = bytes.split(|byte| *byte == 0).collect();
    // Every token ends with a NUL: what is after the last one is empty, or the front of a token that was cut.
    if tokens.pop().is_some_and(|last| !last.is_empty()) {
        listed.partly = true;
    }
    let mut at = 0;
    while at < tokens.len() {
        let head = word(tokens[at]);
        let fields: Vec<&str> = match head.strip_prefix(':') {
            Some(rest) => rest.split(' ').collect(),
            None => {
                listed.partly = true;
                break;
            }
        };
        if fields.len() < 5 {
            listed.partly = true;
            break;
        }
        let letter = fields[4].chars().next().unwrap_or('M');
        let names = if matches!(letter, 'R' | 'C') { 2 } else { 1 };
        if at + 1 + names > tokens.len() {
            listed.partly = true;
            break;
        }
        // Lossy conversion can merge distinct names and direct a later read
        // to an unrelated file. Preserve the gap instead.
        if tokens[at + 1..=at + names].iter().any(|name| std::str::from_utf8(name).is_err()) {
            listed.odd += 1;
            at += names + 1;
            continue;
        }
        let first = word(tokens[at + 1]);
        let second = (names == 2).then(|| word(tokens[at + 2]));
        at += 1 + names;
        let (path, was) = match second {
            Some(now) => (now, Some(first)),
            None => (first, None),
        };
        if !within(&path) || was.as_deref().is_some_and(|was| !within(was)) {
            listed.odd += 1;
            continue;
        }
        let mode = |text: &str| u32::from_str_radix(text, 8).unwrap_or(0);
        let unhashed = !fields[3].is_empty() && fields[3].bytes().all(|byte| byte == b'0');
        listed.entries.push(Entry { kind: kind_of(letter), path, was, old_mode: mode(fields[0]), mode: mode(fields[1]), unhashed });
    }
    listed
}

/// What the modes of a file say it is: a folder of another repository, a link, or (where they say nothing of it) text.
fn form_of(entry: &Entry) -> Form {
    const LINK: u32 = 0o120000;
    const SUBMODULE: u32 = 0o160000;
    if entry.mode == SUBMODULE || entry.old_mode == SUBMODULE {
        Form::Submodule
    } else if entry.mode == LINK || entry.old_mode == LINK {
        Form::Link
    } else {
        Form::Text
    }
}

/// The names that git does not know yet, from `git ls-files --others -z`: only the ones that name a file of the Worktree.
fn fresh_names(bytes: &[u8]) -> (Vec<String>, usize) {
    let mut odd = 0;
    let mut names = Vec::new();
    for token in bytes.split(|byte| *byte == 0).filter(|token| !token.is_empty()) {
        if let Ok(name) = std::str::from_utf8(token) && within(name) {
            names.push(name.to_owned());
        } else {
            odd += 1;
        }
    }
    (names, odd)
}

/// The files that the patch has a header for, where all of it was read and every header could be told: a file whose content differs has one, so a file that has none holds what it did. None where the
/// patch was cut, was not read, or has a header that names no file that can be told.
fn patch_files(looked: &Looked) -> Option<BTreeSet<String>> {
    if !looked.patch.read || looked.patch.cut || looked.ran_out {
        return None;
    }
    let text = String::from_utf8_lossy(&looked.patch.bytes);
    let headers = text.lines().filter(|line| line.starts_with("diff --git ")).count();
    let text = blocks::headers(&text);
    let parts = blocks::split(&text);
    (parts.len() == headers).then(|| parts.iter().map(|part| part.path.to_string()).collect())
}

/// Whether git listed a file for nothing but its time: it named no content for it, the modes are the same, and the whole patch has no header for it. A name that git writes in quotes, a file in
/// conflict (it has no mode) and every file where the patch is not whole stay as changes.
fn only_touched(entry: &Entry, patched: Option<&BTreeSet<String>>) -> bool {
    entry.unhashed
        && entry.kind == Kind::Modified
        && entry.old_mode != 0
        && entry.old_mode == entry.mode
        && patched.is_some_and(|files| !files.contains(&entry.path))
        && !entry.path.chars().any(|one| one.is_control() || one == '"' || one == '\\')
}

/// The files that differ from HEAD, less those that only have another time. The patch is against the commit that the Worktree was made from and not against HEAD, so a file that the commits
/// changed is not judged by it, and where the list of those was not read whole nothing is.
fn uncommitted_entries(looked: &Looked, patched: Option<&BTreeSet<String>>, committed: &BTreeSet<String>) -> Vec<Entry> {
    let judged = looked.committed.read && !looked.committed.cut;
    parse_raw(&looked.uncommitted.bytes).entries.into_iter().filter(|entry| !(judged && !committed.contains(&entry.path) && only_touched(entry, patched))).collect()
}

/// The files of a look, in the order of their paths.
pub(super) fn read(looked: &Looked) -> Changes {
    let against = parse_raw(&looked.against.bytes);
    let counts = crate::diff::parse_numstat(&looked.counts.bytes);
    let sides_known = looked.uncommitted.read && !looked.uncommitted.cut && looked.committed.read && !looked.committed.cut;
    let committed: BTreeSet<String> = parse_raw(&looked.committed.bytes).entries.into_iter().map(|entry| entry.path).collect();
    let patched = patch_files(looked);
    let uncommitted: BTreeSet<String> = uncommitted_entries(looked, patched.as_ref(), &committed).into_iter().map(|entry| entry.path).collect();
    let (fresh, fresh_odd) = fresh_names(&looked.fresh.bytes);

    let mut files: BTreeMap<String, Change> = BTreeMap::new();
    for entry in against.entries.iter().filter(|entry| !only_touched(entry, patched.as_ref())) {
        let count = counts.get(&entry.path).copied();
        let mut form = form_of(entry);
        if form == Form::Text && count.is_some_and(|count| count.binary) {
            form = Form::Binary;
        }
        let lines = count.filter(|count| !count.binary && form == Form::Text);
        let held = if !sides_known {
            Held::Unknown
        } else {
            match (committed.contains(&entry.path), uncommitted.contains(&entry.path)) {
                (true, false) => Held::Committed,
                (false, true) => Held::Uncommitted,
                (true, true) => Held::Both,
                // The lists were read at different moments and the folder changed between them: nothing can be said of this one.
                (false, false) => Held::Unknown,
            }
        };
        files.insert(
            entry.path.clone(),
            Change {
                path: entry.path.clone(),
                was: entry.was.clone(),
                kind: entry.kind,
                form,
                added: lines.map(|count| count.added),
                removed: lines.map(|count| count.removed),
                held,
            },
        );
    }
    for name in &fresh {
        files.entry(name.clone()).or_insert_with(|| Change {
            path: name.clone(),
            was: None,
            kind: Kind::Added,
            form: Form::Unread,
            added: None,
            removed: None,
            held: Held::Untracked,
        });
    }

    // A name present only in numstat can be a real edit that disappeared
    // before the patch was read. Never seal that mixed observation.
    let inconsistent = counts.keys().any(|name| files.get(name).is_none_or(|file| file.held == Held::Untracked))
        || files.values().any(|file| file.held == Held::Unknown || file.held != Held::Untracked && !counts.contains_key(&file.path));
    let more = files.len().saturating_sub(MOST_FILES);
    let files: Vec<Change> = files.into_values().take(MOST_FILES).collect();
    let mut totals = Totals { files: files.len(), odd: against.odd + fresh_odd, ..Totals::default() };
    for change in &files {
        totals.added += change.added.unwrap_or(0);
        totals.removed += change.removed.unwrap_or(0);
        totals.binary += usize::from(change.form == Form::Binary);
        totals.renamed += usize::from(change.kind == Kind::Renamed);
        totals.deleted += usize::from(change.kind == Kind::Deleted);
        totals.uncommitted += usize::from(matches!(change.held, Held::Uncommitted | Held::Both | Held::Untracked));
        totals.untracked += usize::from(change.held == Held::Untracked);
    }
    let partly = inconsistent || more > 0
        || totals.odd > 0
        || !looked.against.read
        || against.partly
        || looked.against.cut
        || !looked.counts.read
        || looked.counts.cut
        || !looked.fresh.read
        || looked.fresh.cut
        || !sides_known
        || looked.ran_out;
    Changes { files, totals, partly }
}

/// How much of a Worktree differs from the commit it stands on, as the lists of a look say it.
pub(super) fn dirty_of(looked: &Looked) -> Dirty {
    let committed: BTreeSet<String> = parse_raw(&looked.committed.bytes).entries.into_iter().map(|entry| entry.path).collect();
    let edited = uncommitted_entries(looked, patch_files(looked).as_ref(), &committed).len();
    let fresh = fresh_names(&looked.fresh.bytes).0.len();
    let partly = !looked.uncommitted.read || looked.uncommitted.cut || !looked.fresh.read || looked.fresh.cut || looked.ran_out;
    Dirty { edited, fresh, partly }
}
