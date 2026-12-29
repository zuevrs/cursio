//! What stands above the agent's own session in a Thread that went on with another agent (`fix176_thread_across_agents`, t4).
//!
//! A Thread goes on with another agent in the same pane (`Workspace::continue_in_place`): the new agent is a new session, which holds only the
//! pointer to the brief and what it says after it. The old rows (what the first agent said, the quiet `Continued with Codex` between the two,
//! the card of what was carried) are the window's own and lived in memory only, so a trip to the agent's own screen and back, or a window that
//! is opened again, showed the Thread from the new agent's pointer on (c58_08: the rows of Claude Code and Codex were gone).
//!
//! They are kept in a file of their own, one for each session that a switch began, in `kept/` under Cursio's own folder, and put above the
//! session again whenever it is told from its beginning (`Terminal::put_above_again`). The file says which session it belongs to, twice (its name and
//! its text): a file of another session, or one this build does not read, is no file, and the Thread shows what the agent's own session holds,
//! as it did before this. Nothing here touches a window, so the headless session server compiles it too.
//!
//! The numbers (why each): a long day with three agents is some hundreds of rows and about 200 KB, so `MOST_ROWS` of 2,000 is several days
//! of one Thread, and `MOST_BYTES` of 4 MiB stops a pasted log from filling the folder; what is over them is the OLDEST rows (the newest are
//! the context that the person comes back for), and the Thread says so in one quiet line at its top (`CUT_NOTE`). The folder keeps
//! `MOST_FILES` files, the newest by their time: a Thread that nobody went back to for that many others is closed for good.

use crate::chat::{How, Item};
use crate::handoff::back::Visit;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The most rows of a file: the newest ones.
pub const MOST_ROWS: usize = 2_000;
/// The most bytes of words in the rows of a file (the words of each row, added together): the newest rows that fit.
pub const MOST_BYTES: usize = 4 * 1024 * 1024;
/// The most files in the folder: the newest are kept.
pub const MOST_FILES: usize = 200;
/// The most sessions that a file says its rows carry: a Thread that was continued that many times was not made by hand, and the newest are the ones that a list could offer.
pub const MOST_CARRIED: usize = 64;
/// The most bytes that a file is read of: what is over it was not written by this code.
const READ_AT_MOST: u64 = 2 * MOST_BYTES as u64 + 1024 * 1024;
/// What this build writes and reads.
const VERSION: u32 = 1;
/// The line at the top of what is left of a Thread whose oldest rows were cut by the caps.
pub const CUT_NOTE: &str = "Earlier messages of this Thread are left out";

/// What the window keeps of the part of a Thread that stands above the agent's own session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// The title the Thread had when it went on: the first agent's own or the one a person typed, which no agent after it takes away
    /// (`Terminal::title`), and none for a Thread that had no title yet.
    pub title: Option<String>,
    /// The words that go first in the person's next message where the switch did not say the pointer to the brief at once (`workspace::quiet_switch`),
    /// kept so that a window that is closed before that message still tells the new agent where its work came from.
    pub pointer: Option<String>,
    /// The name that the agent that went on told before the person had said a word to it, and the window let go of (`Across::stale`, `Terminal::takes_title`): kept so that a
    /// window that is opened again lets it go of too when the session is told from its beginning, and the tab does not go from the name it wears to the name of an older session.
    pub stale: Option<String>,
    /// The rows, each with the agent that said it (`ChatLog::put_by`): the earlier agents' words and the notes between them.
    pub rows: Vec<(Item, String)>,
    /// The sessions whose whole talk the rows carry, the oldest first: the ones the Thread was continued from (`Terminal::carries_sessions`). A list of earlier
    /// sessions does not offer them while the Thread is open, as it has what they said already, and offers them again when it is closed. Empty in a file that an
    /// earlier build wrote (`handoff::sessions_before` reads them out of the pointers among the rows then).
    pub carried: Vec<String>,
}

impl Kept {
    /// Nothing is in it that is worth a file.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The rows with each card told once. A Thread that a build of 2026-11-04 or 2026-11-05 filed has the card of a hop twice when the agent said a note
    /// once it was up (`ChatLog::apply` looked for the card only in the last row, fix202): the pointer row that is the same words as the nearest message
    /// of the person's side before it is that card put in again, and is left out. A pointer that differs is another hop, and nothing else is touched.
    pub fn without_repeated_cards(mut self) -> Kept {
        let mut nearest: Option<String> = None;
        self.rows.retain(|(item, _)| {
            let Item::User { text, queued: false, .. } = item else { return true };
            let repeated = nearest.as_deref() == Some(text.as_str()) && crate::handoff::carried_from(text).is_some();
            nearest = Some(text.clone());
            !repeated
        });
        self
    }

    /// What the caps leave: the newest rows that are within `MOST_ROWS` and `MOST_BYTES`, with `CUT_NOTE` before them when some were cut.
    pub fn capped(&self) -> Kept {
        self.capped_to(MOST_ROWS, MOST_BYTES)
    }

