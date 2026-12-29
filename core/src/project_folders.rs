//! The folders that a Project keeps BESIDE its own, so that one Thread can work in more than one repository (the front end and the back end of a product).
//!
//! A Project is one folder: the nearest `.git`, or the folder that was opened (`projects`). The folders kept here are the person's own choice, one by one, on the page of that Project in Settings. They are
//! NEVER found by looking at what lies beside the Project or above it, and a folder that holds the Project's own folder is never accepted (a Thread would be given everything beside it as well). What is
//! kept is the folder as the system knows it when it is chosen: its real place and what the system calls it, so that a folder that is moved, taken away and made again, or reached through a link that now
//! leads elsewhere, is not the one that was chosen and is told so, never followed (`standing`).
//!
//! A Project with nothing kept here is exactly what it always was: one folder. Nothing in an existing Project, in a Thread that is running, in a Worktree, in an Automation or in a task of an assistant
//! changes when a folder is added to the Project: a folder is given to a Thread that a person STARTS afterwards in the Project's own folder, and to no other (`start`).
//!
//! - `standing`: what a chosen folder is on the disk now, and what may be chosen.
//! - `file`, `store`: the file that keeps them (`project_folders/project_folders.json` under Cursio's data folder): versioned, written whole and atomically, every change under the turn to change its folder.
//! - `start`: what a new Thread is given, and why a folder is held back.
//! - `reach`: for one running session, which of the folders it has, which it was held back from and why: what the window says of each.
//! - `words`: what the head of a Thread and the tip of its path say of them, and what Settings says when one cannot be added.
//!
//! A folder is kept for the Project of one Computer (`Project::computer`, empty for this one). The folders of this Computer are looked at on this Computer only and are never given to an agent that runs on another;
//! a Project on another Computer is judged there, and nothing here adds a folder to it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

pub mod file;
pub mod for_the_agent;
pub mod reach;
pub mod standing;
pub mod start;
pub mod store;
pub mod words;

pub use standing::{Refused, Standing};
pub use store::{Fault, Store};

/// The most folders that a Project keeps besides its own: a Thread that is given more than this is a Thread that is told about a whole disk.
pub const MOST_FOLDERS: usize = 8;
/// The most Projects that have folders: a file with more was not written by this code.
pub const MOST_PROJECTS: usize = 512;

/// What the system calls a folder whatever it is called: the device and the number on a Unix, the volume and the number on Windows. The same through a link, a `..`, a trailing separator and, on a disk that does
/// not tell cases apart, another case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FolderId {
    pub dev: u64,
    pub ino: u64,
}

/// One folder that a Project keeps beside its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// What stands for the folder and for nothing else: `fld-` and 32 hexadecimal digits, made once and never made from the place, so that a folder that is taken away and added again is another one.
    pub id: String,
    /// The real place of the folder when it was chosen, every link followed.
    pub path: String,
    /// What the person chose, where it was another name for the real place (a link); empty where it was the place itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chosen: String,
    /// What the system called the folder when it was chosen. None where the system gives no number: the place alone says which folder it is then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    /// The moment it was chosen (seconds since 1970).
    #[serde(default)]
    pub since: u64,
    /// Every key of the row that this build does not know, written back as it was.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A Project's folders. The Project is found by its Computer and its folder, as the window has them (`projects::Found::root`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// The Computer that the Project is on: empty for this one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub computer: String,
    /// The folder of the Project, as the system had it when the first folder was added.
    pub root: String,
    /// The folders that it keeps beside its own, in the order that they were added.
    #[serde(default)]
    pub folders: Vec<Folder>,
    /// Every key of the row that this build does not know, written back as it was.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Project {
    /// Whether this is the Project at `root` of the Computer `computer` (empty for this one).
    pub fn is_of(&self, computer: &str, root: &Path) -> bool {
        self.computer == computer && crate::os_fs::same_place(Path::new(&self.root), root)
    }
}

/// The last word of a place, or the place itself where it has none (the root of a disk).
fn last_word(place: &str) -> String {
    let path = Path::new(place);
    path.file_name().map_or_else(|| place.to_string(), |name| name.to_string_lossy().into_owned())
}

/// A place as a person reads it: `~` for the home folder and `~/` and the rest under it, the whole path elsewhere.
pub fn shown(place: &str) -> String {
    let path = Path::new(place);
    if let Some(home) = crate::procinfo::home()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(rest) };
    }
    place.to_string()
}

/// What each folder of `folders` is called, in their order: its last word, or its place where another folder of the list ends in the same word, so that no two names are the same.
pub fn labels(folders: &[&Folder]) -> Vec<String> {
    place_labels(&folders.iter().map(|folder| folder.path.as_str()).collect::<Vec<_>>())
}

/// `labels` for places that are not kept folders (the repositories that a Thread works in): each is called by its last word, or by its place where another of the list ends in the same word.
pub fn place_labels(places: &[&str]) -> Vec<String> {
    places
        .iter()
        .map(|place| {
            let word = last_word(place);
            if places.iter().filter(|other| last_word(other) == word).count() > 1 { shown(place) } else { word }
        })
        .collect()
}

#[cfg(any(test, test_support))]
pub mod fixtures;
#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod links_windows_tests;
