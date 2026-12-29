//! What ONE running session has of the folders that its Thread was asked to work in: which it was given, which it was held back from and why, and what became of each since.
//!
//! A Thread is begun with the ids of the folders that its Project kept at that moment (`start`), and nothing more: what the Project is given later is not in it. The ids are resolved when the agent begins a
//! session or goes back to one (`resolve`), by what the file says NOW and by what the disk says NOW (`standing`), and the answer is told to the window as `Told`, one entry for each folder, so that the window
//! never says that a Thread has a folder because a setting names it: it says what the agent was given, how, and what is known since.
//!
//! A folder is GIVEN when the request that began the session carried it (the protocol's `additionalDirectories`) or the agent was started with its own flag for it (omp) and the agent took it. It is HELD
//! BACK when the engine did not give it, and the reason is told (`Why`). It is STALE when it was given and is no longer what was given: the Project let it go, or what lies at its place is another folder
//! now. An agent that was given a folder keeps it for as long as its session lasts: the protocol has no way to take one back, so a stale folder says that the Thread must be restarted, and does not say
//! that it is gone.

use super::file::Found;
use super::standing::{self, Standing};
use super::store::Snapshot;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Why a folder was not given, or is no longer what was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It is not there at the place that was chosen (moved, renamed or taken away).
    Missing,
    /// What lies at the place is not the folder that was chosen.
    Changed,
    /// The disk would not say.
    Unreadable,
    /// The disk did not answer within a blink.
    Slow,
    /// The Project does not keep it any more.
    Removed,
    /// The agent works in one folder: it says nothing of more.
    AgentTakesOne,
    /// The agent takes folders on the line that starts its program, and this run's program was started without them (it was started again): the line is never reused with a place on it, so the next Thread is to ask again.
    NotCarried,
    /// The list of the folders that Projects keep could not be read (a newer build wrote it, or it was damaged): nothing is known of this folder, so it is not given.
    NoList,
}

/// How the agent was given the folders of a start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    /// In the request that begins a session (`additionalDirectories`), which the agent said it takes.
    Request,
    /// On the line that starts the agent's program (omp's `--add-dir`), which its own help lists.
    Flag,
    /// Not at all: the agent says no more than one folder, so it works in the Project's own.
    #[default]
    Nothing,
}

/// What the engine made of one folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Given to the agent, and nothing known since says otherwise.
    #[default]
    Given,
    /// Not given: `Entry::why` says why.
    Held,
    /// Given, and no longer what was given: `Entry::why` says what became of it.
    Stale,
}

/// One folder of the start, as the engine told it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The id of the folder (`Folder::id`).
    pub id: String,
    /// Its real place as the engine looked at it, empty where the Project did not keep it any more when the engine asked.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(default)]
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<Why>,
}

/// What a window reads of one folder of a Thread: the four things that can be said of it, and nothing more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The agent was given it, and nothing known since says otherwise.
    Confirmed,
    /// The Thread has not got it, and why (`Why`): mend what is said and start another Thread.
    Unavailable(Why),
    /// Nothing is known yet: the agent has not begun its session, or the engine that runs it did not say.
    Unknown,
    /// The Thread has it, or has what lies at its place, until it restarts: the Project let it go, or it was replaced.
    RestartNeeded(Why),
}

impl Entry {
    /// What a window says of this folder.
    pub fn status(&self) -> Status {
        match (self.state, self.why) {
            (State::Given, _) => Status::Confirmed,
            (State::Held, why) => Status::Unavailable(why.unwrap_or(Why::Missing)),
            (State::Stale, Some(why @ (Why::Removed | Why::Changed))) => Status::RestartNeeded(why),
            (State::Stale, Some(why)) => Status::Unavailable(why),
            (State::Stale, None) => Status::Unknown,
        }
    }
}

/// What the engine told of the folders of one run of the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// How the agent was given them.
    #[serde(default)]
    pub by: By,
    /// One entry for each folder that the Thread was begun with, in the order of the line.
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl Told {
    /// The entry of the folder `id`.
    #[cfg(any(test, test_support))]
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// The places that were given, in order: what the request or the flag carried.
    #[cfg(any(test, test_support))]
    pub fn given(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().filter(|entry| entry.state != State::Held && !entry.place.is_empty()).map(|entry| entry.place.as_str())
    }

    /// The same, for an agent that takes its folders on the line that starts its program, when the program was begun again: what its line carried at the first start is not carried now, which is said in place of
    /// the agent working in one folder.
    pub fn not_carried(mut self) -> Told {
        for entry in &mut self.entries {
            if entry.why == Some(Why::AgentTakesOne) {
                entry.why = Some(Why::NotCarried);
            }
        }
        self
    }
}

/// What resolving the ids of a start came to: the places to give, and one entry for each id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// The real places of the folders to give, in the order of the ids.
    pub give: Vec<PathBuf>,
    pub told: Told,
}

