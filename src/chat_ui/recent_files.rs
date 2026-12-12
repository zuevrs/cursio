//! The files that stand first in the `@` list: the ones that are open in the window, and then the ones that the Thread worked on last (what its calls read or changed and what the person's messages carried along).
//!
//! What the Thread named is read from its rows (`named_in`, text only), and which of those are files that are there is asked of the disk (`those_there`). The window asks it on a thread of its own and waits a
//! blink (`ChatView::recent_files`, `stuck_disk`): the list is made at every key typed after an `@`, and a folder on a mount that does not answer must not hold the thread that draws.

use super::cards::is_a_file_here;
use super::govern::begins_at_a_disk;
use crate::chat::folder_forms::Forms;
use crate::chat::{Detail, Item};
use std::path::{Path, PathBuf};

/// How many rows from the end of the Thread are looked through. The files of a Thread that has gone on for days are those of its last hours, and the key typed after an `@` does not walk
/// twenty thousand rows.
const ROWS_LOOKED_AT: usize = 600;

/// How many files are kept: a few screens of the list, no more.
const MOST_FILES: usize = 24;

/// How many names are taken from the rows to be asked of the disk: more than the files that are kept, since some of what a call named is gone by now.
const MOST_NAMED: usize = MOST_FILES * 8;

/// A path that a call or a message named, as a path from the folder where the agent works (the form of the paths of the project's list of files, with `/` between the names), or none where it is not
/// below that folder: a path that climbs out of it, begins at a disk or at home is no file of the project's. The folder is said by every text that names it (`Forms`): the one the window has, and the
/// one with every link resolved that an agent which asks the system where it is writes, so a file that is named through either is in the folder.
fn from_the_folder(named: &str, forms: &Forms) -> Option<String> {
    let named = named.trim();
    if named.is_empty() {
        return None;
    }
    let rest = forms.under(named);
    let rest = rest.strip_prefix("./").unwrap_or(rest);
    if rest.is_empty() || begins_at_a_disk(rest) || rest.starts_with('~') || rest.split(crate::os_paths::separators()).any(|part| part == "..") {
        return None;
    }
    Some(crate::os_paths::with_slashes(rest).into_owned())
}

/// The files that the Thread's calls named and those that came along with a message of the person's, the latest first and each once, as paths from the folder that `forms` name: nothing is asked of the disk,
/// so some of them may be gone (`those_there`).
pub(super) fn named_in(items: &[Item], forms: &Forms) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    'rows: for item in items.iter().rev().take(ROWS_LOOKED_AT) {
        let named: Vec<&str> = match item {
            Item::Tool(tool) => tool
                .details
                .iter()
                .rev()
                .filter_map(|detail| match detail {
                    Detail::File(path) => Some(path.as_str()),
                    _ => None,
                })
                .collect(),
            Item::User { files, .. } => files.iter().rev().map(String::as_str).collect(),
            _ => continue,
        };
        for path in named {
            let Some(path) = from_the_folder(path, forms) else { continue };
            if !found.contains(&path) {
                found.push(path);
                if found.len() >= MOST_NAMED {
                    break 'rows;
                }
            }
        }
    }
    found
}

/// The files that the window has open, as paths from the folder that `forms` name, each once and in the order given: a file that is not below that folder is left out. Nothing is asked of the disk, so
/// some of them may be gone (`those_there`).
pub(super) fn open_in(open: &[PathBuf], forms: &Forms) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for path in open {
        let Some(path) = path.to_str().and_then(|path| from_the_folder(path, forms)) else { continue };
        if !found.contains(&path) {
            found.push(path);
        }
    }
    found
}

/// What stands before the files that the Thread named in `named`: the files that are open in the window first, then those, each once.
pub(super) fn open_then(mut open: Vec<String>, named: Vec<String>) -> Vec<String> {
    for path in named {
        if !open.contains(&path) {
            open.push(path);
        }
    }
    open
}

/// The first of `named`, paths from `root`, that are files that are there: the last ones that the Thread worked on, no more than a few screens of them. This is what asks the disk.
pub(super) fn those_there(named: Vec<String>, root: &Path) -> Vec<String> {
    named.into_iter().filter(|path| is_a_file_here(path, Some(root))).take(MOST_FILES).collect()
}

/// `those_there`, asked of the disk once for all of the names, on a thread of its own and waited for a blink (`stuck_disk`), as the `@` list is made at every key: none where the folder did not answer, and none
/// at once while an earlier look at it has not come back.
pub(super) fn those_there_soon(named: Vec<String>, root: &Path) -> Vec<String> {
    let asked = root.to_path_buf();
    crate::stuck_disk::looked("recent", root, move || those_there(named, &asked)).unwrap_or_default()
}

/// The files that the Thread worked on last, the latest first and each once, as paths from `root`: the files that its calls named (what a call read or changed is told by its card)
/// and those that came along with a message of the person's. A file that is not in the folder, or is not there any more, is left out. The disk is asked here on the thread that asks, and the folder's
/// forms are read from the disk with it: a test's way, where the window's own is `ChatView::recent_files`.
#[cfg(test)]
pub(super) fn recent_files(items: &[Item], root: &Path) -> Vec<String> {
    those_there(named_in(items, &Forms::of_disk("", &[root])), root)
}

impl super::ChatView {
    /// The window tells the Thread which files are open in it (at each change of what its panes show, `Workspace::follow_open_files`): the `@` list names them before the files that the Thread worked on.
    pub(crate) fn set_open_files(&mut self, files: Vec<PathBuf>) {
        if self.open_files != files {
            self.open_files = files;
        }
    }

    /// The files that the window last said were open, for a test to read.
    pub(crate) fn open_files(&self) -> &[PathBuf] {
        &self.open_files
    }

    /// The files that stand first in the `@` list: the files that are open in the window, and after them the ones that the Thread worked on last. What its rows named is read from them, cut by the texts that name
    /// the Thread's folder (`folder_forms`), and which are there is asked of the disk once for all of them, on a thread of its own and waited for a blink (`stuck_disk`), at each key typed after the `@`. A folder
    /// that does not answer offers no file of its own for now.
    pub(super) fn recent_files(&self, root: &Path, cx: &gpui_kit::App) -> Vec<String> {
        let open = open_in(&self.open_files, &self.folder_forms);
        let named = self.terminal.read(cx).chat().map(|log| named_in(&log.items, &self.folder_forms)).unwrap_or_default();
        let named = open_then(open, named);
        if named.is_empty() {
            return Vec::new();
        }
        those_there_soon(named, root)
    }
}
