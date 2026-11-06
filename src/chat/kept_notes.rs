//! The window's own quiet notes of a Thread, kept in a file of its session so that a window that is opened again gives them back (`b987`).
//!
//! `carried_notes` keeps the lines that the window wrote itself (`Model set to Claude Opus 4.1.`, `Thinking set to Low.`) across a replay of the session
//! from its beginning, in memory. A window that was closed took them with it: the session is the agent's own history and never held them, and an ordinary
//! Thread has no file of its own (`chat_kept` is for the Threads that went on with another agent). So they are filed here by the session's id, one small
//! file for each Thread that has any, with how many messages of the person stood before each note: the same count that the replay half puts them back by
//! (`ChatLog::wait_for_notes`).
//!
//! The file says which session it belongs to twice (its name and its text) and when it was written. A file of another shape or build, of another session,
//! one that is too old, and one that cannot be read gives no note and says so once in the window's own log (`window_log::note`): a quiet line that is
//! missing is a small loss, and one that stands on another Thread says what was done to a conversation that is not that one. Nothing here touches a window,
//! so the headless session server compiles it too.
//!
//! The numbers (why each): a Thread of days has a few dozen notes (a setting moved over several stops leaves ONE line), so `MOST_NOTES` of 200 is more than
//! any, and a note of more than `NOTE_BYTES` is no quiet line of the window's (it is left out). The worst a file can be is `MOST_NOTES` notes of
//! `NOTE_BYTES` that JSON writes at six times their size (a control character), which is under `READ_AT_MOST`. The folder keeps `MOST_FILES` files, the
//! newest by their time, as `chat_kept` does: a Thread that nobody came back to for that many others is closed for good.

use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What this build writes and reads.
const VERSION: u32 = 1;
/// The most notes of a file: the newest.
pub const MOST_NOTES: usize = 200;
/// The most bytes of the words of one note; a note that is longer is not kept.
const NOTE_BYTES: usize = 1024;
/// The most bytes that a file is read of: what is over it was not written by this code (`MOST_NOTES` * `NOTE_BYTES` * 6, and the rest of the file, are under it).
const READ_AT_MOST: u64 = 2 * 1024 * 1024;
/// The most files in the folder: the newest are kept.
pub const MOST_FILES: usize = 200;
/// A file that was written longer ago than this is not read: ninety days. A Thread that was not opened for that long has lost the quiet lines that said where its
/// model changed, and that is all it has lost.
pub const MOST_AGE_SECS: u64 = 90 * 86_400;

/// The notes of a Thread as the replay half carries them: each with how many messages of the person stood before it, in the order of the Thread.
pub type Notes = Vec<(usize, String)>;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    /// The session that the notes are of: the file's name says it too.
    session: String,
    /// When the file was written, in seconds since 1970.
    at: u64,
    notes: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
struct Row {
    /// How many messages of the person stood before the note.
    after: usize,
    text: String,
}

/// The words for a file that a newer build wrote (it is left as it is).
const NEWER: &str = "the notes kept for a Thread are of a newer build and were left out";

/// Why a file gave no notes.
#[derive(Debug, PartialEq, Eq)]
pub enum Left {
    /// There is no file for the session, which is the usual case and has nothing to say.
    Nothing,
    /// A file that is not wanted, and the words of the window's log for it.
    Why(&'static str),
}

/// Where the files are: `kept-notes/` in Cursio's own folder, beside `kept/`. A test has no folder until it gives one (`use_test_dir`), so that the tests of one
/// process never read each other's files, whatever session ids they share.
fn folder() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        Some(crate::config::data_dir().join("kept-notes"))
    }
    #[cfg(test)]
    {
        TEST_DIR.with(|slot| slot.borrow().clone())
    }
}

/// The file of a session, when the id is one that can be a name of a file (`sessions::valid_session_id`, and no longer than a name is).
fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.json")))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `notes` for the Thread whose session is `session`, and takes the file away when there are none (the last note of the Thread was taken back).
pub fn save(session: &str, notes: &[(usize, String)]) -> std::io::Result<()> {
    match folder() {
        Some(folder) => save_in(&folder, session, notes, unix_now(), MOST_FILES),
        None => Ok(()),
    }
}

