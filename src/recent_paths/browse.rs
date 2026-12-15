//! Browsing for `Insert recent path...`, as the path browser of Rex Beta's Insert Path has it: what is typed in the list's field is a place to look in when it begins as a path (`/`,
//! `~`, and on a PC a drive), and the list shows what is in the folder it names, those that begin with the name typed after the last separator, folders first.
//!
//! One look is one read of one folder, and it is bounded: at most `MOST_NAMES` names are read and at most `MOST_ROWS` are listed, so a folder of a hundred thousand files is narrowed by
//! typing more of a name and not waited for. A name that holds a control character, or is not text, is left out: it could not be typed into a field (`recent_paths::take` leaves such a path out
//! of the recent ones for the same reason). A hidden name (one that begins with a dot) is listed only when the name typed begins with a dot too.
//!
//! What goes wrong is told in three ways, as Rex says it: nothing in the folder has the name typed (or the folder is not there), the person may not look in the folder, or the folder could
//! not be read at all.

use std::io;
use std::path::{Path, PathBuf};

/// The most rows that one look lists.
pub const MOST_ROWS: usize = 200;

/// The most names that one look reads from a folder: past them the rest are not looked at.
const MOST_NAMES: usize = 20_000;

/// A name in a folder, and whether it is a folder (a link to a folder is one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Child {
    pub name: String,
    pub is_dir: bool,
}

/// Why a look has no rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Nothing is called this: the name typed after the last separator, when the folder is there and none of its names begins so, or the last folder of the way, when it is not there.
    Nothing { named: String },
    /// The system does not let the person look in the folder.
    Denied,
    /// The folder could not be read, for another reason.
    Failed,
}

/// What one look found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// What was typed up to and including its last separator, as it was typed (`~/work/`): what a row of the look is spelled from.
    pub keep: String,
    /// The folder that `keep` names, with `~` taken for the home folder.
    pub folder: PathBuf,
    /// What was typed after the last separator, which the names are narrowed by.
    pub leaf: String,
    /// The names that begin with `leaf`, folders first and then each kind by name, or why there are none.
    pub rows: Result<Vec<Child>, Trouble>,
}

impl Look {
    /// What is typed to name `child` as the person spelled the way to it: the part kept, the name, and a separator after a folder, so that a Tab on it goes in.
    pub fn spelled(&self, child: &Child) -> String {
        let separator = if self.keep.contains('\\') && !self.keep.contains('/') { '\\' } else { '/' };
        let end = if child.is_dir { separator.to_string() } else { String::new() };
        format!("{}{}{end}", self.keep, child.name)
    }

    /// Whether the text names the folder itself (it ends with a separator): the folder is then a row of its own, to insert it.
    pub fn names_the_folder(&self) -> bool {
        self.leaf.is_empty()
    }
}

/// Whether what is typed begins as a path: `/`, `~` alone or with a separator after it, and on a PC a drive (`C:\`, `C:/`).
fn is_path_as(windows: bool, typed: &str) -> bool {
    let separator = |letter: char| letter == '/' || (windows && letter == '\\');
    let mut letters = typed.chars();
    match letters.next() {
        Some('/') => true,
        Some('~') => letters.next().is_none_or(separator),
        Some(drive) if windows && drive.is_ascii_alphabetic() => letters.next() == Some(':') && letters.next().is_some_and(separator),
        _ => false,
    }
}

/// What is typed cut at its last separator: the part up to and including it, and the name after it. `~` alone is the home folder's way, `~/`.
fn split(windows: bool, typed: &str) -> (String, String) {
    match typed.rfind(|letter: char| letter == '/' || (windows && letter == '\\')) {
        // A separator is one byte, so the cut is on a boundary.
        Some(at) => (typed[..=at].to_string(), typed[at + 1..].to_string()),
        None => (format!("{typed}/"), String::new()),
    }
}

/// The folder that the typed way names, `~` being the home folder (none while the home folder is not known).
fn folder_of(keep: &str, home: Option<&Path>) -> Option<PathBuf> {
    match keep.strip_prefix('~') {
        // What follows the `~` begins with its separator.
        Some(rest) => Some(match rest.get(1..).filter(|below| !below.is_empty()) {
            Some(below) => home?.join(below),
            None => home?.to_path_buf(),
        }),
        None => Some(PathBuf::from(keep)),
    }
}

/// The last folder of a typed way, for what is said when it is not there: `~/wrk/` is `wrk`.
fn last_folder(windows: bool, keep: &str) -> String {
    let trimmed = keep.trim_end_matches(|letter: char| letter == '/' || (windows && letter == '\\'));
    let at = trimmed.rfind(|letter: char| letter == '/' || (windows && letter == '\\')).map_or(0, |at| at + 1);
    let name = &trimmed[at..];
    if name.is_empty() { keep.to_string() } else { name.to_string() }
}

