//! What the first lines of an agent's session files said, kept from one read of the list to the next (`session_heads.json` in Cursio's folder).
//!
//! A list of the sessions of a project opens the head of every file that may be one: up to `HEAD` bytes of a Claude Code, omp or pi file and up to 8 MB of a Codex one, read and parsed
//! line by line. The Sessions card lists the project in front and then every other project that has a tab, and does it again every few minutes, so with a few thousand files that is
//! hundreds of megabytes read for rows that have not changed. A file that has the size and the time of last write that it had when it was read says the same, so the answer is kept
//! under both and a list of a thousand files is a thousand stats.
//!
//! What is kept is never believed more than the file allows: a file that was written to within `RACY` of being read is not kept at all (a file system's clock is coarse, and a file
//! that is being written to can change without its size or its time telling), one whose time or size is not what was kept is read again, and a kept answer that does not read back as
//! what the caller wants is a miss. The file of answers is replaced whole (`atomic_file`), a file that is not whole or says another `PARSER` is no answers, and what no list asked for in
//! `KEPT_DAYS` is let go of. Only the answers of the readers that name themselves are kept: a reader that begins to say more, or says it otherwise, bumps `PARSER`.
//!
//! What a whole file added up to (`sessions::digest`, what a session used and its last words) is kept the same way under a kind of its own, so that the files of a month are not read
//! again after each start.
//!
//! A test builds no index of its own into the lists: `global` is none under `cfg(test)`, and a test that tries a list with one sets it for its thread (`with_index`).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What the kept answers were made by. A reader of a head that begins to say more or says it differently makes it a higher number, and the answers of the lower are not believed.
const PARSER: u32 = 1;

/// How long before it is read a file must have been written to for what it says to be kept.
const RACY: Duration = Duration::from_secs(2);

/// How many days an answer that no list asked for is kept, and the most answers that are kept (the oldest used go first).
const KEPT_DAYS: u64 = 45;
const MOST_KEPT: usize = 60_000;

/// The most of the file of answers that is read: a longer one is not ours.
const MOST_FILE: u64 = 64 << 20;

/// The least time between two writes of the file of answers: a list that read ten new files does not write it ten times.
const SPACED: Duration = Duration::from_secs(10);

/// One kept answer: when the file had been written to and how long it was when it was read, the day it was last used, and what was said of it.
#[derive(Serialize, Deserialize)]
struct Entry {
    #[serde(rename = "m")]
    modified: u64,
    #[serde(rename = "s")]
    size: u64,
    #[serde(rename = "d")]
    day: u64,
    #[serde(rename = "h")]
    head: Value,
}

#[derive(Serialize)]
struct Written<'a> {
    parser: u32,
    entries: &'a HashMap<String, Entry>,
}

#[derive(Deserialize)]
struct Stored {
    parser: u32,
    entries: HashMap<String, Entry>,
}

/// A file as it stands: when it was last written to (nanoseconds since 1970) and how long it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stamp {
    modified: u64,
    size: u64,
}

impl Stamp {
    fn of(path: &Path) -> Option<Stamp> {
        let meta = std::fs::metadata(path).ok()?;
        let nanos = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        Some(Stamp { modified: u64::try_from(nanos).ok()?, size: meta.len() })
    }

    /// Whether the file was written to long enough ago for what it says to be kept.
    fn settled(self, now: SystemTime) -> bool {
        let written = UNIX_EPOCH + Duration::from_nanos(self.modified);
        now.duration_since(written).is_ok_and(|ago| ago >= RACY)
    }
}

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() / 86_400)
}

/// The key of a file's answer: what kind of reader said it, and where the file is. A path that is not text is no key (it is read each time).
fn key_of(kind: &str, path: &Path) -> Option<String> {
    Some(format!("{kind} {}", path.to_str()?))
}

