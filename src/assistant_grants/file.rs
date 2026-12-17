//! The file that the yes's and the rules are kept in: where it lies, what shape it has, how it is read and how it is written.
//!
//! It is the person's own and stays on this computer: one JSON file in a folder of its own under Cursio's data folder, so that the turn to change it (`install::hold`) is on a folder that holds
//! nothing else. It holds ids, digests, the preview of a yes that nothing was started under, and the log. It holds no secret and nothing that an agent owns. Rows are carried as the JSON that they
//! are, so that one that this build cannot read is kept as it is and never takes the others with it.
//!
//! What is promised, and what keeps it, is what the file of the tasks promises (`assistant_tasks::file`): a write is whole or not at all, a file of a NEWER build is left exactly as it is, a file
//! that is no file of this kind is kept beside itself before anything is written, and a key that this build does not know is written back as it was.

use super::refusal::Refused;
use crate::assistant_tasks::file::{Found, READ_AT_MOST};
use crate::atomic_file::{self, Aside, PRIVATE};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

/// What this build writes, and the newest that it reads.
pub const VERSION: u32 = 1;
/// The folder, under Cursio's own, that holds the file and nothing else.
const FOLDER: &str = "assistant-grants";
const NAME: &str = "grants.json";

/// Where the file lies under `data`.
pub fn place_in(data: &Path) -> PathBuf {
    data.join(FOLDER).join(NAME)
}

/// Where the file lies for this person on this computer.
pub fn place() -> PathBuf {
    place_in(&crate::config::data_dir())
}

/// The whole of the file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doc {
    /// The shape of the file: `VERSION` when this build wrote it.
    pub version: u32,
    /// How many times the file was written: it only goes up.
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub grants: Vec<Value>,
    #[serde(default)]
    pub rules: Vec<Value>,
    #[serde(default)]
    pub log: Vec<Value>,
    /// Rows that nothing could be made of, kept as they were found.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<Value>,
    /// Every key of the file that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Doc {
    /// A file with nothing in it, as this build writes the first one.
    pub fn empty() -> Doc {
        Doc { version: VERSION, revision: 0, grants: Vec::new(), rules: Vec::new(), log: Vec::new(), unread: Vec::new(), other: Map::new() }
    }
}

/// The file as it was read.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub doc: Doc,
    pub found: Found,
}

fn nothing(found: Found) -> Loaded {
    Loaded { doc: Doc::empty(), found }
}

/// Why a change must not be written now, where the file holds something that the write would take away.
pub fn forbids_writing(found: &Found) -> Option<Refused> {
    match found {
        Found::Nothing | Found::Read | Found::SetAside(_) => None,
        Found::Newer(version) => Some(Refused::Newer(*version)),
        Found::Held(why) => Some(Refused::Unreadable(why.clone())),
    }
}

/// Reads the file at `file`. A file that is not there is `Found::Nothing`.
pub fn load(file: &Path) -> Loaded {
    load_with(file, READ_AT_MOST)
}

/// `load` with the most bytes that are read said: a test gives a small one.
pub fn load_with(file: &Path, most: u64) -> Loaded {
    let opened = match std::fs::File::open(file) {
        Ok(opened) => opened,
        Err(error) if error.kind() == ErrorKind::NotFound => return nothing(Found::Nothing),
        Err(error) => return nothing(Found::Held(crate::io_words::why(&error))),
    };
    let mut bytes = Vec::new();
    if let Err(error) = opened.take(most + 1).read_to_end(&mut bytes) {
        return nothing(Found::Held(crate::io_words::why(&error)));
    }
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return nothing(Found::Nothing);
    }
    if bytes.len() as u64 > most {
        return set_aside(file);
    }
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else { return set_aside(file) };
    match value.get("version").and_then(Value::as_u64) {
        Some(version) if version > u64::from(VERSION) => nothing(Found::Newer(version)),
        Some(version) if version >= 1 => match serde_json::from_value::<Doc>(value) {
            Ok(doc) => Loaded { doc: Doc { version: VERSION, ..doc }, found: Found::Read },
            Err(_) => set_aside(file),
        },
        _ => set_aside(file),
    }
}

/// A file that is no file of ours is kept beside itself and the book starts from nothing; one that cannot be kept stays where it is, and nothing is written over it.
fn set_aside(file: &Path) -> Loaded {
    match atomic_file::set_aside(file, Aside::Move) {
        Ok(kept) => nothing(Found::SetAside(kept)),
        Err(error) => nothing(Found::Held(format!("it could not be read, and could not be kept ({})", crate::io_words::why(&error)))),
    }
}

fn disk(error: std::io::Error) -> Refused {
    Refused::Disk(crate::io_words::why(&error))
}

/// Writes `doc` as the whole of the file at `file`, or leaves the file as it was: a file that would hold more than `READ_AT_MOST` is never written. The caller has the turn to change the folder
/// and has asked `forbids_writing` of what it read.
pub fn save(file: &Path, doc: &Doc) -> Result<(), Refused> {
    save_with(file, doc, READ_AT_MOST)
}

/// `save` with the most bytes that may be written said: a test gives a small one.
pub fn save_with(file: &Path, doc: &Doc, most: u64) -> Result<(), Refused> {
    let doc = Doc { version: VERSION, ..doc.clone() };
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|error| Refused::Disk(error.to_string()))?;
    if bytes.len() as u64 > most {
        return Err(Refused::TooBig);
    }
    if let Some(folder) = file.parent() {
        atomic_file::make_private_folders(folder).map_err(disk)?;
    }
    atomic_file::write(file, &bytes, PRIVATE).map_err(disk)
}
