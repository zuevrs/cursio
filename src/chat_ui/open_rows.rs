//! The rows of a Thread that the person opened (a call, a helper's strip, a thought), kept in a file of its session so that the Thread, opened again after a restart, has them open as he left it.
//! The window held them in its own memory (`ChatView::flipped`) and a restart shut them all.
//!
//! What is kept is which rows, by what the conversation says of each and not by their place: a conversation that is told again from the session has the same calls and thoughts, and other rows
//! between them (the window's own notes, the end of each turn), so the place of a row is not the same (`reading_place` has the same trouble with the messages). A call is named by its id and a thought by
//! a hash of its words. A row that is at work is never kept: it was open to be watched as it went, and a restart does not leave it at work. What is kept is the person's own choice, and
//! no more than the last `MOST_ROWS` rows of a Thread; the folder keeps the newest `MOST_FILES` Threads, and the file of a Thread that is closed for good goes with it (`forget`).
//!
//! The file says which session it belongs to twice (its name and its text), when it was written and how the Thread was set (`Rest`): a row that a press turned over from what is usual
//! for it is kept as a turn, and where the settings that say what is open at rest are other now (a command's output, a change's diff), the turn would be the other way. A file of another shape
//! or build, of another session, one that is too old and one that cannot be read gives no row, as the files of `chat::kept_notes` do: a row that is shut is a small loss.

use super::*;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What this build writes and reads.
const VERSION: u32 = 1;
/// The most rows that are kept for a Thread: the last ones.
pub(crate) const MOST_ROWS: usize = 40;
/// The most Threads that have a file in the folder: the newest.
pub(crate) const MOST_FILES: usize = 30;
/// The most bytes that a file is read of: a name is a call's id or a hash, and an id may be long, so this is over any file that this code wrote.
const READ_AT_MOST: u64 = 512 * 1024;
/// The longest name of a row that is kept, in bytes: the id of a call that is longer is no id that a session would tell again.
const NAME_AT_MOST: usize = 256;
/// A file that was written longer ago than this is not read: ninety days.
pub(crate) const MOST_AGE_SECS: u64 = 90 * 86_400;

/// What was usual for the rows when they were opened: whether a change's diff and a command's output are open at rest (`Calls::opens_diffs`, `opens_output`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Rest {
    pub diffs: bool,
    pub output: bool,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    session: String,
    /// When the file was written, in seconds since 1970.
    at: u64,
    rest: Rest,
    rows: Vec<String>,
}

/// A hash of some words that is the same in every build (FNV-1a), so that a thought is found again by what it said.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3))
}

/// How the row `item` is named in the file, where it can be kept open: a call by its id, a thought by what it said. Nothing for a row that has no id (nothing could find it again) and for the rest.
pub(crate) fn name_of(item: &Item) -> Option<String> {
    match item {
        Item::Tool(tool) if !tool.id.is_empty() && tool.id.len() <= NAME_AT_MOST => Some(format!("call:{}", tool.id)),
        Item::Thought(text) if !text.trim().is_empty() => Some(format!("thought:{:016x}", fnv(text.trim()))),
        _ => None,
    }
}

/// The key under which the window keeps what was done to the row at `ix` (`ChatView::flipped`), for a row that `name_of` names.
fn key_of(item: &Item, ix: usize) -> Option<String> {
    match item {
        Item::Tool(_) => Some(format!("tool-{ix}")),
        Item::Thought(_) => Some(format!("thought-{ix}")),
        _ => None,
    }
}

/// Whether a press on the row with this key is one that is kept.
pub(crate) fn is_kept_key(key: &str) -> bool {
    key.starts_with("tool-") || key.starts_with("thought-")
}

