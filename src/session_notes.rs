//! A note that a person puts on a session: one short line of their own words, kept by Cursio next to its other state in
//! `session-notes.json` (private to the user, bounded). It is never written in a folder of an agent and never in the saved state of a
//! tab, and an agent is never told it: nothing in the code that talks to an agent (`acp`, `mcp`, `hooks`, the hand-off, the server)
//! reads this file or this module, and `tests::no_code_that_talks_to_an_agent_reads_the_notes` says so for every source file.
//!
//! A note stands under the agent and the id the agent wrote (`session_marks::key_of`), so the same session has the same note when it is
//! gone back to in another pane or tab, and after the window is closed and opened again. A session on a Computer keeps its note in the
//! file of THIS window, under the name of the computer too: the other computer is never written to, and two computers that happen to
//! hold the same id do not share a note.
//!
//! Two windows may write the file. A change is made on what the file says now and not on what the window read a while ago (`edit`: read,
//! change one note, write whole or not at all), so a note made in one window and another made in the other both stay. A file that is there
//! and cannot be read is copied beside itself before a write takes its place (`atomic_file::set_aside`), and when it cannot be copied the
//! change is not written: what the person wrote is theirs.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The name of the file in Cursio's state folder.
pub const FILE: &str = "session-notes.json";
/// The longest a note is, in characters (a cut never falls inside a grapheme cluster: `graphemes::head`).
pub const MOST_CHARS: usize = 160;
/// The most notes that are kept: when there are more, the ones that were written longest ago go.
const MOST: usize = 2000;
/// The most of the file that is read: a bigger file is not one of Cursio's.
const MOST_BYTES: u64 = 4 << 20;
/// How many copies of files that were not read the folder may hold (see `keep_before_writing`).
const COPIES: usize = 9;

/// Where the file is.
pub fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// What a note is kept under: the key of the session (`session_marks::key_of`), and for a session that is on a Computer the name of the
/// computer as well. The key of a session here never begins with `@`, so the two never meet.
fn stored_key(machine: Option<&str>, key: &str) -> String {
    match machine.map(str::trim).filter(|machine| !machine.is_empty()) {
        Some(machine) => format!("@{machine}\u{1f}{key}"),
        None => key.to_string(),
    }
}

/// One note, and when it was last written (milliseconds since 1970).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Note {
    text: String,
    #[serde(default)]
    at: u64,
}

/// Every note, by what it is kept under.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notes {
    #[serde(default)]
    notes: BTreeMap<String, Note>,
}

impl Notes {
    /// The note of a session, when it has one (an empty note is none).
    pub fn get(&self, machine: Option<&str>, key: &str) -> Option<&str> {
        self.notes.get(&stored_key(machine, key)).map(|note| note.text.as_str()).filter(|text| !text.is_empty())
    }

    /// How many sessions have a note.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    /// Sets the note of a session, or takes it away when `text` is none. What is set is cleaned (`clean`) and nothing is set when
    /// nothing is left of it. The oldest notes go when there are more than `MOST`.
    fn apply(&mut self, machine: Option<&str>, key: &str, text: Option<&str>, now: u64) {
        let stored = stored_key(machine, key);
        match text.and_then(clean) {
            Some(text) => {
                self.notes.insert(stored, Note { text, at: now });
            }
            None => {
                self.notes.remove(&stored);
            }
        }
        if self.notes.len() > MOST {
            let mut by_age: Vec<(u64, String)> = self.notes.iter().map(|(key, note)| (note.at, key.clone())).collect();
            by_age.sort();
            for (_, key) in by_age.into_iter().take(self.notes.len() - MOST) {
                self.notes.remove(&key);
            }
        }
    }
}

/// A note as it is kept: one line, no control characters, not longer than `MOST_CHARS`; nothing when nothing is left of it.
pub fn clean(text: &str) -> Option<String> {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() { None } else { Some(crate::graphemes::head(&line, MOST_CHARS).trim_end().to_string()) }
}

/// What came of reading the file.
enum Found {
    /// There is no file, or nothing is in it: there is nothing to lose by writing it.
    Nothing,
    Notes(Notes),
    /// There is a file with something in it that was not read: too big, not text, not JSON.
    Unread,
}

impl Found {
    /// The notes it shows: none for a file that was not read.
    fn notes(self) -> Notes {
        match self {
            Found::Notes(notes) => notes,
            Found::Nothing | Found::Unread => Notes::default(),
        }
    }
}

fn read(path: &Path) -> Found {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Found::Nothing,
        Err(_) => return Found::Unread,
    };
    let mut text = String::new();
    if file.take(MOST_BYTES + 1).read_to_string(&mut text).is_err() || text.len() as u64 > MOST_BYTES {
        return Found::Unread;
    }
    if text.trim().is_empty() {
        return Found::Nothing;
    }
    serde_json::from_str(&text).map_or(Found::Unread, Found::Notes)
}

/// What the file says now. A file that is missing, too big or not read is no notes at all: the list is as it was without them.
pub fn load(path: &Path) -> Notes {
    read(path).notes()
}

/// Copies a file that was not read beside itself before a write takes its place (`atomic_file::set_aside`, up to `COPIES`).
fn keep_before_writing(path: &Path, unread: bool) -> std::io::Result<()> {
    if !unread {
        return Ok(());
    }
    crate::atomic_file::set_aside(path, crate::atomic_file::Aside::Each { copies: COPIES, bytes: MOST_BYTES }).map(drop)
}

/// Writes the file whole or not at all, private to the person, through a link if the file is one (`atomic_file`). It waits for the
/// disk: a note is written when a person presses Return, once, and a power cut must not leave an empty file where theirs was.
fn save(path: &Path, notes: &Notes) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(notes).map_err(std::io::Error::other)?;
    crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// Makes one change to what the file says now, and writes it: the notes as they are after it. `text` is the new note, or none to take
/// the note away. A file that was not read is copied first; when it cannot be kept, nothing is written and `None` is returned so that
/// the caller keeps the notes it already has in memory.
pub fn edit(path: &Path, machine: Option<&str>, key: &str, text: Option<&str>, now: u64) -> (Option<Notes>, std::io::Result<()>) {
    // Each window reads the file whole and writes it whole: the turn is taken for the length of that, so that the one that writes
    // second does not write over what the first changed (`install::hold`).
    let _held = crate::install::hold(path);
    let found = read(path);
    if let Err(why) = keep_before_writing(path, matches!(found, Found::Unread)) {
        return (None, Err(why));
    }
    let mut notes = found.notes();
    notes.apply(machine, key, text, now);
    let saved = save(path, &notes);
    (Some(notes), saved)
}

/// Now, in milliseconds since 1970.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests;