/// The names that begin with `leaf` (without regard to case: a Mac's disk does not tell `Work` from `work`, and it keeps `й` as it was written, one character or `и` and a breve, which the
/// keyboard does not tell either: both sides go through `fold::lower`), folders first and each kind by name, at most `MOST_ROWS`.
fn narrowed(all: Vec<Child>, leaf: &str) -> Vec<Child> {
    let wanted = crate::fold::lower(leaf);
    let shows_hidden = leaf.starts_with('.');
    let mut kept: Vec<(String, Child)> = all
        .into_iter()
        .filter(|child| !child.name.chars().any(char::is_control) && (shows_hidden || !child.name.starts_with('.')))
        .filter_map(|child| {
            let folded = crate::fold::lower(&child.name);
            folded.starts_with(&wanted).then_some((folded, child))
        })
        .collect();
    kept.sort_by(|(a_folded, a), (b_folded, b)| b.is_dir.cmp(&a.is_dir).then_with(|| a_folded.cmp(b_folded)).then_with(|| a.name.cmp(&b.name)));
    kept.into_iter().map(|(_, child)| child).take(MOST_ROWS).collect()
}

/// What is typed, read as a path before the disk is asked: the part kept, the folder it names and the name typed last. It owns all that a read needs, so it can be sent to another thread: the
/// window's own thread never reads a folder (a mount that does not answer would hold it), the plan is made there and the look is made where it is sent (`recent_paths::browse::Plan::look`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    windows: bool,
    keep: String,
    folder: PathBuf,
    leaf: String,
    /// The list is of places to go to: the files of a folder are left out of its look.
    folders_only: bool,
}

/// A plan for what is typed, spelled as `windows` spells a path; none when it is no path, or begins with `~` while the home folder is not known. The disk is not asked.
pub fn plan_with(windows: bool, typed: &str, home: Option<&Path>) -> Option<Plan> {
    if !is_path_as(windows, typed) {
        return None;
    }
    let (keep, leaf) = split(windows, typed);
    // Without the separator at its end, so that the path of a row is the same whichever way it was typed.
    let folder: PathBuf = folder_of(&keep, home)?.components().collect();
    Some(Plan { windows, keep, folder, leaf, folders_only: false })
}

/// A plan for what is typed, spelled as this computer spells a path.
pub fn plan(typed: &str, home: Option<&Path>) -> Option<Plan> {
    plan_with(cfg!(windows), typed, home)
}

impl Plan {
    /// The plan for a list of places to go to (`Go to folder in new tab...`): the look leaves the files out, so a name that only a file has is nothing named so.
    pub fn folders_only(mut self) -> Plan {
        self.folders_only = true;
        self
    }

    /// The look at what the plan was made for, reading the folder with `read` (the disk, or a test's own answer).
    pub fn look_with(self, read: &dyn Fn(&Path) -> io::Result<Vec<Child>>) -> Look {
        let Plan { windows, keep, folder, leaf, folders_only } = self;
        let rows = match read(&folder) {
            Ok(all) => {
                let all = if folders_only { all.into_iter().filter(|child| child.is_dir).collect() } else { all };
                let rows = narrowed(all, &leaf);
                if rows.is_empty() && !leaf.is_empty() { Err(Trouble::Nothing { named: leaf.clone() }) } else { Ok(rows) }
            }
            Err(error) => Err(match error.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => Trouble::Nothing { named: last_folder(windows, &keep) },
                io::ErrorKind::PermissionDenied => Trouble::Denied,
                _ => Trouble::Failed,
            }),
        };
        Look { keep, folder, leaf, rows }
    }

    /// The look at what the plan was made for, on the disk. It may stand still on a folder that does not answer, so it is made off the window's thread (`read_later::off_the_window`).
    pub fn look(self) -> Look {
        self.look_with(&read_folder)
    }
}

/// A look at what is typed, reading the folder with `read` at once (the tests' way: the window plans on its own thread and reads on another); none when it is no path, or begins with `~` while the
/// home folder is not known.
#[cfg(test)]
pub fn look_with(windows: bool, typed: &str, home: Option<&Path>, read: &dyn Fn(&Path) -> io::Result<Vec<Child>>) -> Option<Look> {
    plan_with(windows, typed, home).map(|plan| plan.look_with(read))
}

/// The names in a folder, as one look reads them. A share or a device of Windows is not asked about (`os_fs::is_far`: to ask is to go to the network, with the name of the person).
fn read_folder(folder: &Path) -> io::Result<Vec<Child>> {
    if crate::os_fs::is_far(folder) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder)?.take(MOST_NAMES) {
        let Ok(entry) = entry else { continue };
        // A name that is not text cannot be typed, and a lossy one would name something else.
        let Ok(name) = entry.file_name().into_string() else { continue };
        let is_dir = match entry.file_type() {
            Ok(kind) if kind.is_dir() => true,
            Ok(kind) if kind.is_symlink() => std::fs::metadata(entry.path()).is_ok_and(|facts| facts.is_dir()),
            _ => false,
        };
        names.push(Child { name, is_dir });
    }
    Ok(names)
}
