//! What a person did with the findings of a Thread's reviews: put one away, rated it, or told the Thread's agent to fix it.
//!
//! A finding is told by the turn it is of and by `Finding::key`, not by the card it was read from, so that a later review of the same turn that finds the same thing does not bring back what was put
//! away or rated down. What was put away or rated is kept in a small file of the session on this computer, beside the cards of the reviews (`kept`), and goes nowhere else: a rating is for the person's
//! own reading of what the reviewers were worth, and nothing here is sent to any service. A finding that was only told to the agent is kept for the length of the window and no longer.
//!
//! The file follows `kept`'s rules: it says which session it belongs to twice (its name and its text) and when it was written, one of another shape, build or session, one that is too old and one that
//! cannot be read gives no marks, and a person's marks that are lost are a small loss beside marks that stand on another Thread's findings.

use super::kept;
use super::verdicts::TurnKey;
use crate::atomic_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What this build writes and reads.
const VERSION: u32 = 1;
/// The most marks a Thread keeps: the oldest go first. A person who puts away more findings than this has long stopped being shown the first of them.
pub const MOST_MARKS: usize = 600;
/// The most bytes that a file is read of: a mark is under a hundred bytes of JSON, so this is far over any file this code wrote.
const READ_AT_MOST: u64 = 256 * 1024;
/// A file that was written longer ago than this is not read: ninety days, as the cards of the reviews are.
pub const MOST_AGE_SECS: u64 = 90 * 86_400;

/// What a person thinks of a finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rate {
    Up,
    Down,
}

/// What was done with one finding of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub turn: TurnKey,
    /// `Finding::key` of the finding.
    pub finding: u64,
    /// It was put away, by `Dismiss` or by a thumb down: it is not shown again.
    #[serde(default)]
    pub away: bool,
    #[serde(default)]
    pub rate: Option<Rate>,
    /// The agent was told to fix it, in this window. It is not kept.
    #[serde(skip)]
    pub sent: bool,
}

impl Mark {
    /// Whether this is something that a file keeps: a finding that was only told to the agent is not.
    fn is_kept(&self) -> bool {
        self.away || self.rate.is_some()
    }
}

/// The marks of one Thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    list: Vec<Mark>,
}

impl Marks {
    /// What was done with the finding `finding` of the turn `turn`, when anything was.
    pub fn of(&self, turn: TurnKey, finding: u64) -> Option<Mark> {
        self.list.iter().find(|mark| mark.turn == turn && mark.finding == finding).copied()
    }

    /// Whether the finding was put away: it is not shown.
    pub fn is_away(&self, turn: TurnKey, finding: u64) -> bool {
        self.of(turn, finding).is_some_and(|mark| mark.away)
    }

    /// The mark of the finding, made when there is none yet. The oldest go when there are more than `MOST_MARKS`.
    fn touch(&mut self, turn: TurnKey, finding: u64) -> &mut Mark {
        let at = match self.list.iter().position(|mark| mark.turn == turn && mark.finding == finding) {
            Some(at) => at,
            None => {
                if self.list.len() >= MOST_MARKS {
                    self.list.remove(0);
                }
                self.list.push(Mark { turn, finding, away: false, rate: None, sent: false });
                self.list.len() - 1
            }
        };
        &mut self.list[at]
    }

    /// The finding is put away.
    pub fn put_away(&mut self, turn: TurnKey, finding: u64) {
        self.touch(turn, finding).away = true;
    }

    /// The finding is rated. A thumb up stays on it, and pressed again takes itself back; a thumb down puts it away as well, and what a later review of the turn finds again is not shown.
    pub fn rate(&mut self, turn: TurnKey, finding: u64, rate: Rate) {
        let mark = self.touch(turn, finding);
        match rate {
            Rate::Up => mark.rate = if mark.rate == Some(Rate::Up) { None } else { Some(Rate::Up) },
            Rate::Down => {
                mark.rate = Some(Rate::Down);
                mark.away = true;
            }
        }
    }

    /// The agent was told to fix the finding.
    pub fn sent(&mut self, turn: TurnKey, finding: u64) {
        self.touch(turn, finding).sent = true;
    }

    /// The marks that a file keeps.
    pub fn kept(&self) -> Vec<Mark> {
        self.list.iter().filter(|mark| mark.is_kept()).copied().collect()
    }

    /// The marks of a file, taken in under the ones made in this window, which win where both have the finding. Whether any was added.
    pub fn take(&mut self, filed: Vec<Mark>) -> bool {
        let mut added = false;
        for mark in filed {
            if self.of(mark.turn, mark.finding).is_none() && mark.is_kept() {
                if self.list.len() >= MOST_MARKS {
                    self.list.remove(0);
                }
                self.list.insert(0, Mark { sent: false, ..mark });
                added = true;
            }
        }
        added
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    session: String,
    /// When the file was written, in seconds since 1970.
    at: u64,
    marks: Vec<Mark>,
}

fn path_in(folder: &Path, session: &str) -> Option<PathBuf> {
    (crate::sessions::valid_session_id(session) && session.len() <= 200).then(|| folder.join(format!("{session}.findings.json")))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Keeps `marks` for the Thread whose session is `session`, and takes the file away when there are none.
pub fn save(session: &str, marks: &[Mark]) -> std::io::Result<()> {
    match kept::folder() {
        Some(folder) => save_in(&folder, session, marks, unix_now()),
        None => Ok(()),
    }
}

pub(super) fn save_in(folder: &Path, session: &str, marks: &[Mark], now: u64) -> std::io::Result<()> {
    let Some(path) = path_in(folder, session) else {
        return Ok(());
    };
    if marks.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let from = marks.len().saturating_sub(MOST_MARKS);
    let file = File { version: VERSION, session: session.to_string(), at: now, marks: marks[from..].to_vec() };
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    atomic_file::write_quick(&path, &bytes, atomic_file::PRIVATE)
}

/// What `save` kept for `session`: none for a file that gives none.
pub fn load(session: &str) -> Vec<Mark> {
    match kept::folder() {
        Some(folder) => read_in(&folder, session, unix_now()),
        None => Vec::new(),
    }
}

/// The marks of `session` in the file of `folder`, as of the time `now`: none for no file, for one of another build or session, for one that is too old, and for one that cannot be read, which is put
/// aside so that it is not read again.
pub(super) fn read_in(folder: &Path, session: &str, now: u64) -> Vec<Mark> {
    use std::io::Read as _;
    let Some(path) = path_in(folder, session) else { return Vec::new() };
    let Ok(opened) = std::fs::File::open(&path) else { return Vec::new() };
    let mut bytes = Vec::new();
    let read = opened.take(READ_AT_MOST + 1).read_to_end(&mut bytes);
    let whole = read.is_ok() && bytes.len() as u64 <= READ_AT_MOST;
    let Some(file) = whole.then(|| serde_json::from_slice::<File>(&bytes).ok()).flatten() else {
        let _ = atomic_file::set_aside(&path, atomic_file::Aside::Move);
        return Vec::new();
    };
    if file.version != VERSION || file.session != session || now.saturating_sub(file.at) > MOST_AGE_SECS {
        return Vec::new();
    }
    file.marks.into_iter().filter(Mark::is_kept).take(MOST_MARKS).collect()
}

/// The file of `session` is not wanted any more: its Thread was closed for good.
pub fn forget(session: &str) {
    if let Some(path) = kept::folder().and_then(|folder| path_in(&folder, session)) {
        let _ = std::fs::remove_file(path);
    }
}
