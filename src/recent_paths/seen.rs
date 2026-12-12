//! What the disk says of the paths that the lists of recent paths are made of. A list asks about hundreds of paths when it opens (`recent` looks at up to `DISK_ASKS` of them, and the paths that were put into a pane
//! through the list before are asked too), and each of them may lie on a mount that does not answer, so the window's thread asks none of them: they are asked together, in ONE question on a thread of the disk's own
//! that is waited for a blink (`stuck_disk::among`). That thread tells each answer to the notes below as it gets it, so a share that is slow and not gone gives its answers to the next opening of a list, and one that has
//! stopped answering leaves the lists what they were told before. A path that the disk never answered for is not known to be there, and the list leaves it out.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// The most paths that the notes keep. A history of paths that is longer is not asked about at once in any case (`DISK_ASKS`), and when the notes are full they begin again.
const NOTED_MOST: usize = 4096;

/// What the disk said of each path it was asked about, the last time it said anything: whether the path is a folder, and none where it is not there.
fn noted() -> MutexGuard<'static, HashMap<PathBuf, Option<bool>>> {
    static NOTES: OnceLock<Mutex<HashMap<PathBuf, Option<bool>>>> = OnceLock::new();
    NOTES.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// The paths that a list is made of and are there, by what the disk said.
#[derive(Debug, Default)]
pub struct Seen {
    /// Each path that is there, and whether it is a folder.
    there: HashMap<PathBuf, bool>,
}

impl Seen {
    /// What is known of `paths` after the disk was asked about them together (each once): what it said within a blink, or else what it said before, and nothing for a path that it never answered for. A share or a
    /// device of Windows is not asked about (`os_fs::is_far`: to ask is to go to the network, with the name of the person), and so is not known to be there.
    pub fn of(mut paths: Vec<PathBuf>) -> Seen {
        let mut once = HashSet::new();
        paths.retain(|path| !crate::os_fs::is_far(path) && once.insert(path.clone()));
        // The question is not waited for beyond a blink, and the thread that asks it goes on: what it gets later is in the notes for the next look.
        let _ = crate::stuck_disk::among("recent", &paths, |path| {
            let said = std::fs::metadata(path).ok().map(|meta| meta.is_dir());
            let mut noted = noted();
            if noted.len() >= NOTED_MOST {
                noted.clear();
            }
            noted.insert(path.to_path_buf(), said);
        });
        let noted = noted();
        let there = paths
            .into_iter()
            .filter_map(|path| {
                let is_dir = (*noted.get(&path)?)?;
                Some((path, is_dir))
            })
            .collect();
        Seen { there }
    }

    /// Whether the path is there.
    pub fn exists(&self, path: &Path) -> bool {
        self.there.contains_key(path)
    }

    /// Whether the path is there and is a folder.
    pub fn is_dir(&self, path: &Path) -> bool {
        self.there.get(path) == Some(&true)
    }
}
