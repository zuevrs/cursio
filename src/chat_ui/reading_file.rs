//! The place that a Thread was read at, kept in a file for the next window. `reading_place` keeps it over a trip to the agent's own screen in the memory of the window, and a window that
//! ends (a restart, an update, a crash, the machine going down) took it with it: the Thread that came back from its session began at its end, and a reader who had gone back to a message
//! of twenty found himself at the end of them.
//!
//! What is kept is where the reader was and no word of what was read: the place is named by hashes (`reading_place::Anchor`: what the message at the top said and what was said before
//! it, or the id of the call that stood there), so that the file cannot give a message back. It is one small file for each Thread, `reading-places/<project>-<session>.json` in Cursio's
//! own folder: the session says which conversation and the project which folder it was read in, so that two projects whose agents say the same id of a session do not read each other's place.
//! A file of another shape or build, of another session or project, a file that is too old and one that cannot be read gives no place: a Thread that begins at its end is what a Thread always did.
//!
//! The window writes it after the list has been still for a moment (`ChatView::place_moved`) and when it quits, takes it away when the reader is back at the end of the Thread, and when
//! the Thread is closed for good (`forget_session`, `Workspace::forget_kept`).

use super::reading_place::Anchor;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What this build writes and reads.
const VERSION: u32 = 1;
/// The most Threads that have a file in the folder: the newest.
pub(crate) const MOST_FILES: usize = 60;
/// The most anchors that a place has: the call that stood at the top, the nearest message and the nearest message of the person.
pub(crate) const MOST_ANCHORS: usize = 3;
/// The most bytes that a file is read of: far over any file that this code wrote.
const READ_AT_MOST: u64 = 16 * 1024;
/// A file that was written longer ago than this is not read: thirty days.
pub(crate) const MOST_AGE_SECS: u64 = 30 * 86_400;
/// The longest id of a session that has a file: the name of the file holds it.
const SESSION_AT_MOST: usize = 200;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    session: String,
    /// A hash of the folder of the Thread, in sixteen hex digits: the same as the name of the file says, and what keeps a project from taking another's place.
    project: String,
    /// When the file was written, in seconds since 1970.
    at: u64,
    places: Vec<Anchor>,
}

/// A hash of the words that is the same in every build and on every machine (FNV-1a).
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3))
}

/// The name of a project in a file: the folder the Thread was begun in, without a slash at its end, as sixteen hex digits.
pub(crate) fn project_of(folder: &str) -> String {
    let folder = folder.trim_end_matches(['/', '\\']);
    format!("{:016x}", fnv(folder))
}

/// Why a file gave no place.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// There is no file for the Thread, which is the usual case and has nothing to say.
    Nothing,
    /// A file that is not wanted.
    Why(&'static str),
}

/// Where the files are: `reading-places/` in Cursio's own folder, beside `open-rows/`. A test has no folder until it gives one (`use_test_dir`), so that the tests of one process never touch the real one.
fn folder() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        Some(crate::config::data_dir().join("reading-places"))
    }
    #[cfg(test)]
    {
        TEST_DIR.with(|slot| slot.borrow().clone())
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

fn name_of(project: &str, session: &str) -> Option<String> {
    let safe = crate::sessions::valid_session_id(session) && session.len() <= SESSION_AT_MOST;
    (safe && project.len() == 16 && project.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| format!("{project}-{session}.json"))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `places` for the Thread of `session` that was read in `folder_of_thread`, or takes the file away when there are none.
pub(crate) fn save(folder_of_thread: &str, session: &str, places: &[Anchor]) -> std::io::Result<()> {
    match folder() {
        Some(folder) => save_in(&folder, &project_of(folder_of_thread), session, places, unix_now(), MOST_FILES),
        None => Ok(()),
    }
}

pub(crate) fn save_in(folder: &Path, project: &str, session: &str, places: &[Anchor], now: u64, most_files: usize) -> std::io::Result<()> {
    let Some(name) = name_of(project, session) else {
        return Ok(());
    };
    let path = folder.join(name);
    if places.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let file = File { version: VERSION, session: session.to_string(), project: project.to_string(), at: now, places: places.iter().take(MOST_ANCHORS).cloned().collect() };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    let new = !path.exists();
    // The window's own thread writes it, once the list has been still: whole or not at all, and not waiting for the disk (`atomic_file::write_quick`).
    atomic_file::write_quick(&path, &bytes, atomic_file::PRIVATE)?;
    if new {
        crate::chat_kept::prune(folder, most_files);
    }
    Ok(())
}

/// What `save` kept for the Thread of `session` in `folder_of_thread`: none for a file that gives none.
pub(crate) fn load(folder_of_thread: &str, session: &str) -> Vec<Anchor> {
    let Some(folder) = folder() else { return Vec::new() };
    match read_in(&folder, &project_of(folder_of_thread), session, unix_now()) {
        Ok(places) => places,
        Err(Left::Nothing) => Vec::new(),
        Err(Left::Why(words)) => {
            crate::window_log::note(words);
            Vec::new()
        }
    }
}

/// The places of the Thread in the file of `folder`, as of the time `now`.
pub(crate) fn read_in(folder: &Path, project: &str, session: &str, now: u64) -> Result<Vec<Anchor>, Left> {
    use std::io::Read as _;
    let path = folder.join(name_of(project, session).ok_or(Left::Nothing)?);
    let opened = std::fs::File::open(&path).map_err(|_| Left::Nothing)?;
    let mut bytes = Vec::new();
    let read = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes);
    let whole = read.is_ok() && bytes.len() as u64 <= READ_AT_MOST;
    let Some(file) = whole.then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        let newer = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64()).is_some_and(|version| version > u64::from(VERSION));
        if newer {
            return Err(Left::Why("the file of a reading place is of a newer build and was left out"));
        }
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Move);
        return Err(Left::Why("the file of a reading place could not be read and was put aside"));
    };
    if file.version != VERSION {
        return Err(Left::Why(if file.version > VERSION { "the file of a reading place is of a newer build and was left out" } else { "the file of a reading place is of an older build and was left out" }));
    }
    if file.session != session || file.project != project {
        return Err(Left::Why("the file of a reading place is of another thread or project and was left out"));
    }
    if now.saturating_sub(file.at) > MOST_AGE_SECS {
        return Err(Left::Why("the file of a reading place is too old and was left out"));
    }
    Ok(file.places.into_iter().take(MOST_ANCHORS).collect())
}

/// The file of one Thread is not wanted: the reader is back at the end of it, or the place was not found in it.
pub(crate) fn forget(folder_of_thread: &str, session: &str) {
    if let Some(folder) = folder() {
        forget_in(&folder, &project_of(folder_of_thread), session);
    }
}

pub(crate) fn forget_in(folder: &Path, project: &str, session: &str) {
    if let Some(name) = name_of(project, session) {
        let _ = std::fs::remove_file(folder.join(name));
    }
}

/// The files of `session` in every project go: its Thread was closed for good.
pub(crate) fn forget_session(session: &str) {
    if let Some(folder) = folder() {
        forget_session_in(&folder, session);
    }
}

pub(crate) fn forget_session_in(folder: &Path, session: &str) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let tail = format!("-{session}.json");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let is_of_session = name.len() == 16 + tail.len() && name.ends_with(&tail) && name[..16].bytes().all(|byte| byte.is_ascii_hexdigit());
        if is_of_session {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