/// The ids, resolved against `snapshot` and the disk. An agent that is given nothing (`By::Nothing`) is not asked of the disk at all: every folder is held back because the agent works in one folder. A folder that
/// the file does not keep (taken away by the person), that is not there, that is another folder now or that the disk would not show is held back, each with its reason, and none of them stops the others.
pub fn resolve(ids: &[String], snapshot: &Snapshot, by: By) -> Resolved {
    let kept: Vec<Option<super::Folder>> = ids.iter().map(|id| snapshot.folder(id).map(|(_, folder)| folder.clone())).collect();
    let missing = if list_is_known(snapshot) { Why::Removed } else { Why::NoList };
    let present: Vec<super::Folder> = kept.iter().flatten().cloned().collect();
    let mut standings = if by == By::Nothing { Vec::new() } else { standing::look_all(&present) }.into_iter();
    let mut resolved = Resolved { give: Vec::new(), told: Told { by, entries: Vec::new() } };
    for (id, folder) in ids.iter().zip(kept) {
        let entry = match folder {
            None => Entry { id: id.clone(), place: String::new(), state: State::Held, why: Some(missing) },
            Some(folder) if by == By::Nothing => Entry { id: id.clone(), place: folder.path, state: State::Held, why: Some(Why::AgentTakesOne) },
            Some(folder) => match standings.next().unwrap_or(Standing::Slow) {
                Standing::Here(real) => {
                    resolved.give.push(real.clone());
                    Entry { id: id.clone(), place: real.to_string_lossy().into_owned(), state: State::Given, why: None }
                }
                other => Entry { id: id.clone(), place: folder.path, state: State::Held, why: Some(held_for(&other)) },
            },
        };
        resolved.told.entries.push(entry);
    }
    resolved
}

/// Whether the file of the folders was read, or there is none: where it could not be read, a folder that it does not show is not one that was let go of.
fn list_is_known(snapshot: &Snapshot) -> bool {
    matches!(snapshot.found(), Found::Nothing | Found::Read)
}

fn held_for(standing: &Standing) -> Why {
    match standing {
        Standing::Here(_) => Why::Changed,
        Standing::Missing => Why::Missing,
        Standing::Changed => Why::Changed,
        Standing::Unreadable(_) => Why::Unreadable,
        Standing::Slow => Why::Slow,
    }
}

/// What became of the folders that `told` says were given, against the file and the disk now: the new `Told` where something did, none where every folder is as it was. What is looked at is the place that the
/// agent was GIVEN (`Entry::place`), not the place the file keeps: it is that place that the agent opens, so it is that place that must still lead to the folder that was added (`standing::judge`).
///
/// A folder that the Project let go, or whose place leads to another folder now, is stale and stays so: the agent keeps what it was given until it restarts, so the Thread is to be restarted and no word says that the
/// folder is gone. A folder that cannot be reached now is stale with the reason, and is given again (as it was) when it can be: the same folder is back. A disk that does not answer changes nothing, because
/// nothing is known.
pub fn recheck(told: &Told, snapshot: &Snapshot) -> Option<Told> {
    if !list_is_known(snapshot) {
        return None;
    }
    let kept: Vec<Option<super::Folder>> = told.entries.iter().map(|entry| snapshot.folder(&entry.id).map(|(_, folder)| folder.clone())).collect();
    let wants = |entry: &Entry, folder: &Option<super::Folder>| {
        folder.is_some()
            && !entry.place.is_empty()
            && (entry.state == State::Given || (entry.state == State::Stale && matches!(entry.why, Some(Why::Missing | Why::Unreadable))))
    };
    let asked: Vec<super::Folder> = told
        .entries
        .iter()
        .zip(&kept)
        .filter(|(entry, folder)| wants(entry, folder))
        .filter_map(|(entry, folder)| folder.as_ref().map(|folder| super::Folder { path: entry.place.clone(), ..folder.clone() }))
        .collect();
    let mut looked = standing::look_all(&asked).into_iter();
    let mut now = Told { by: told.by, entries: Vec::new() };
    for (entry, folder) in told.entries.iter().zip(&kept) {
        let mut entry = entry.clone();
        if entry.state != State::Held {
            if folder.is_none() {
                entry.state = State::Stale;
                entry.why = Some(Why::Removed);
            } else if wants(&entry, folder) {
                match looked.next().unwrap_or(Standing::Slow) {
                    Standing::Here(_) => {
                        entry.state = State::Given;
                        entry.why = None;
                    }
                    Standing::Changed => stale(&mut entry, Why::Changed),
                    Standing::Missing => stale(&mut entry, Why::Missing),
                    Standing::Unreadable(_) => stale(&mut entry, Why::Unreadable),
                    Standing::Slow => {}
                }
            }
        }
        now.entries.push(entry);
    }
    (now != *told).then_some(now)
}

fn stale(entry: &mut Entry, why: Why) {
    entry.state = State::Stale;
    entry.why = Some(why);
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
