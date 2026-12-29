//! The messages of the person's that are not yet known to be in their Thread, kept in a file so that a window that ends in the middle of a send (a crash, a power cut, a quit) does not take
//! them with it.
//!
//! A message leaves the field as soon as the line has taken it, and the field's draft is written empty with it, so before this a window that ended between the line and the agent left no trace of
//! the words anywhere. The record is written BEFORE the line is asked (`ChatView::keep_request`) and let go of when the Thread shows the turn that began from the message as over or the person has
//! dealt with it, so what is in the file is what may be lost: a row of the Thread is the window's program's word and not the agent's disk, and a message that the rows show and whose turn is open
//! is kept all the same. The next window finds it under the same keys as the Thread's draft (`chat-session:` and `chat-pane:`, `view_draft::current_draft_keys`), looks at the Thread
//! (`send_policy::settled`), and offers what the Thread does not show. Nothing is sent by reading the file.
//!
//! The file is a sibling of the queue's (`scrollsave::write_queue_in`), not part of the draft's (`scrollsave::ChatDraft`): a draft is what the person is writing, a record is what they wrote and
//! sent, and a draft that is carried to another Thread (a switch of agent, a tab that is brought back) must never carry the record with it. It holds the person's words, so it is private to them
//! (0600, as the draft is) and goes after `MAX_AGE` as a draft does.

use crate::scrollsave::SavedChip;
use crate::send_policy::{KeptFile, Origin, Standing, Who};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// How many records a Thread keeps in its file: the oldest go first.
pub const MOST_RECORDS: usize = 32;

/// The most bytes of one file. Words are the person's, so they are cut only after every older record has gone.
pub const MOST_BYTES: usize = 2 * 1024 * 1024;

/// The version of the file's shape.
const VERSION: u32 = 1;

/// One message of the person's, as it was when it was handed to the line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The attempt's name (`send_policy::new_id`): never made of the words.
    pub id: String,
    pub origin: Origin,
    pub standing: Standing,
    /// The words as the field held them (or as they were said, for a call).
    pub words: String,
    /// Where the chips stood in the words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chips: Vec<SavedChip>,
    /// The files that went with it, as they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<KeptFile>,
    /// How many messages of the person's the Thread showed when this was handed over.
    pub rows_before: usize,
    /// When it was handed over, in seconds since 1970.
    pub at: u64,
    /// The Thread it was said in.
    pub who: Who,
    /// How many times in a row the words went again after a press of `Send again`: 0 for the first attempt.
    #[serde(default)]
    pub again: u8,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    v: u32,
    kept: Vec<Kept>,
}

/// Where the files of the records are, under the state folder.
pub fn folder(state: &Path) -> PathBuf {
    state.join("sends")
}

/// The file of one Thread's records: named by the checksum of its key, so that no character of a path or a session reaches the file system (`scrollsave::draft_path` does the same).
pub fn path(state: &Path, key: &str) -> PathBuf {
    folder(state).join(format!("{:016x}.sends.json", crate::scrollsave::checksum(key.as_bytes())))
}

/// The bytes of `records` as they are written, cut from the oldest while they are more than `MOST_BYTES`. None where there are none to write.
fn encoded(records: &[Kept]) -> std::io::Result<Option<Vec<u8>>> {
    let mut from = records.len().saturating_sub(MOST_RECORDS);
    while from < records.len() {
        let bytes = serde_json::to_vec(&Stored { v: VERSION, kept: records[from..].to_vec() }).map_err(std::io::Error::other)?;
        if bytes.len() <= MOST_BYTES || from + 1 == records.len() {
            return Ok(Some(bytes));
        }
        from += 1;
    }
    Ok(None)
}

/// Writes `records` under each of `keys`, or lets the files go where there are none. A write that is lost to a power cut leaves the file as it was or empty: the write does not wait for the disk
/// (`atomic_file::write_quick`), because it is made on the window's own thread at every send, and a window that ends for any other cause has what it wrote.
pub fn write_in(state: &Path, keys: &[String], records: &[Kept]) -> std::io::Result<()> {
    let Some(bytes) = encoded(records)? else {
        clear_in(state, keys);
        return Ok(());
    };
    let mut last = Ok(());
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let target = path(state, key);
        let fresh = !target.exists();
        match crate::atomic_file::write_quick(&target, &bytes, crate::atomic_file::PRIVATE) {
            Ok(()) if fresh => sweep(state),
            Ok(()) => {}
            Err(error) => last = Err(error),
        }
    }
    last
}

/// The records of the first of `keys` that has some. A file that cannot be read is kept aside (`NAME.bad`) before the next write takes its place, as every table of Cursio's is.
pub fn read_in(state: &Path, keys: &[String]) -> Vec<Kept> {
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let target = path(state, key);
        let Ok(bytes) = fs::read(&target) else { continue };
        if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Stored>(&bytes) {
            Ok(stored) if !stored.kept.is_empty() => return stored.kept,
            Ok(_) => {}
            Err(_) => crate::atomic_file::keep_what_cannot_be_read::<Stored>(&target),
        }
    }
    Vec::new()
}

/// Lets the files of `keys` go.
pub fn clear_in(state: &Path, keys: &[String]) {
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let _ = fs::remove_file(path(state, key));
    }
}

/// The files that nothing has touched for `MAX_AGE` go, with the pieces that a write that was cut short left (`.part`): the records of a Thread that nobody opens again are not kept for ever.
/// A file is looked at when a new one is made, which is when the folder grows.
pub fn sweep(state: &Path) {
    let Ok(entries) = fs::read_dir(folder(state)) else { return };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let file = entry.path();
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else { continue };
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else { continue };
        let age = now.duration_since(modified).unwrap_or_default();
        let old = (name.ends_with(".sends.json") && age > crate::scrollsave::MAX_AGE) || (name.ends_with(".part") && age > std::time::Duration::from_secs(60));
        if old {
            let _ = fs::remove_file(&file);
        }
    }
}

#[cfg(test)]
#[path = "sends_kept_tests.rs"]
mod tests;