#[derive(Default)]
struct Inner {
    /// None until the file of answers was read.
    entries: Option<HashMap<String, Entry>>,
    /// What was kept since the last write.
    dirty: bool,
    written: Option<Instant>,
    /// A thread waits to write what the spacing held back.
    settling: bool,
}

/// The kept answers, in memory and in the file `file`.
pub struct Index {
    file: PathBuf,
    spaced: Duration,
    inner: Mutex<Inner>,
}

impl Index {
    pub fn new(file: PathBuf) -> Index {
        Index { file, spaced: SPACED, inner: Mutex::default() }
    }

    #[cfg(any(test, test_support))]
    pub fn spaced_by(mut self, spaced: Duration) -> Index {
        self.spaced = spaced;
        self
    }

    fn held(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// How many answers are kept: each head that a list opened is one (a test counts what a list read by it).
    #[cfg(any(test, test_support))]
    pub fn kept_len(&self) -> usize {
        let mut inner = self.held();
        self.loaded(&mut inner).len()
    }

    /// The answers of the file, read once: none when it is not there, not whole, or not of this `PARSER`.
    fn loaded<'a>(&self, inner: &'a mut Inner) -> &'a mut HashMap<String, Entry> {
        inner.entries.get_or_insert_with(|| {
            let kept = std::fs::metadata(&self.file).ok().filter(|meta| meta.len() <= MOST_FILE).and_then(|_| std::fs::read(&self.file).ok());
            kept.and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok()).filter(|read| read.parser == PARSER).map(|read| read.entries).unwrap_or_default()
        })
    }

    /// What `read` says of the file `path`, or what was kept of it when the file is as it was. Only what is said (`Some`) is kept: a file that could not be read is
    /// read again.
    pub fn cached<T: Serialize + DeserializeOwned>(&self, kind: &str, path: &Path, read: impl FnOnce() -> Option<T>) -> Option<T> {
        let (Some(key), Some(stamp)) = (key_of(kind, path), Stamp::of(path)) else { return read() };
        if let Some(kept) = self.kept::<T>(&key, stamp) {
            return Some(kept);
        }
        let head = read()?;
        if stamp.settled(SystemTime::now())
            && let Ok(value) = serde_json::to_value(&head)
        {
            let mut inner = self.held();
            self.loaded(&mut inner).insert(key, Entry { modified: stamp.modified, size: stamp.size, day: today(), head: value });
            inner.dirty = true;
        }
        Some(head)
    }

    fn kept<T: DeserializeOwned>(&self, key: &str, stamp: Stamp) -> Option<T> {
        let mut inner = self.held();
        let mut touched = false;
        let found = {
            let entry = self.loaded(&mut inner).get_mut(key)?;
            if (Stamp { modified: entry.modified, size: entry.size }) != stamp {
                return None;
            }
            let day = today();
            if entry.day != day {
                entry.day = day;
                touched = true;
            }
            serde_json::from_value::<T>(entry.head.clone()).ok()
        };
        if touched {
            inner.dirty = true;
        }
        found
    }

    /// How long until what was kept may be written, when there is something to write: none when there is nothing, zero when it may be now.
    pub fn due_in(&self) -> Option<Duration> {
        let inner = self.held();
        if !inner.dirty {
            return None;
        }
        Some(inner.written.map_or(Duration::ZERO, |at| self.spaced.saturating_sub(at.elapsed())))
    }

    /// Writes what was kept since the last write, when the spacing allows it. The wait for the disk is the caller's: a list is read on a thread of its own.
    pub fn flush(&self) {
        let bytes = {
            let mut inner = self.held();
            if !inner.dirty || inner.written.is_some_and(|at| at.elapsed() < self.spaced) {
                return;
            }
            let today = today();
            let entries = self.loaded(&mut inner);
            entries.retain(|_, entry| today.saturating_sub(entry.day) <= KEPT_DAYS);
            if entries.len() > MOST_KEPT {
                let mut days: Vec<u64> = entries.values().map(|entry| entry.day).collect();
                days.sort_unstable();
                let oldest_kept = days[days.len() - MOST_KEPT];
                entries.retain(|_, entry| entry.day >= oldest_kept);
            }
            let bytes = serde_json::to_vec(&Written { parser: PARSER, entries });
            inner.dirty = false;
            inner.written = Some(Instant::now());
            bytes
        };
        let Ok(bytes) = bytes else { return };
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if crate::atomic_file::write_quick(&self.file, &bytes, crate::atomic_file::PRIVATE).is_err() {
            // Not written: it is tried again with the next list.
            self.held().dirty = true;
        }
    }
}

