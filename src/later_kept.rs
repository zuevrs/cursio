//! The message that waits for its moment, in a file, so that a window that ends does not take it with it (`send_later`).
//!
//! It is the sibling of the file of the messages that may not have arrived (`sends_kept`) and is read the same way: one file for each Thread, named by the checksum of a key that the Thread's draft
//! is kept by (`chat-session:` and `chat-pane:`), so that no character of a path or a session reaches the file system, and the same file under every key of the Thread. It holds the person's words,
//! so it is private to them (0600, as a draft is). It holds names, times and the sizes and times of files: never a token, the environment, the content of a file or anything of an account but the
//! name of its folder. Nothing is said by reading the file: the message is looked at again by the window (`send_later::verdict`), and a message that was found overdue is held.
//!
//! A restart gives the panes their numbers again, so the key of a pane is moved with its pane (`carry`); a Thread takes only what was set in the conversation that it names, whatever key it finds it under
//! (`ChatView::later_adopt`).
//!
//! The claim is what keeps two windows that hold the same message from saying it twice: the one that makes the file of the message's name first (`claim`) says it, and the other finds it taken.
//! The file stays until the message is dealt with (`release`), so a window that ends after the claim and before the hand-over leaves a claim that nobody can take again.

use crate::send_later::Later;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// The version of the file's shape.
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Stored {
    v: u32,
    later: Vec<Later>,
}

/// Where the files of the messages are, under the state folder.
pub fn folder(state: &Path) -> PathBuf {
    state.join("later")
}

/// The file of one Thread's message: named by the checksum of its key (`sends_kept::path` does the same).
pub fn path(state: &Path, key: &str) -> PathBuf {
    folder(state).join(format!("{:016x}.later.json", crate::scrollsave::checksum(key.as_bytes())))
}

/// Writes the message under each of `keys`, or lets the files go where there is none. The write does not wait for the disk (`atomic_file::write_quick`): it is made on the window's own thread at
/// every change of the message.
pub fn write_in(state: &Path, keys: &[String], later: Option<&Later>) -> std::io::Result<()> {
    let Some(later) = later else {
        clear_in(state, keys);
        return Ok(());
    };
    let bytes = serde_json::to_vec(&Stored { v: VERSION, later: vec![later.clone()] }).map_err(std::io::Error::other)?;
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

/// The messages of the first of `keys` that has some. A file that cannot be read is kept aside (`NAME.bad`) before the next write takes its place, as every table of Cursio's is.
pub fn read_in(state: &Path, keys: &[String]) -> Vec<Later> {
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let target = path(state, key);
        let Ok(bytes) = fs::read(&target) else { continue };
        if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Stored>(&bytes) {
            Ok(stored) if !stored.later.is_empty() => return stored.later,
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

/// The messages that a restart left under the keys that the panes had go to the keys that the panes have now, ALL AT ONCE (`ChatView::carry_drafts_of_a_restart`): `moved` is each old key with the key of the pane
/// that was made from it. The new server numbers the panes again from the start, so the key of one pane is very often the key that another had. Every file is read before any is written, so two panes that changed
/// places hand theirs on whole whatever the order of the writes; what stands under the new key is the message of the pane that came from the old one, or nothing (the number that a pane that is gone left a message
/// under is nobody's message), and the file of a key that no pane has now is let go of. Where a message could not be written, nothing stands under the new key (whatever another pane left there would be taken for
/// it) and its old file is not let go of, though a pane that came to that number writes over it. It is still under the key of its session, which no number moves: the Thread that names that conversation takes it
/// from there, and writes it again under its number once it holds it.
pub fn carry(state: &Path, moved: &[(String, String)]) {
    // The earliest of the messages that a file holds, as a Thread takes one (`Book::adopt`).
    let held: Vec<Option<Later>> =
        moved.iter().map(|(old, _)| read_in(state, std::slice::from_ref(old)).into_iter().min_by_key(|later| later.made)).collect();
    let mut stays: Vec<&String> = Vec::new();
    for ((old, new), later) in moved.iter().zip(&held) {
        if write_in(state, std::slice::from_ref(new), later.as_ref()).is_err() {
            clear_in(state, std::slice::from_ref(new));
            stays.push(old);
        }
    }
    for (old, _) in moved {
        if !moved.iter().any(|(_, new)| new == old) && !stays.contains(&old) {
            clear_in(state, std::slice::from_ref(old));
        }
    }
}

/// What a press for the right to say a message found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// It is this window's to say.
    Won,
    /// Another window, or an earlier run that ended on the way, has it.
    Lost,
}

fn claim_path(state: &Path, id: &str) -> PathBuf {
    folder(state).join(format!("{}.claim", id.replace(['/', '\\', '.'], "_")))
}

/// Takes the right to say the message `id`: the file of its name is made, and only one maker of it wins. A disk that cannot be written to cannot hold another window's claim either, so a claim
/// that cannot be made for that reason is won: a message is not lost for a disk's fault.
pub fn claim(state: &Path, id: &str) -> Claim {
    let target = claim_path(state, id);
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::OpenOptions::new().write(true).create_new(true).open(&target) {
        Ok(_) => Claim::Won,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Claim::Lost,
        Err(_) => Claim::Won,
    }
}

/// Lets the claim of the message `id` go: it was dealt with.
pub fn release(state: &Path, id: &str) {
    let _ = fs::remove_file(claim_path(state, id));
}

/// The files that nothing has touched for as long as a draft is kept go, with the pieces that a write that was cut short left (`.part`) and the claims of messages that nobody dealt with.
/// A file is looked at when a new one is made, which is when the folder grows.
pub fn sweep(state: &Path) {
    let Ok(entries) = fs::read_dir(folder(state)) else { return };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let file = entry.path();
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else { continue };
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else { continue };
        let age = now.duration_since(modified).unwrap_or_default();
        let old = ((name.ends_with(".later.json") || name.ends_with(".claim")) && age > crate::scrollsave::MAX_AGE)
            || (name.ends_with(".part") && age > std::time::Duration::from_secs(60));
        if old {
            let _ = fs::remove_file(&file);
        }
    }
}

#[cfg(test)]
#[path = "later_kept_tests.rs"]
mod tests;
