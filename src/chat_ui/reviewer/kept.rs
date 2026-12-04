//! The cards of a Thread's reviews, kept in a file of its session so that a window that is opened again gives them back. It is
//! `chat::kept_notes` for another kind of thing: the session is the agent's own history and never held a card (it is no message of the person and is not told to the agent), so it is
//! filed here by the session's id, one small file for each Thread that has a card that ended, with the turn each is under (`verdicts::TurnKey`).
//!
//! The file says which session it belongs to twice (its name and its text) and when it was written. A file of another shape or build, of another session, one that is too old and
//! one that cannot be read gives no card and says so once in the window's own log: a card that is missing is a small loss, and one that stands under another Thread's turn says
//! what a reviewer thought of a conversation that is not that one.
//!
//! The numbers (why each): a Thread keeps `verdicts::MOST_CARDS` cards of at most `verdicts::MOST_ANSWER_CHARS` letters each, which JSON writes at up to six bytes a letter
//! at its worst, so `READ_AT_MOST` of 8 MiB is over any file this code wrote. The folder keeps `MOST_FILES` files, the newest, as `kept_notes` does.

use super::verdicts::{State, Verdict, MOST_ANSWER_CHARS, MOST_CARDS};
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What this build writes and reads.
const VERSION: u32 = 1;
/// The most bytes that a file is read of: what is over it was not written by this code.
const READ_AT_MOST: u64 = 8 * 1024 * 1024;
/// The most files in the folder: the newest are kept.
pub const MOST_FILES: usize = 200;
/// A file that was written longer ago than this is not read: ninety days.
pub const MOST_AGE_SECS: u64 = 90 * 86_400;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    session: String,
    /// When the file was written, in seconds since 1970.
    at: u64,
    cards: Vec<Verdict>,
}

/// Why a file gave no cards.
#[derive(Debug, PartialEq, Eq)]
pub enum Left {
    /// There is no file for the session, which is the usual case and has nothing to say.
    Nothing,
    /// A file that is not wanted, and the words of the window's log for it.
    Why(&'static str),
}

/// Where the files are: `kept-verdicts/` in Cursio's own folder, beside `kept-notes/`. A test has no folder until it gives one (`use_test_dir`).
pub(super) fn folder() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        Some(crate::config::data_dir().join("kept-verdicts"))
    }
    #[cfg(test)]
    {
        TEST_DIR.with(|slot| slot.borrow().clone())
    }
}

fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.json")))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `cards` for the Thread whose session is `session`, and takes the file away when there are none (the last card was put away).
pub fn save(session: &str, cards: &[Verdict]) -> std::io::Result<()> {
    match folder() {
        Some(folder) => save_in(&folder, session, cards, unix_now(), MOST_FILES),
        None => Ok(()),
    }
}

pub(super) fn save_in(folder: &Path, session: &str, cards: &[Verdict], now: u64, most_files: usize) -> std::io::Result<()> {
    let Some(path) = path_in(folder, session) else {
        return Ok(());
    };
    if cards.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let from = cards.len().saturating_sub(MOST_CARDS);
    let file = File { version: VERSION, session: session.to_string(), at: now, cards: cards[from..].to_vec() };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    let new = !path.exists();
    atomic_file::write_quick(&path, &bytes, atomic_file::PRIVATE)?;
    if new {
        prune(folder, most_files);
    }
    Ok(())
}

/// What `save` kept for `session`: none for a file that gives none, with a line in the window's log where that is worth one.
pub fn load(session: &str) -> Vec<Verdict> {
    let Some(folder) = folder() else { return Vec::new() };
    match read_in(&folder, session, unix_now()) {
        Ok(cards) => cards,
        Err(Left::Nothing) => Vec::new(),
        Err(Left::Why(words)) => {
            crate::window_log::note(words);
            Vec::new()
        }
    }
}

/// The cards of `session` in the file of `folder`, as of the time `now`.
pub(super) fn read_in(folder: &Path, session: &str, now: u64) -> Result<Vec<Verdict>, Left> {
    use std::io::Read as _;
    let path = path_in(folder, session).ok_or(Left::Nothing)?;
    let opened = std::fs::File::open(&path).map_err(|_| Left::Nothing)?;
    let mut bytes = Vec::new();
    let read = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes);
    let whole = read.is_ok() && bytes.len() as u64 <= READ_AT_MOST;
    let Some(file) = whole.then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        let newer = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64()).is_some_and(|version| version > u64::from(VERSION));
        if newer {
            return Err(Left::Why(tr!("the cards of the reviews kept for a Thread are of a newer build and were left out")));
        }
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Move);
        return Err(Left::Why(tr!("the cards of the reviews kept for a Thread could not be read and were put aside")));
    };
    if file.version != VERSION {
        return Err(Left::Why(if file.version > VERSION {
            tr!("the cards of the reviews kept for a Thread are of a newer build and were left out")
        } else {
            tr!("the cards of the reviews kept for a Thread are of an older build and were left out")
        }));
    }
    if file.session != session {
        return Err(Left::Why(tr!("the cards of the reviews kept for a Thread are of another session and were left out")));
    }
    if now.saturating_sub(file.at) > MOST_AGE_SECS {
        return Err(Left::Why(tr!("the cards of the reviews kept for a Thread are too old and were left out")));
    }
    // A card that is still reading was never written, and an answer over the most that a card holds was not written by this code.
    Ok(file
        .cards
        .into_iter()
        .filter(|card| match &card.state {
            State::Reading => false,
            State::Said(answer) => answer.chars().count() <= MOST_ANSWER_CHARS + 64,
            State::Failed(why) => why.len() <= 2_048,
        })
        .take(MOST_CARDS)
        .collect())
}

/// The file of `session` is not wanted any more: its Thread was closed for good.
pub fn forget(session: &str) {
    if let Some(path) = folder().and_then(|folder| path_in(&folder, session)) {
        let _ = std::fs::remove_file(path);
    }
    super::marks::forget(session);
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

/// A test that goes through `save`, `load` and `forget` has a folder of its own for as long as the guard lives, on its own thread.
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