pub(super) fn save_in(folder: &Path, session: &str, notes: &[(usize, String)], now: u64, most_files: usize) -> std::io::Result<()> {
    let Some(path) = path_in(folder, session) else {
        return Ok(());
    };
    let rows: Vec<Row> = notes.iter().filter(|(_, text)| text.len() <= NOTE_BYTES).map(|(after, text)| Row { after: *after, text: text.clone() }).collect();
    if rows.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let from = rows.len().saturating_sub(MOST_NOTES);
    let file = File { version: VERSION, session: session.to_string(), at: now, notes: rows.into_iter().skip(from).collect() };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    let new = !path.exists();
    // The window's own thread writes it, each time that a note is put: whole or not at all, and not waiting for the disk (`atomic_file::write_quick`).
    atomic_file::write_quick(&path, &bytes, atomic_file::PRIVATE)?;
    if new {
        prune(folder, most_files);
    }
    Ok(())
}

/// What `save` kept for `session`, or none. A file that gives none for a reason that is worth a line says it once in the window's log.
pub fn load(session: &str) -> Option<Notes> {
    let folder = folder()?;
    match read_in(&folder, session, unix_now()) {
        Ok(notes) => Some(notes),
        Err(Left::Nothing) => None,
        Err(Left::Why(words)) => {
            crate::window_log::note(words);
            None
        }
    }
}

/// The notes of `session` in the file of `folder`, as of the time `now`: none for no file, for a file that is not of this build's shape, of another session, older
/// than `MOST_AGE_SECS`, or that cannot be read. A file that cannot be read is put aside (`atomic_file::set_aside`) so that the write that comes next does not take
/// it with whatever it held; one that a newer build wrote is left as it is.
pub(super) fn read_in(folder: &Path, session: &str, now: u64) -> Result<Notes, Left> {
    use std::io::Read as _;
    let path = path_in(folder, session).ok_or(Left::Nothing)?;
    let opened = std::fs::File::open(&path).map_err(|_| Left::Nothing)?;
    let mut bytes = Vec::new();
    let read = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes);
    let whole = read.is_ok() && bytes.len() as u64 <= READ_AT_MOST;
    let Some(file) = whole.then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        let newer = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64()).is_some_and(|version| version > u64::from(VERSION));
        if newer {
            return Err(Left::Why(NEWER));
        }
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Move);
        return Err(Left::Why("the notes kept for a Thread could not be read and were put aside"));
    };
    if file.version != VERSION {
        return Err(Left::Why(if file.version > VERSION { NEWER } else { "the notes kept for a Thread are of an older build and were left out" }));
    }
    if file.session != session {
        return Err(Left::Why("the notes kept for a Thread are of another session and were left out"));
    }
    if now.saturating_sub(file.at) > MOST_AGE_SECS {
        return Err(Left::Why("the notes kept for a Thread are too old and were left out"));
    }
    Ok(file.notes.into_iter().filter(|row| row.text.len() <= NOTE_BYTES).map(|row| (row.after, row.text)).collect())
}

/// The file of `session` is not wanted any more: its Thread was closed for good.
pub fn forget(session: &str) {
    if let Some(path) = folder().and_then(|folder| path_in(&folder, session)) {
        let _ = std::fs::remove_file(path);
    }
}

/// The files beyond the newest `most`, by their time, go. A folder that cannot be read has nothing taken from it.
fn prune(folder: &Path, most: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    if files.len() <= most {
        return;
    }
    files.sort_by(|a, b| b.cmp(a));
    for (_, path) in files.into_iter().skip(most) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
std::thread_local! {
    static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// A test that goes through `save`, `load` and `forget` (the window's own way to them) has a folder of its own for as long as the guard lives, on its own thread.
#[cfg(test)]
pub(crate) struct TestDirGuard {
    prev: Option<PathBuf>,
    scratch: crate::testkit::scratch::Scratch,
}

#[cfg(test)]
impl TestDirGuard {
    /// The folder that `save`, `load` and `forget` use while the guard lives.
    pub(crate) fn path(&self) -> &Path {
        self.scratch.path()
    }
}

#[cfg(test)]
impl Drop for TestDirGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_DIR.with(|slot| *slot.borrow_mut() = prev);
    }
}

#[cfg(test)]
pub(crate) fn use_test_dir(label: &str) -> TestDirGuard {
    let scratch = crate::testkit::scratch::Scratch::new(label);
    let dir = scratch.create().to_path_buf();
    let prev = TEST_DIR.with(|slot| slot.replace(Some(dir)));
    TestDirGuard { prev, scratch }
}
