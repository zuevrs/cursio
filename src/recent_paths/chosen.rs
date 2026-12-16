//! The paths that a person put into a pane through `Insert recent path...`, newest first, kept in a file of Cursio's own so that they come back after a restart and are the same in every window:
//! these are the rows that the list shows first with a clock, and the only ones that its Command-Delete takes away (the rest of the list is read from the panes and the runs, and is not a thing
//! to forget, it would be found again).
//!
//! The file is read each time it is asked for and written whole each time a path is chosen or forgotten, so that a second window is never behind the first. It keeps paths and nothing else (no
//! command, no text from a pane), owner-only. A file that is not what is expected, or a path in it that is not whole or has a control character, is read as nothing: it is never an error to a person.
//! Under test the list lives in memory, so a test never writes the person's file.

use crate::atomic_file;
use crate::os_fs::same_place;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file, in the data folder.
pub const FILE: &str = "inserted-paths.json";

/// The most paths kept: the oldest go first.
pub const MOST: usize = 50;

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    paths: Vec<PathBuf>,
}

enum Place {
    File(PathBuf),
    Memory(Mutex<Vec<PathBuf>>),
}

/// The list of chosen paths and where it is kept.
pub struct Chosen {
    place: Place,
}

impl Chosen {
    /// The person's own list: the file in the data folder, and in memory under test.
    pub fn own() -> Chosen {
        if cfg!(test) { Chosen::in_memory() } else { Chosen::in_file(crate::config::data_dir().join(FILE)) }
    }

    pub fn in_memory() -> Chosen {
        Chosen { place: Place::Memory(Mutex::new(Vec::new())) }
    }

    pub fn in_file(file: PathBuf) -> Chosen {
        Chosen { place: Place::File(file) }
    }

    /// The paths, newest first.
    pub fn listed(&self) -> Vec<PathBuf> {
        match &self.place {
            Place::Memory(paths) => paths.lock().map(|paths| paths.clone()).unwrap_or_default(),
            Place::File(file) => read(file),
        }
    }

    /// A path was put into a pane: it is the newest now, whether it was in the list or not.
    pub fn choose(&self, path: &Path) {
        if !whole(path) {
            return;
        }
        self.change(|paths| {
            paths.retain(|known| !same_place(known, path));
            paths.insert(0, path.to_path_buf());
            paths.truncate(MOST);
        });
    }

    /// The path is taken out of the list. Whether it was in it.
    pub fn forget(&self, path: &Path) -> bool {
        let mut was = false;
        self.change(|paths| {
            let before = paths.len();
            paths.retain(|known| !same_place(known, path));
            was = paths.len() != before;
        });
        was
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<PathBuf>)) {
        match &self.place {
            Place::Memory(paths) => {
                if let Ok(mut paths) = paths.lock() {
                    edit(&mut paths);
                }
            }
            Place::File(file) => {
                let mut paths = read(file);
                edit(&mut paths);
                // A list that cannot be written is not worth a word to the person: the path was put into the pane, which is what they asked.
                if let Ok(text) = serde_json::to_vec_pretty(&Stored { paths }) {
                    let _ = atomic_file::write_quick(file, &text, atomic_file::PRIVATE);
                }
            }
        }
    }
}

/// Whether a path may be kept: whole, and with no control character in it.
fn whole(path: &Path) -> bool {
    path.is_absolute() && !path.to_string_lossy().chars().any(char::is_control)
}

/// The file's paths, newest first: none when it is not there or is not what is expected, and each path that is not whole, or is twice in it, left out.
fn read(file: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read(file) else { return Vec::new() };
    let Ok(stored) = serde_json::from_slice::<Stored>(&text) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = Vec::new();
    for path in stored.paths {
        if whole(&path) && !paths.iter().any(|known| same_place(known, &path)) {
            paths.push(path);
        }
    }
    paths.truncate(MOST);
    paths
}
