//! What the disk says of the paths that the lists of recent paths are made of. A list asks about hundreds of paths when it opens (`recent` looks at up to `DISK_ASKS` of them, and the paths that were put into a pane
//! through the list before are asked too), and each of them may lie on a mount that does not answer, so the window's thread asks none of them: they are asked together, in ONE question on a thread of the disk's own
//! that is waited for a blink (`stuck_disk::among`). That thread tells each answer to the notes below as it gets it, so a share that is slow and not gone gives its answers to the next opening of a list, and one that has
//! stopped answering leaves the lists what they were told before. A path that the disk never answered for is not known to be there, and the list leaves it out.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The most paths that a window's notes keep. A history of paths that is longer is not asked about at once in any case (`DISK_ASKS`), and when the notes are full they begin again.
const NOTED_MOST: usize = 4096;

/// What the disk said of each path that a window asked about, the last time it said anything: whether the path is a folder, and none where it is not there. They belong to the window that asked (`Workspace`
/// holds them), so what a share said to one window is not another's to lean on, and the long history of one window cannot wipe what another has noted of a share that has stopped answering. The thread that asks
/// holds a clone and tells its answers to it as it gets them, however late.
#[derive(Clone, Debug)]
pub struct Notes {
    said: Arc<Mutex<HashMap<PathBuf, Option<bool>>>>,
    most: usize,
}

impl Default for Notes {
    fn default() -> Notes {
        Notes { said: Arc::default(), most: NOTED_MOST }
    }
}

impl Notes {
    fn held(&self) -> MutexGuard<'_, HashMap<PathBuf, Option<bool>>> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that begin again after `most` paths, for a test of what happens when they are full.
    #[cfg(any(test, test_support))]
    pub fn keeping(most: usize) -> Notes {
        Notes { said: Arc::default(), most }
    }
}

/// The paths that a list is made of and are there, by what the disk said.
#[derive(Debug, Default)]
pub struct Seen {
    /// Each path that is there, and whether it is a folder.
    there: HashMap<PathBuf, bool>,
}

impl Seen {
    /// What is known of `paths` after the disk was asked about them together (each once): what it said within a blink, or else what it said before to this window (`notes`), and nothing for a path that it never
    /// answered for. A share or a device of Windows is not asked about (`os_fs::is_far`: to ask is to go to the network, with the name of the person), and so is not known to be there.
    pub fn of(notes: &Notes, mut paths: Vec<PathBuf>) -> Seen {
        let mut once = HashSet::new();
        paths.retain(|path| !crate::os_fs::is_far(path) && once.insert(path.clone()));
        // The question is not waited for beyond a blink, and the thread that asks it goes on: what it gets later is in the notes for the next look.
        let told = notes.clone();
        let _ = crate::stuck_disk::among("recent", &paths, move |path| {
            let said = std::fs::metadata(path).ok().map(|meta| meta.is_dir());
            let mut noted = told.held();
            if noted.len() >= told.most {
                noted.clear();
            }
            noted.insert(path.to_path_buf(), said);
        });
        let noted = notes.held();
        let there = paths
            .into_iter()
            .filter_map(|path| {
                let is_dir = (*noted.get(&path)?)?;
                Some((path, is_dir))
            })
            .collect();
        Seen { there }
    }

    /// `of`, with a question for each folder that holds some of `paths`: a folder on a mount that does not answer holds the look at its own paths (a blink the first time, nothing after it) and at no other's,
    /// where one question for all of them would stand behind the first that does not answer and leave out every path after it. For the projects of a person, which lie in a few folders on a few mounts.
    pub fn by_folder(notes: &Notes, paths: Vec<PathBuf>) -> Seen {
        let mut folders: Vec<(Option<PathBuf>, Vec<PathBuf>)> = Vec::new();
        for path in paths {
            let folder = path.parent().map(Path::to_path_buf);
            match folders.iter_mut().find(|(held, _)| *held == folder) {
                Some((_, group)) => group.push(path),
                None => folders.push((folder, vec![path])),
            }
        }
        let mut there = HashMap::new();
        for (_, group) in folders {
            there.extend(Seen::of(notes, group).there);
        }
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