/// The index of this computer's Cursio folder. None under `cfg(test)`: a test that lists sessions reads the files it made.
fn global() -> Option<&'static Index> {
    static INDEX: OnceLock<Option<Index>> = OnceLock::new();
    INDEX.get_or_init(|| (!cfg!(test)).then(|| Index::new(crate::config::data_dir().join("session_heads.json")))).as_ref()
}

#[cfg(any(test, test_support))]
thread_local! {
    static OF_THE_THREAD: std::cell::RefCell<Option<std::sync::Arc<Index>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `body` with `index` as the index of this thread (a test of a list that is read twice).
#[cfg(any(test, test_support))]
pub fn with_index<T>(index: &std::sync::Arc<Index>, body: impl FnOnce() -> T) -> T {
    OF_THE_THREAD.with(|slot| *slot.borrow_mut() = Some(std::sync::Arc::clone(index)));
    let done = body();
    OF_THE_THREAD.with(|slot| *slot.borrow_mut() = None);
    done
}

/// What `read` says of the session file `path`, from what was kept of it when the file is as it was. `kind` names the reader (`"claude"`, `"codex"`, `"omp"`, `"pi"`).
pub fn cached<T: Serialize + DeserializeOwned>(kind: &str, path: &Path, read: impl FnOnce() -> Option<T>) -> Option<T> {
    #[cfg(any(test, test_support))]
    if let Some(index) = OF_THE_THREAD.with(|slot| slot.borrow().clone()) {
        return index.cached(kind, path, read);
    }
    match global() {
        Some(index) => index.cached(kind, path, read),
        None => read(),
    }
}

/// Writes what lists have kept since, when the spacing allows, and later when it does not: a list that ends inside the spacing of the last write is not left unsaved.
pub fn flush() {
    #[cfg(any(test, test_support))]
    if let Some(index) = OF_THE_THREAD.with(|slot| slot.borrow().clone()) {
        index.flush();
        return;
    }
    let Some(index) = global() else { return };
    match index.due_in() {
        None => {}
        Some(wait) if wait.is_zero() => index.flush(),
        Some(wait) => {
            if std::mem::replace(&mut index.held().settling, true) {
                return;
            }
            let _ = std::thread::Builder::new().name("cursio-head-index".to_string()).spawn(move || {
                std::thread::sleep(wait + Duration::from_millis(50));
                index.held().settling = false;
                index.flush();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-head-index-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A file of `text` that was last written to a day ago.
    fn old_file(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        age(&path);
        path
    }

    fn age(path: &Path) {
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(86_400)).unwrap();
    }

    fn read_of(path: &Path, reads: &AtomicUsize) -> Option<String> {
        reads.fetch_add(1, Ordering::SeqCst);
        std::fs::read_to_string(path).ok().map(|text| text.trim().to_string())
    }

    #[test]
    fn a_file_that_is_as_it_was_is_not_read_again() {
        let dir = folder("same");
        let path = old_file(&dir, "a.jsonl", "first\n");
        let index = Index::new(dir.join("heads.json"));
        let reads = AtomicUsize::new(0);
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(reads.load(Ordering::SeqCst), 1, "the second list was given what the first read");
    }

    #[test]
    fn a_file_that_is_longer_or_was_written_to_since_is_read_again() {
        let dir = folder("changed");
        let path = old_file(&dir, "a.jsonl", "first\n");
        let index = Index::new(dir.join("heads.json"));
        let reads = AtomicUsize::new(0);
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        std::fs::write(&path, "second, and longer\n").unwrap();
        age(&path);
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("second, and longer"));
        // The same length and an older time: the time says it is another file.
        std::fs::write(&path, "SECOND, AND LONGER\n").unwrap();
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400)).unwrap();
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("SECOND, AND LONGER"));
        assert_eq!(reads.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_file_that_was_just_written_to_is_never_kept() {
        let dir = folder("racy");
        let path = dir.join("a.jsonl");
        std::fs::write(&path, "first\n").unwrap();
        let index = Index::new(dir.join("heads.json"));
        let reads = AtomicUsize::new(0);
        for _ in 0..3 {
            assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        }
        assert_eq!(reads.load(Ordering::SeqCst), 3, "a file that may still be written to is read each time");
        assert!(index.due_in().is_none(), "and nothing of it is to be written");
    }

    #[test]
    fn what_could_not_be_read_is_not_kept_and_the_kinds_do_not_mix() {
        let dir = folder("kinds");
        let path = old_file(&dir, "a.jsonl", "first\n");
        let index = Index::new(dir.join("heads.json"));
        let reads = AtomicUsize::new(0);
        assert_eq!(index.cached::<String>("claude", &path, || None), None);
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(index.cached("codex", &path, || Some("another reader".to_string())).as_deref(), Some("another reader"));
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        // A kept answer that is not what the caller reads is a miss, and the file is read.
        assert_eq!(index.cached::<u32>("claude", &path, || Some(7)), Some(7));
    }

    #[test]
    fn the_answers_come_back_from_the_file_and_a_file_that_is_not_whole_is_no_answers() {
        let dir = folder("file");
        let path = old_file(&dir, "a.jsonl", "first\n");
        let file = dir.join("heads.json");
        let reads = AtomicUsize::new(0);
        let index = Index::new(file.clone());
        assert_eq!(index.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        index.flush();
        assert!(file.is_file(), "the answers are written");
        let again = Index::new(file.clone());
        assert_eq!(again.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(reads.load(Ordering::SeqCst), 1, "a new index has the answers of the old one");
        std::fs::write(&file, "{\"parser\":1,\"entries\":{\"claude").unwrap();
        let cut = Index::new(file.clone());
        assert_eq!(cut.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(reads.load(Ordering::SeqCst), 2, "a file that ends in the middle is no answers");
        std::fs::write(&file, "{\"parser\":999,\"entries\":{}}").unwrap();
        let other = Index::new(file);
        assert_eq!(other.cached("claude", &path, || read_of(&path, &reads)).as_deref(), Some("first"));
        assert_eq!(reads.load(Ordering::SeqCst), 3, "the answers of another parser are not believed");
    }

    #[test]
    fn the_file_is_written_when_there_is_something_new_and_the_spacing_allows() {
        let dir = folder("spacing");
        let path = old_file(&dir, "a.jsonl", "first\n");
        let other = old_file(&dir, "b.jsonl", "second\n");
        let index = Index::new(dir.join("heads.json")).spaced_by(Duration::from_secs(3600));
        let reads = AtomicUsize::new(0);
        assert!(index.due_in().is_none(), "nothing was kept");
        index.cached("claude", &path, || read_of(&path, &reads));
        assert_eq!(index.due_in(), Some(Duration::ZERO));
        index.flush();
        assert!(index.due_in().is_none(), "what was kept is written");
        index.cached("claude", &other, || read_of(&other, &reads));
        let wait = index.due_in().expect("something new was kept");
        assert!(wait > Duration::from_secs(3000), "the spacing holds the next write back: {wait:?}");
        index.flush();
        assert!(index.due_in().is_some(), "and a flush inside the spacing writes nothing");
    }
}