/// The rows to keep for a Thread, by name: those of `flipped` that stand in `items` and are not `at_work` (the place of the row is what is asked), the last `MOST_ROWS` of them, in the order of the Thread.
pub(crate) fn rows_to_keep(items: &[Item], flipped: &HashSet<String>, at_work: impl Fn(usize) -> bool) -> Vec<String> {
    let mut rows: Vec<String> = items
        .iter()
        .enumerate()
        .filter(|(ix, item)| key_of(item, *ix).is_some_and(|key| flipped.contains(&key)) && !at_work(*ix))
        .filter_map(|(_, item)| name_of(item))
        .collect();
    let from = rows.len().saturating_sub(MOST_ROWS);
    rows.drain(..from);
    rows
}

/// The keys of the rows of `items` that the `names` of a file say were open: each row that is named, wherever it stands in the conversation as it is told now.
pub(crate) fn keys_for(items: &[Item], names: &[String]) -> Vec<String> {
    let wanted: HashSet<&str> = names.iter().map(String::as_str).collect();
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| name_of(item).is_some_and(|name| wanted.contains(name.as_str())))
        .filter_map(|(ix, item)| key_of(item, ix))
        .collect()
}

/// Why a file gave no rows.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// There is no file for the session, which is the usual case and has nothing to say.
    Nothing,
    /// A file that is not wanted.
    Why(&'static str),
}

/// Where the files are: `open-rows/` in Cursio's own folder, beside `kept-notes/`. A test has no folder until it gives one (`use_test_dir`, or `save_in` and `read_in` with a folder of its own), so that the tests of one process never touch the real one.
fn folder() -> Option<PathBuf> {
    #[cfg(not(test))]
    {
        Some(crate::config::data_dir().join("open-rows"))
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

fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.json")))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `rows` for the Thread whose session is `session`, and takes the file away when there are none (the last row that was open is shut).
pub(crate) fn save(session: &str, rows: &[String], rest: Rest) -> std::io::Result<()> {
    match folder() {
        Some(folder) => save_in(&folder, session, rows, rest, unix_now(), MOST_FILES),
        None => Ok(()),
    }
}

pub(crate) fn save_in(folder: &Path, session: &str, rows: &[String], rest: Rest, now: u64, most_files: usize) -> std::io::Result<()> {
    let Some(path) = path_in(folder, session) else {
        return Ok(());
    };
    if rows.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let from = rows.len().saturating_sub(MOST_ROWS);
    let file = File { version: VERSION, session: session.to_string(), at: now, rest, rows: rows[from..].to_vec() };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    let new = !path.exists();
    // The window's own thread writes it, each time that a row is opened or shut: whole or not at all, and not waiting for the disk (`atomic_file::write_quick`).
    atomic_file::write_quick(&path, &bytes, atomic_file::PRIVATE)?;
    if new {
        crate::chat_kept::prune(folder, most_files);
    }
    Ok(())
}

/// What `save` kept for `session` when the Thread was set as `rest` says now: none for a file that gives none.
pub(crate) fn load(session: &str, rest: Rest) -> Vec<String> {
    let Some(folder) = folder() else { return Vec::new() };
    match read_in(&folder, session, rest, unix_now()) {
        Ok(rows) => rows,
        Err(Left::Nothing) => Vec::new(),
        Err(Left::Why(words)) => {
            crate::window_log::note(words);
            Vec::new()
        }
    }
}

/// The rows of `session` in the file of `folder`, as of the time `now` and the way the Thread is set now.
pub(crate) fn read_in(folder: &Path, session: &str, rest: Rest, now: u64) -> Result<Vec<String>, Left> {
    use std::io::Read as _;
    let path = path_in(folder, session).ok_or(Left::Nothing)?;
    let opened = std::fs::File::open(&path).map_err(|_| Left::Nothing)?;
    let mut bytes = Vec::new();
    let read = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes);
    let whole = read.is_ok() && bytes.len() as u64 <= READ_AT_MOST;
    let Some(file) = whole.then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        let newer = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64()).is_some_and(|version| version > u64::from(VERSION));
        if newer {
            return Err(Left::Why("the file of open rows is of a newer build and was left out"));
        }
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Move);
        return Err(Left::Why("the file of open rows could not be read and was put aside"));
    };
    if file.version != VERSION {
        return Err(Left::Why(if file.version > VERSION { "the file of open rows is of a newer build and was left out" } else { "the file of open rows is of an older build and was left out" }));
    }
    if file.session != session {
        return Err(Left::Why("the file of open rows is of another session and was left out"));
    }
    if now.saturating_sub(file.at) > MOST_AGE_SECS {
        return Err(Left::Why("the file of open rows is too old and was left out"));
    }
    // What was a press at one setting of what is open at rest is another press at the other: those rows are left shut.
    if file.rest != rest {
        return Err(Left::Nothing);
    }
    Ok(file.rows.into_iter().filter(|name| name.len() <= NAME_AT_MOST + 16).take(MOST_ROWS).collect())
}

