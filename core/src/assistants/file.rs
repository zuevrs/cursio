//! The file that the assistants are kept in: where it lies, what shape it has, how it is read and how it is written.
//!
//! It is the person's own and stays on this computer: one JSON file in a folder of its own under Cursio's data folder (`config::data_dir`), so that
//! the turn to change it (`install::hold`) is on a folder that holds nothing else. It is NOT an agent's file and holds nothing that an agent owns: no
//! token, no login, no history. Nothing here knows what an assistant is; the rows of the file are carried as the JSON that they are, so that a row
//! that this build cannot read (a newer build wrote a field, a hand edit broke one) is kept as it is and never takes the others with it
//! (`assistants::Snapshot`).
//!
//! What is promised, and what keeps it:
//! - A write is whole or not at all (`atomic_file::write`: a new file beside, on the disk, then a rename), so a crash or a full disk leaves the file as it was.
//! - A file of a NEWER build (its `version` is higher than `VERSION`) is left exactly as it is and nothing is written over it: this build reads none of it and says so
//!   (`Found::Newer`). The assistants a person made with the newer build are there when that build is back.
//! - A file that is no file of this kind (not JSON, no version, too big) is moved beside itself as `assistants.json.bad` before anything is written (`atomic_file::set_aside`),
//!   and the store starts from nothing. When it cannot be kept either, nothing is written over it (`Found::Held`).
//! - A key that this build does not know, in the file or in a row, is written back as it was (`Doc::other`), so that a build that is older than the file does not
//!   undo what a newer one added.
//! - The file is read to `READ_AT_MOST` bytes and never written past it, so what is written is always what can be read back.

use super::Fault;
use crate::atomic_file::{self, Aside, PRIVATE};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

/// What this build writes, and the newest that it reads.
pub const VERSION: u32 = 1;
/// The most bytes of the file that are read, and that are ever written: a file that is longer was not written by this code.
pub const READ_AT_MOST: u64 = 8 * 1024 * 1024;
/// The folder, under Cursio's own, that holds the file and nothing else.
const FOLDER: &str = "assistants";
/// The name of the file.
const NAME: &str = "assistants.json";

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
    /// How many times the file was written: it only goes up, and tells a reader that the file is not the one it read last.
    #[serde(default)]
    pub revision: u64,
    /// The assistants, each as the JSON object that it is.
    #[serde(default)]
    pub assistants: Vec<Value>,
    /// Rows of the file that no assistant could be made of, kept as they were found, so that a later build, or a person, can still read them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<Value>,
    /// Every key of the file that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Doc {
    /// A file with nothing in it, as this build writes the first one.
    pub fn empty() -> Doc {
        Doc { version: VERSION, revision: 0, assistants: Vec::new(), unread: Vec::new(), other: Map::new() }
    }
}

/// What reading found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// No file, or one with nothing in it: nothing was ever kept.
    Nothing,
    /// The file was read.
    Read,
    /// A newer build wrote the file (this is its version): it is left as it is, and nothing is read from it or written over it.
    Newer(u64),
    /// The file could not be read as one of this kind and was moved here: the store goes on from nothing, and what was in it can still be looked at.
    SetAside(PathBuf),
    /// The file could not be read, and could not be kept either (the words say why): nothing is written over it.
    Held(String),
}

impl Found {
    /// Why a change must not be written now, where the file holds something that the write would take away.
    pub fn forbids_writing(&self) -> Option<Fault> {
        match self {
            Found::Nothing | Found::Read | Found::SetAside(_) => None,
            Found::Newer(version) => Some(Fault::Newer(*version)),
            Found::Held(why) => Some(Fault::Unreadable(why.clone())),
        }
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

/// Reads the file at `file`. A file that is not there is `Found::Nothing`; what else could not be read is dealt with as the module's words say.
pub fn load(file: &Path) -> Loaded {
    load_with(file, READ_AT_MOST)
}

/// `load` with the most bytes that are read said: a test gives a small one.
pub fn load_with(file: &Path, most: u64) -> Loaded {
    read_with(file, most, set_aside)
}

/// Background checks must leave recovery to an explicit open.
pub(super) fn inspect(file: &Path) -> Loaded {
    read_with(file, READ_AT_MOST, |_| nothing(Found::Held("Unreadable assistant data".into())))
}

fn read_with(file: &Path, most: u64, invalid: fn(&Path) -> Loaded) -> Loaded {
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
        return invalid(file);
    }
    match read_bytes(&bytes) {
        Read::Doc(doc) => Loaded { doc, found: Found::Read },
        Read::Newer(version) => nothing(Found::Newer(version)),
        Read::Bad => invalid(file),
    }
}

enum Read {
    Doc(Doc),
    Newer(u64),
    Bad,
}

/// What the bytes are: a file of this kind (brought up to this build's shape), one of a newer build, or no file of ours.
fn read_bytes(bytes: &[u8]) -> Read {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else { return Read::Bad };
    match value.get("version").and_then(Value::as_u64) {
        Some(version) if version > u64::from(VERSION) => Read::Newer(version),
        Some(version) if version >= 1 => serde_json::from_value::<Doc>(value).map_or(Read::Bad, |doc| Read::Doc(upgraded(doc))),
        _ => Read::Bad,
    }
}

/// The file of an older shape in the shape of this build. There is one shape so far, so this changes nothing but the number; a later shape adds its step here,
/// one for each version, and a row that a step cannot bring over goes to `Doc::unread` and is never dropped.
fn upgraded(doc: Doc) -> Doc {
    Doc { version: VERSION, ..doc }
}

/// A file that is no file of ours is kept beside itself and the store starts from nothing; one that cannot be kept stays where it is, and nothing is written over it.
fn set_aside(file: &Path) -> Loaded {
    match atomic_file::set_aside(file, Aside::Move) {
        Ok(kept) => nothing(Found::SetAside(kept)),
        Err(error) => nothing(Found::Held(format!("it could not be read, and could not be kept ({})", crate::io_words::why(&error)))),
    }
}

fn disk(error: std::io::Error) -> Fault {
    Fault::Disk(crate::io_words::why(&error))
}

/// Writes `doc` as the whole of the file at `file`, or leaves the file as it was: a file that would hold more than `READ_AT_MOST` is never written. The caller has the
/// turn to change the folder (`turn`) and has asked `Found::forbids_writing` of what it read.
pub fn save(file: &Path, doc: &Doc) -> Result<(), Fault> {
    save_with(file, doc, READ_AT_MOST)
}

/// `save` with the most bytes that may be written said: a test gives a small one.
pub fn save_with(file: &Path, doc: &Doc, most: u64) -> Result<(), Fault> {
    let doc = Doc { version: VERSION, ..doc.clone() };
    let bytes = serde_json::to_vec_pretty(&doc).map_err(|error| Fault::Disk(error.to_string()))?;
    if bytes.len() as u64 > most {
        return Err(Fault::TooBig);
    }
    if let Some(folder) = file.parent() {
        atomic_file::make_private_folders(folder).map_err(disk)?;
    }
    atomic_file::write(file, &bytes, PRIVATE).map_err(disk)
}
