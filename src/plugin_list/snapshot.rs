//! What a plugin that gives the list at the side or a section of the Board is told of the Threads: a bounded picture of the ones the window lists now.
//!
//! Only what the list of the window itself shows is in it, and in words and numbers the plugin can use without being trusted with anything: the id that the window made for each Thread (`t12`, never
//! the number of a pane or a process), its title and its project's name as they stand in the list, a key for the project that is the same for the same folder and names no path (`p-3fa91c0213`), how
//! the Thread stands (`waiting`, `working`, `failed`, `done`, `idle`), how long it has held that in minutes, whether it is unread, pinned, in front, a plan limit, the Thread that began it and its panes
//! with their own ids and states. There is no transcript, no last message, no file, no command, no branch, no environment and no account; the other Threads of a window that a project scope or a typed
//! search leaves out of the list are not in it either, so that a plugin sees what the person sees.
//!
//! The picture is built by the window from the rows that it draws (`workspace/plugin_list.rs`), asked for only when it differs from the last one that a plugin answered (`Snapshot::fingerprint`), and
//! never once for each frame.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use serde_json::{Value as Json, json};

/// The contract of the picture and of the document that answers it: what `api = 1` of a registration means.
pub const API: u32 = 1;

/// The most Threads that a plugin is told of. A window that lists more tells the first of them and says so (`Snapshot::cut`).
pub const MOST_THREADS: usize = 400;

/// The most panes that are told of one Thread.
pub const MOST_PANES: usize = 8;

/// The most letters of a title and of a project's name that a plugin is given: the rest is cut where the window shows it too.
pub const TITLE_LETTERS: usize = 120;
pub const NAME_LETTERS: usize = 60;

/// The most minutes that a Thread is said to have held its state: a day and more is the same to a list.
pub const MOST_MINUTES: u64 = 999;

/// How a Thread stands, as the list of the window says it: one word for each, the same that every list of agents of the window counts by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// It asks the person for something.
    Waiting,
    Working,
    Failed,
    /// It finished (and the window keeps what finished until it is seen).
    Done,
    /// It runs and has said nothing, or it is not an agent's.
    Idle,
}

impl State {
    /// The word that a plugin reads.
    pub fn word(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Working => "working",
            State::Failed => "failed",
            State::Done => "done",
            State::Idle => "idle",
        }
    }
}

/// One pane of a Thread: its id and how it stands.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PaneFact {
    pub id: String,
    pub state: State,
    /// The pane that the Thread has the keyboard in.
    pub focused: bool,
}

/// One Thread of the list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ThreadFact {
    pub id: String,
    pub title: String,
    /// The key of the project, and its name where the list names it: both none for a Thread that no project holds.
    pub project: Option<String>,
    pub project_name: Option<String>,
    pub state: State,
    /// The failure is a limit of the agent's plan, which ends by itself.
    pub limit: bool,
    pub unread: bool,
    pub pinned: bool,
    pub front: bool,
    pub agents: u32,
    /// How long the Thread has held its state, in whole minutes; none where the window does not know.
    pub minutes: Option<u64>,
    /// The id of the Thread that began this one (a helper's Manager).
    pub parent: Option<String>,
    pub panes: Vec<PaneFact>,
}

/// The Threads that the list shows now, in the order that the window's own list has them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Snapshot {
    pub threads: Vec<ThreadFact>,
    /// The Threads that the window lists and this picture left out for being more than `MOST_THREADS`.
    pub cut: u32,
}

impl Snapshot {
    /// The picture of `threads`, held to `MOST_THREADS`, with the text of each cut to what a list shows.
    pub fn of(mut threads: Vec<ThreadFact>) -> Snapshot {
        let cut = threads.len().saturating_sub(MOST_THREADS) as u32;
        threads.truncate(MOST_THREADS);
        for thread in &mut threads {
            thread.title = crate::graphemes::head(&thread.title, TITLE_LETTERS).to_string();
            if let Some(name) = &mut thread.project_name {
                *name = crate::graphemes::head(name, NAME_LETTERS).to_string();
            }
            thread.panes.truncate(MOST_PANES);
            thread.minutes = thread.minutes.map(|minutes| minutes.min(MOST_MINUTES));
        }
        Snapshot { threads, cut }
    }

    /// A number that is the same for the same picture and, in all but a chance of one in 2^64, another for another: what the window compares to know that a plugin must be asked again.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }

    /// The Thread that is in front, if the list has it.
    pub fn front(&self) -> Option<&str> {
        self.threads.iter().find(|thread| thread.front).map(|thread| thread.id.as_str())
    }

    /// What the plugin is given: the contract, the Thread in front and every Thread with the facts above. The names are the ones the guide says.
    pub fn to_json(&self) -> Json {
        let threads: Vec<Json> = self
            .threads
            .iter()
            .map(|thread| {
                let mut one = json!({
                    "id": thread.id,
                    "title": thread.title,
                    "state": thread.state.word(),
                    "limit": thread.limit,
                    "unread": thread.unread,
                    "pinned": thread.pinned,
                    "front": thread.front,
                    "agents": thread.agents,
                    "panes": thread.panes.iter().map(|pane| json!({ "id": pane.id, "state": pane.state.word(), "focused": pane.focused })).collect::<Vec<_>>(),
                });
                // A fact that is not known is left out and not given as a zero or an empty text, so that the plugin tells "unknown" from "none".
                let fields = one.as_object_mut().expect("an object");
                if let Some(project) = &thread.project {
                    fields.insert("project".into(), json!(project));
                }
                if let Some(name) = &thread.project_name {
                    fields.insert("project_name".into(), json!(name));
                }
                if let Some(minutes) = thread.minutes {
                    fields.insert("minutes".into(), json!(minutes));
                }
                if let Some(parent) = &thread.parent {
                    fields.insert("parent".into(), json!(parent));
                }
                one
            })
            .collect();
        let mut all = json!({ "api": API, "threads": threads, "cut": self.cut });
        if let Some(front) = self.front() {
            all.as_object_mut().expect("an object").insert("front".into(), json!(front));
        }
        all
    }

    /// What a document may name: each Thread of the picture and the ids of its panes.
    pub fn known(&self) -> Known {
        Known { threads: self.threads.iter().map(|thread| (thread.id.clone(), thread.panes.iter().map(|pane| pane.id.clone()).collect())).collect() }
    }
}

/// The ids that a plugin was told, which are the only ones its answer may name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    threads: HashMap<String, HashSet<String>>,
}

impl Known {
    pub fn has_thread(&self, thread: &str) -> bool {
        self.threads.contains_key(thread)
    }

    pub fn has_pane(&self, thread: &str, pane: &str) -> bool {
        self.threads.get(thread).is_some_and(|panes| panes.contains(pane))
    }

    #[cfg(test)]
    pub fn of(threads: &[(&str, &[&str])]) -> Known {
        Known { threads: threads.iter().map(|(thread, panes)| (thread.to_string(), panes.iter().map(|pane| pane.to_string()).collect())).collect() }
    }
}

/// The key of a project that is the same for the same folder, in every run and every build, and says nothing of where it is: a plugin may group by it and never learn a path. `p-` and the first ten hex
/// digits of the FNV-1a hash of the folder's text (a hash that is written out here, because one that a library may change would give a plugin that kept the key another one).
pub fn project_key(root: &std::path::Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in root.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("p-{:010x}", hash & 0xff_ffff_ffff)
}