/// The file of `session` is not wanted any more: its Thread was closed for good.
pub(crate) fn forget(session: &str) {
    if let Some(folder) = folder() {
        forget_in(&folder, session);
    }
}

pub(crate) fn forget_in(folder: &Path, session: &str) {
    if let Some(path) = path_in(folder, session) {
        let _ = std::fs::remove_file(path);
    }
}

impl ChatView {
    /// What was usual for the rows now: whether the settings open a change's diff or a command's output at rest.
    fn open_rows_rest(&self) -> Rest {
        Rest { diffs: self.calls.opens_diffs(), output: self.calls.opens_output() }
    }

    /// Whether the row at `ix` of the Thread is at work, as the window reads it: a call that has not ended (a helper as its card reads it), the thought that is being thought.
    fn row_at_work(&self, log: &crate::chat::ChatLog, ix: usize) -> bool {
        match log.items.get(ix) {
            Some(Item::Tool(tool)) => {
                let state = self.tree.state(&log.items, ix);
                let state = if subagent_card::is_a_card_call(tool) { subagent_card::lifecycle_state(&log.items, &self.tree, ix, state) } else { state };
                state == ToolState::Running
            }
            Some(Item::Thought(_)) => log.working.is_some() && ix + 1 == log.items.len(),
            _ => false,
        }
    }

    /// Files the rows of the Thread that are open, after a press on one of its rows (`toggle`): the Thread has a session by then, or there is nowhere to put them.
    pub(super) fn keep_open_rows(&self, cx: &App) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(session) = log.session.as_deref().filter(|session| !session.is_empty()) else { return };
        let rows = rows_to_keep(&log.items, &self.flipped, |ix| self.row_at_work(log, ix));
        if let Err(error) = save(session, &rows, self.open_rows_rest()) {
            eprintln!("cursio: the rows that were open in a Thread could not be kept: {}", crate::io_words::why(&error));
        }
    }

    /// The rows that an earlier window kept open for this Thread's session are opened once the conversation is told again from it (`Event::Resumed`: until then there are no rows to find them
    /// among), and are not opened again: the person's later presses are his. A Thread that began again forgets that it was read (`began_again`), and gets its rows once more.
    pub(super) fn open_rows_restore(&mut self, cx: &mut Context<Self>) {
        let rest = self.open_rows_rest();
        let Some((session, keys)) = self.terminal.read(cx).chat().and_then(|log| {
            let session = log.session.clone().filter(|session| !session.is_empty())?;
            log.resumed.filter(|(loaded, _)| *loaded)?;
            (self.open_rows_read.as_deref() != Some(session.as_str())).then(|| {
                let names = load(&session, rest);
                let keys = keys_for(&log.items, &names);
                (session, keys)
            })
        }) else {
            return;
        };
        self.open_rows_read = Some(session);
        if keys.is_empty() {
            return;
        }
        self.flipped.extend(keys);
        // A list that was built before the rows were opened is set again, as it is when the way that the calls are set in changes (`set_calls`).
        if !self.rows.is_empty() {
            self.set_rows_again(cx);
        }
        cx.notify();
    }

    /// The Thread began again, so what was opened is shut and what a file kept is to be read again.
    pub(super) fn began_again(&mut self) {
        self.open_rows_read = None;
    }
}
