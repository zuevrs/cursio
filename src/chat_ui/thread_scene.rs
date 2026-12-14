//! The scene that one Thread chose for itself: the choice `This Thread` of the card (`scene_card`). A Thread that chose wears its scene over what its project and the setting say; one that did not
//! follows its project (`backdrops::worn_in`). The choice is kept with the Thread's id (the session its agent told), so it stays with that Thread through a restart and through the agent being
//! resumed, and only the last `MOST` Threads that chose are remembered: the oldest is forgotten when one more chooses, so the file never grows. Only the id is kept, never a word of a conversation.
//!
//! The file is `thread-scenes.json` in the state folder, written whole or not at all (`atomic_file`). What a Thread asks in every frame is a table held in memory, and a person who never chose
//! one has an empty table, which `backdrops::worn_in` tests before it asks any Thread for its id. A choice reads the file again before it writes, so a second Cursio on the same folder does not
//! lose what the first one kept.
//!
//! The thread that draws the window never asks the file anything itself: the first look and each choice go to a thread of the disk's own (`stuck_disk`) and are waited for a blink at the most. Where
//! the file does not answer in that time, a choice is worn at once on what the window knew, and is done to the file when it answers.

use crate::atomic_file;
use crate::chat_ui::process_slot::Slot;
use crate::config::{self, ThreadBackground};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How many Threads keep a choice of their own: the oldest is forgotten when one more is made.
pub const MOST: usize = 200;

/// The longest id that is kept, in bytes. A session id is a short token (a UUID is 36); an id that is longer is no id of an agent's, and keeping it would let one Thread fill the file.
const LONGEST_ID: usize = 200;

const FILE_NAME: &str = "thread-scenes.json";

/// What is kept: the Threads that chose, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// A row that this build cannot read is left out and the rows around it stay (`thread_usage::rows_that_read`).
    #[serde(default, deserialize_with = "crate::thread_usage::rows_that_read")]
    rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Row {
    thread: String,
    /// The word of the setting: one of the five, or a scene's key (`ThreadBackground::word`).
    scene: String,
}

/// Whether `id` is one that a choice can be kept by: there, not long, and with no control character in it.
pub fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID && !id.chars().any(char::is_control)
}

impl Kept {
    /// What the Thread chose, where it did and the word of its row still names a setting (a row is read, never trusted).
    pub fn of(&self, thread: &str) -> Option<ThreadBackground> {
        self.rows.iter().rev().find(|row| row.thread == thread).and_then(|row| ThreadBackground::from_word(&row.scene))
    }

    /// The Thread chooses: a row it had is taken out and its row goes to the end as the newest, and the oldest beyond `MOST` are forgotten. False, and nothing kept, for an id that is no id.
    pub fn choose(&mut self, thread: &str, setting: &ThreadBackground) -> bool {
        if !valid(thread) {
            return false;
        }
        self.rows.retain(|row| row.thread != thread);
        self.rows.push(Row { thread: thread.to_string(), scene: setting.word().to_string() });
        let over = self.rows.len().saturating_sub(MOST);
        self.rows.drain(..over);
        true
    }