    fn capped_to(&self, rows: usize, bytes: usize) -> Kept {
        let mut left = bytes;
        let mut keep = 0;
        for (item, _) in self.rows.iter().rev().take(rows) {
            let size = Mirror::of(item).map_or(0, |mirror| mirror.size());
            if size > left {
                break;
            }
            left -= size;
            keep += 1;
        }
        let from = self.rows.len() - keep;
        let mut out = Vec::with_capacity(keep + 1);
        if from > 0 {
            let by = self.rows.get(from).map(|(_, by)| by.clone()).unwrap_or_default();
            out.push((Item::Note { text: CUT_NOTE.to_string(), bad: false }, by));
        }
        out.extend(self.rows[from..].iter().cloned());
        Kept { title: self.title.clone(), pointer: self.pointer.clone(), stale: self.stale.clone(), rows: out, carried: self.carried.clone() }
    }
}

/// The ids of sessions that are worth a place in a file: each one that can be a session's id (`sessions::valid_session_id`, and no longer than a name is), once,
/// the newest `MOST_CARRIED` of them. What a file says of them is read by lists that offer sessions, so a word that is no id is none.
pub fn clean_carried(ids: &[String]) -> Vec<String> {
    let mut clean: Vec<String> = Vec::new();
    for id in ids {
        if crate::sessions::valid_session_id(id) && id.len() <= 200 && !clean.contains(id) {
            clean.push(id.clone());
        }
    }
    let over = clean.len().saturating_sub(MOST_CARRIED);
    clean.drain(..over);
    clean
}

/// The rows that a switch keeps (`chat_restart::seeded`) in the words of a file. A row of another kind is not kept: a tool, a thought, a plan
/// and a question belong to the session that made them, and what an undo said (`Item::Undone`) has checkpoints that are not worth a file.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Mirror {
    User {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
    Said {
        text: String,
    },
    Footer {
        how: How,
        words: String,
        secs: u64,
    },
    Note {
        text: String,
    },
    Checkpoint {
        turn: u32,
        scope: String,
        root: String,
        files: usize,
    },
    /// What an undo said. The way back that it held (`around`: the two checkpoints that taking the undo back needs) is not kept: after a file it is
    /// the line of words that says what was done, as it is for an undo that was taken back.
    Undone {
        turn: u32,
        scope: String,
        again: bool,
        words: String,
        root: String,
    },
}

impl Mirror {
    fn of(item: &Item) -> Option<Mirror> {
        Some(match item {
            Item::User { text, queued: false, files } => Mirror::User { text: text.clone(), files: files.clone() },
            Item::Said(text) => Mirror::Said { text: text.clone() },
            Item::Footer { how, words, secs } => Mirror::Footer { how: *how, words: words.clone(), secs: *secs },
            Item::Note { text, bad: false } => Mirror::Note { text: text.clone() },
            // What a helper reported is kept as the quiet line it was before the report had a row: the helper's pane is no pane of a window that
            // reads the file later, so the name is only words there (a report of a failure was never kept, as the red note of it never was).
            // Keyed task rows are restored only after checking the original conversation and its grants.
            Item::Report { name, state, said, task_key: None, .. } if *state != crate::wire::AgentState::Error => {
                Mirror::Note { text: crate::manager::wake_note(name, *state, Some(said))? }
            }
            Item::Checkpoint { turn, scope, root, files } => Mirror::Checkpoint { turn: *turn, scope: scope.clone(), root: root.clone(), files: *files },
            Item::Undone { turn, scope, again, words, root, .. } => {
                Mirror::Undone { turn: *turn, scope: scope.clone(), again: *again, words: words.clone(), root: root.clone() }
            }
            _ => return None,
        })
    }

    fn into_item(self) -> Item {
        match self {
            Mirror::User { text, files } => Item::User { text, queued: false, files },
            Mirror::Said { text } => Item::Said(text),
            Mirror::Footer { how, words, secs } => Item::Footer { how, words, secs },
            Mirror::Note { text } => Item::Note { text, bad: false },
            Mirror::Checkpoint { turn, scope, root, files } => Item::Checkpoint { turn, scope, root, files },
            Mirror::Undone { turn, scope, again, words, root } => Item::Undone { turn, scope, again, words, root, around: None },
        }
    }

