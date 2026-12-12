//! What the disk says of where a root of the list of projects really is (`listed`), so that one folder is one line whichever way it was written: through a link, as `/private/var` or `/var`, in
//! another case where the disk reads two cases as one, and so that a folder of a linked Worktree is a place of its project and no project of its own.
//!
//! The list is made where the window draws and answers keys, so the disk is asked as `disk_seen::Seen` asks it: one question for each folder that holds some of the roots, on a thread of the disk's
//! own, waited for a blink (`stuck_disk::among`). The thread tells each answer to the notes below as it gets it, so a folder on a mount that is slow and not gone gives its answer to the next look, and one
//! that has stopped answering leaves the list what it was told before. A root that the disk never answered for is listed as it was written.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// Where a root is, by what the disk says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    /// The folder with its links followed, and with the case it has on the disk.
    pub real: PathBuf,
    /// The root of the project, when the folder lies in a linked Worktree of it.
    pub project: Option<PathBuf>,
}

/// The most places that the notes keep: a list of projects is a few dozen, and when the notes are full they begin again.
const NOTED_MOST: usize = 4096;

/// What the disk said of each root the last time it said anything.
fn noted() -> MutexGuard<'static, HashMap<PathBuf, Place>> {
    static NOTES: OnceLock<Mutex<HashMap<PathBuf, Place>>> = OnceLock::new();
    NOTES.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the disk says of `root`: it runs on the disk's own thread.
fn read(root: &Path) -> Place {
    let real = crate::os_fs::canonical(root).unwrap_or_else(|_| root.to_path_buf());
    let project = match crate::disk::git_project_of(root, None) {
        crate::disk::GitLookup::Found(git) if git.copy.is_some() => Some(git.root),
        _ => None,
    };
    Place { real, project }
}

/// What is known of each of `roots` after the disk was asked about them together: what it said within a blink, or else what it said before, and nothing for a root that it never answered for. A share of
/// Windows is not asked about (`os_fs::is_far`: to ask is to go to the network, with the name of the person) and is known as it is written.
pub(super) fn of(roots: &[PathBuf]) -> HashMap<PathBuf, Place> {
    // A question for each folder that holds some of the roots: a mount that does not answer holds the look at its own roots and at no other's.
    let mut folders: Vec<(Option<&Path>, Vec<PathBuf>)> = Vec::new();
    for root in roots.iter().filter(|root| !crate::os_fs::is_far(root)) {
        let folder = root.parent();
        match folders.iter_mut().find(|(held, _)| *held == folder) {
            Some((_, group)) => group.push(root.clone()),
            None => folders.push((folder, vec![root.clone()])),
        }
    }
    for (_, group) in folders {
        let _ = crate::stuck_disk::among("project_place", &group, |root| {
            let said = read(root);
            let mut noted = noted();
            if noted.len() >= NOTED_MOST {
                noted.clear();
            }
            noted.insert(root.to_path_buf(), said);
        });
    }
    let noted = noted();
    roots.iter().filter_map(|root| noted.get(root).map(|said| (root.clone(), said.clone()))).collect()
}