    /// The Thread follows its project again: its row is taken out. Whether it had one.
    pub fn forget(&mut self, thread: &str) -> bool {
        let before = self.rows.len();
        self.rows.retain(|row| row.thread != thread);
        self.rows.len() != before
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// What the window wears.
#[derive(Clone)]
struct Held {
    kept: Arc<Kept>,
    /// What was chosen while the file did not answer, in the order it was chosen: already done to `kept`, and done to the file by the next look that it answers (`asked`). None waits where `kept` is
    /// what the file said.
    unwritten: Vec<Edit>,
}

/// The table that every Thread reads, and the folder it is kept in (None: the state folder). None for the table: nothing has been read or chosen yet.
#[cfg(not(test))]
static HELD: Slot<Option<Held>> = Slot::new(None);

#[cfg(test)]
std::thread_local! {
    static HELD: Slot<Option<Held>> = const { Slot::new(None) };
    static FOLDER: Slot<Option<PathBuf>> = const { Slot::new(None) };
}

fn held() -> Option<Held> {
    #[cfg(not(test))]
    let held = HELD.get();
    #[cfg(test)]
    let held = HELD.with(Slot::get);
    held
}

fn hold(held: Held) {
    #[cfg(not(test))]
    HELD.set(Some(held));
    #[cfg(test)]
    HELD.with(|slot| slot.set(Some(held)));
}

/// A test keeps its Threads' choices in a folder of its own and reads them afresh.
#[cfg(test)]
pub fn use_folder(folder: Option<&Path>) {
    FOLDER.with(|slot| slot.set(folder.map(Path::to_path_buf)));
    HELD.with(|slot| slot.set(None));
}

fn file() -> PathBuf {
    #[cfg(test)]
    if let Some(folder) = FOLDER.with(Slot::get) {
        return folder.join(FILE_NAME);
    }
    config::data_dir().join(FILE_NAME)
}

/// What the file says now: nothing where it is not there or does not read.
fn read(path: &Path) -> Kept {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok()).unwrap_or_default()
}

/// The table, read from the file the first time it is asked for. It is asked in every frame (`any`), so the first look at the file is made on a thread of its own and waited for a blink at the most
/// (`stuck_disk::looked_in`): a state folder on a disk that does not answer would hold the first frame of a Thread for half a minute. Until the file has answered nobody has chosen a scene (but for the
/// Threads that chose meanwhile, `change`), and what the file says is not held, so the next frame asks again; the look that it answers also does to the file what was chosen meanwhile.
fn table() -> Arc<Kept> {
    let worn = match held() {
        Some(Held { kept, unwritten }) if unwritten.is_empty() => return kept,
        worn => worn,
    };
    let unwritten = worn.as_ref().map(|worn| worn.unwritten.clone()).unwrap_or_default();
    let Some(Pressed { kept, written }) = asked(unwritten, None) else {
        return worn.map_or_else(|| Arc::new(Kept::default()), |worn| worn.kept);
    };
    if let Err(error) = written {
        eprintln!("cursio: could not keep the scene of a Thread: {}", crate::io_words::why(&error));
    }
    let kept = Arc::new(kept);
    hold(Held { kept: kept.clone(), unwritten: Vec::new() });
    kept
}

/// One look at the file, on a thread of the disk's own and waited for a blink (`stuck_disk::looked_in`): it is read, `unwritten` (what was chosen while it did not answer) and `edit` are done to what it
/// says, and it is written where that changed it. None where the folder did not answer in that time; a look that went out and is only late carries on, and does it all when the folder answers.
fn asked(unwritten: Vec<Edit>, edit: Option<Edit>) -> Option<Pressed> {
    let path = file();
    let (at, edits) = (path.clone(), unwritten.into_iter().chain(edit).collect::<Vec<_>>());
    crate::stuck_disk::looked_in("thread_scene", &path, move || press(&at, &edits))
}

/// Whether any Thread chose a scene for itself: what `backdrops::worn_in` asks before it asks a Thread for its id, so that a person who never chose one spends nothing in a frame.
pub fn any() -> bool {
    !table().is_empty()
}

/// What the Thread with this id chose for itself, if it did.
pub fn of(thread: &str) -> Option<ThreadBackground> {
    table().of(thread)
}

/// The Thread chooses `setting` for itself. The table in memory has it at once, and the file is written whole or not at all; a file that cannot be written leaves the choice worn until the window
/// is closed, and says why.
pub fn choose(thread: &str, setting: &ThreadBackground) -> std::io::Result<()> {
    change(Edit::Choose(thread.to_string(), setting.clone()))
}

/// The Thread follows its project again.
pub fn forget(thread: &str) -> std::io::Result<()> {
    change(Edit::Forget(thread.to_string()))
}

/// What a choice does to a table: it is done to the one in the file and, where the file does not answer, to the one the window has.
#[derive(Clone)]
enum Edit {
    Choose(String, ThreadBackground),
    Forget(String),
}

impl Edit {
    /// Whether it changed anything.
    fn apply(&self, kept: &mut Kept) -> bool {
        match self {
            Edit::Choose(thread, setting) => kept.choose(thread, setting),
            Edit::Forget(thread) => kept.forget(thread),
        }
    }
}

/// What a choice left in the file: the table it says now, and whether it could be written.
struct Pressed {
    kept: Kept,
    written: std::io::Result<()>,
}

/// All that a choice does to the file, on the thread that asks the folder for it: reads what it says now (a second Cursio may have kept a choice since this one read it), does `edits` to that, in
/// order, and writes it. A table that did not change is not written.
fn press(path: &Path, edits: &[Edit]) -> Pressed {
    let mut kept = read(path);
    let mut changed = false;
    for edit in edits {
        changed |= edit.apply(&mut kept);
    }
    let written = if changed { write(path, &kept) } else { Ok(()) };
    Pressed { kept, written }
}

fn write(path: &Path, kept: &Kept) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(kept).map_err(std::io::Error::other)?;
    // A file that is there and is not what a write leaves (a crash cut it, a hand edit) is the whole of what was kept; it is set aside as `.bad` before this one takes its place.
    atomic_file::keep_what_cannot_be_read::<Kept>(path);
    atomic_file::write_quick(path, &bytes, atomic_file::Mode::Usual)
}

/// A choice. The file is read, changed and written on a thread of the disk's own and waited for a blink (`asked`), and what it says then is what the window wears. Where the file does not answer in that
/// time (a folder on a disk that is gone holds a read for half a minute, and the press was held with it), the choice is done to the table that the window has and worn at once; nothing is written by the
/// press, and the choice waits, with the others that were made meanwhile, until a look at the file is answered (`table`).
fn change(edit: Edit) -> std::io::Result<()> {
    let waiting = held().map(|held| held.unwritten).unwrap_or_default();
    match asked(waiting.clone(), Some(edit.clone())) {
        Some(Pressed { kept, written }) => {
            hold(Held { kept: Arc::new(kept), unwritten: Vec::new() });
            written
        }
        None => {
            let mut worn = held().map_or_else(Kept::default, |held| (*held.kept).clone());
            edit.apply(&mut worn);
            hold(Held { kept: Arc::new(worn), unwritten: [waiting, vec![edit]].concat() });
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "thread_scene_tests.rs"]
mod tests;
