//! A draft that is with the person's editor when the window ends: a quit, an update that restarts the window, a crash, a kill, a power cut. The file that holds the words was made in the Thread's folder
//! and only the window knew whose it was, so what the person wrote and saved in the editor was in no Thread, and the file stayed in their project for good (it shows in the Changes, with the next one
//! beside it). While the editor is open the window keeps a small record of the hand-off beside the Thread's drafts: the keys that the Thread's draft is saved under, the words the file was made from, and
//! the window that made it. A Thread that is made in a later window looks for a record of its own before it reads its saved draft (`adopt`): what the editor left in the file is the draft then, with the words
//! that the field had since kept in front of it, and the file and the record go. A record whose window is still running is that window's own hand-off, and is let alone.

use super::{merged, read_back, FILE_START};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the records, in the state folder that the drafts are in.
const FOLDER: &str = "editor-handoffs";

/// How many records are looked at: the folder is the program's own, and a few are all there ever are.
const LOOK_AT: usize = 1_000;

/// How the keys that name a Thread by its session begin. Only they say which Thread a record is for: the number of a pane is handed out again by a server that was restarted (the drafts under the old
/// numbers are carried to the new ones before any Thread reads them, `ChatView::carry_drafts_of_a_restart`), so the same number may be another Thread's now.
pub const SESSION_KEY: &str = "chat-session:";

/// What is kept of one hand-off while its editor is open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handoff {
    /// The file that the editor was given.
    pub file: PathBuf,
    /// The words that the file was made from: what the field held when the editor was asked for.
    pub was: String,
    /// The keys that name the Thread by its session, as its saved draft is kept under them (`ChatView::draft_keys_all`, those that begin `SESSION_KEY`). None for a Thread that has no session yet.
    pub keys: Vec<String>,
    /// The process number of the window that made the file.
    pub window: u32,
}

pub(super) fn folder(state: &Path) -> PathBuf {
    state.join(FOLDER)
}

/// The record of the hand-off whose file is `file`, named as the file is (`.cursio-draft-12-0.md` has `12-0.json`). None for a file that is not one that a hand-off made.
fn record_of(state: &Path, file: &Path) -> Option<PathBuf> {
    let name = file.file_name()?.to_str()?;
    let stem = name.strip_prefix(FILE_START)?.strip_suffix(".md")?;
    Some(folder(state).join(format!("{stem}.json")))
}

/// The hand-off is written down. Where that fails the hand-off goes on as it always did, and a window that ends with its editor open leaves what it left before.
pub fn keep(state: &Path, handoff: &Handoff) -> io::Result<()> {
    let record = record_of(state, &handoff.file).ok_or_else(|| io::Error::other("not a file of the editor's"))?;
    let json = serde_json::to_vec(handoff).map_err(io::Error::other)?;
    std::fs::create_dir_all(folder(state))?;
    crate::atomic_file::write_quick(&record, &json, crate::atomic_file::PRIVATE)
}

/// The hand-off of `file` is over (the editor ended, its tab was closed, its Thread was): its record goes.
pub fn forget(state: &Path, file: &Path) {
    if let Some(record) = record_of(state, file) {
        let _ = std::fs::remove_file(record);
    }
}

/// The records that a window which is not running any more left for a Thread whose saved draft is under any of `keys`, each with the file that names it.
fn left_for(state: &Path, keys: &[String]) -> Vec<(PathBuf, Handoff)> {
    let Ok(entries) = std::fs::read_dir(folder(state)) else { return Vec::new() };
    let mut found = Vec::new();
    for entry in entries.flatten().take(LOOK_AT) {
        let record = entry.path();
        if record.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        // A record that cannot be read is not guessed at: it stays where it is.
        let Some(handoff) = std::fs::read(&record).ok().and_then(|bytes| serde_json::from_slice::<Handoff>(&bytes).ok()) else { continue };
        let theirs = handoff.keys.iter().any(|key| key.starts_with(SESSION_KEY) && keys.contains(key));
        if theirs && handoff.window != std::process::id() && !crate::atomic_file::is_running(handoff.window) {
            found.push((record, handoff));
        }
    }
    found.sort_by(|(_, one), (_, other)| one.file.cmp(&other.file));
    found
}

/// The Thread whose saved draft is under `keys` is about to read it: what a window that ended with an editor open left for it is taken into the saved draft first, and the files and records of those
/// hand-offs go. A file that the editor did not change is only taken away. Nothing is taken away until the draft that holds the words is written. Whether the saved draft changed.
pub fn adopt(state: &Path, keys: &[String]) -> bool {
    let found = left_for(state, keys);
    if found.is_empty() {
        return false;
    }
    let mut draft = crate::scrollsave::read_chat_draft_in(state, keys).unwrap_or_default();
    let before = draft.text.clone();
    for (_, handoff) in &found {
        if let Some(text) = read_back(&handoff.file).filter(|text| *text != handoff.was) {
            draft.text = merged(&draft.text, &handoff.was, &text);
        }
    }
    let changed = draft.text != before;
    if changed && crate::scrollsave::write_chat_draft_in(state, keys, &draft).is_err() {
        return false;
    }
    for (record, handoff) in found {
        // A file that is there and is not text is the person's to look at: only its record goes.
        if std::fs::read_to_string(&handoff.file).is_ok() || !handoff.file.exists() {
            let _ = std::fs::remove_file(&handoff.file);
        }
        let _ = std::fs::remove_file(record);
    }
    changed
}