    /// The bytes of words that the row holds, which is what the cap counts.
    fn size(&self) -> usize {
        match self {
            Mirror::User { text, files } => text.len() + files.iter().map(String::len).sum::<usize>(),
            Mirror::Said { text } | Mirror::Note { text } => text.len(),
            Mirror::Footer { words, .. } => words.len(),
            Mirror::Checkpoint { scope, root, .. } => scope.len() + root.len(),
            Mirror::Undone { scope, words, root, .. } => scope.len() + words.len() + root.len(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Row {
    by: String,
    #[serde(flatten)]
    item: Mirror,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    /// The session that the rows are above: the file's name says it too.
    session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pointer: Option<String>,
    /// Absent in a file that an earlier build wrote (it reads as none), and ignored by a build that does not know it: the version is the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stale: Option<String>,
    /// The sessions whose talk the rows carry. Absent in a file that an earlier build wrote (it reads as none), and ignored by a build that does not know it: the version is the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    carried: Vec<String>,
    /// The stays of the agents that were in the Thread, each as it left (`handoff::back`): what a return to one of them is made from. Absent in a file that an earlier build wrote (it reads as
    /// none), and ignored by a build that does not know it: the version is the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    visits: Vec<Visit>,
    rows: Vec<Row>,
}

/// Where the files are: `kept/` in Cursio's own folder.
fn folder() -> PathBuf {
    crate::config::data_dir().join("kept")
}

/// The file of a session, when the id is one that can be a name of a file (`sessions::valid_session_id`, and no longer than a name is).
fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.json")))
}

/// Keeps `kept` for the Thread whose session is `session`, within the caps, and lets the oldest files of the folder go beyond `MOST_FILES`.
/// Nothing is made for rows that are none, nor for an id that is not a name of a file.
/// Built for the tests alone: the window keeps the stays beside the rows (`save_with_visits`).
#[cfg(any(test, test_support))]
pub fn save(session: &str, kept: &Kept) -> std::io::Result<()> {
    save_in(&folder(), session, kept, MOST_FILES)
}

/// `save`, with the stays of the agents that were in the Thread (`handoff::back::Visits`) beside the rows.
pub fn save_with_visits(session: &str, kept: &Kept, visits: &[Visit]) -> std::io::Result<()> {
    save_in_with(&folder(), session, kept, visits, MOST_FILES)
}

#[cfg(any(test, test_support))]
fn save_in(folder: &Path, session: &str, kept: &Kept, most_files: usize) -> std::io::Result<()> {
    save_in_with(folder, session, kept, &[], most_files)
}

fn save_in_with(folder: &Path, session: &str, kept: &Kept, visits: &[Visit], most_files: usize) -> std::io::Result<()> {
    let Some(path) = path_in(folder, session) else {
        return Ok(());
    };
    let kept = kept.capped();
    if kept.is_empty() {
        return Ok(());
    }
    let file = File {
        version: VERSION,
        session: session.to_string(),
        title: kept.title.clone(),
        pointer: kept.pointer.clone(),
        stale: kept.stale.clone(),
        carried: clean_carried(&kept.carried),
        visits: visits.to_vec(),
        rows: kept.rows.iter().filter_map(|(item, by)| Some(Row { by: by.clone(), item: Mirror::of(item)? })).collect(),
    };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    // The window's own thread writes it, once for a switch: whole or not at all, and not waiting for the disk (`atomic_file::write_quick`).
    crate::atomic_file::write_quick(&path, &bytes, crate::atomic_file::PRIVATE)?;
    prune(folder, most_files);
    Ok(())
}

/// What `save` kept for `session`, or none: no file, a file of another session or another version, one that is not a file of this kind. A file
/// that cannot be read is put aside (`atomic_file::set_aside`) so that the one that comes next does not take it with whatever it held.
pub fn load(session: &str) -> Option<Kept> {
    load_in(&folder(), session)
}

/// `load`, with the stays that the file holds beside the rows (`save_with_visits`): none in a file that an earlier build wrote.
pub fn load_with_visits(session: &str) -> Option<(Kept, Vec<Visit>)> {
    load_in_with(&folder(), session)
}

fn load_in(folder: &Path, session: &str) -> Option<Kept> {
    load_in_with(folder, session).map(|(kept, _)| kept)
}

fn load_in_with(folder: &Path, session: &str) -> Option<(Kept, Vec<Visit>)> {
    let path = path_in(folder, session)?;
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let opened = std::fs::File::open(&path).ok()?;
    opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes).ok()?;
    let too_big = bytes.len() as u64 > READ_AT_MOST;
    let Some(file) = (!too_big).then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        // A file of a newer build says so in its version and is left as it is; one that is no file of this kind is kept beside itself.
        let newer = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|value| value.get("version")?.as_u64()).is_some_and(|version| version > u64::from(VERSION));
        if !newer {
            let _ = crate::atomic_file::set_aside(&path, crate::atomic_file::Aside::Move);
        }
        return None;
    };
    if file.version != VERSION || file.session != session {
        return None;
    }
    let carried = clean_carried(&file.carried);
    let visits = file.visits;
    let kept = Kept { title: file.title, pointer: file.pointer, stale: file.stale, rows: file.rows.into_iter().map(|row| (row.item.into_item(), row.by)).collect(), carried }.without_repeated_cards();
    (!kept.is_empty()).then(|| (kept.capped(), visits))
}

/// The file of `session` is not wanted any more: its Thread was closed for good.
pub fn forget(session: &str) {
    if let Some(path) = path_in(&folder(), session) {
        let _ = std::fs::remove_file(path);
    }
}

/// The files beyond the newest `most`, by their time, go. A folder that cannot be read has nothing taken from it.
pub fn prune(folder: &Path, most: usize) {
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
mod tests;
#[cfg(test)]
mod secret_tests;
#[cfg(test)]
mod carried_tests;
