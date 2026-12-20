//! What the sidebar says of the assistants a person keeps: one line for each that is in use, with how it stands.
//!
//! The lines are made from one read of the file and from two answers that the window gives for each assistant: what its agent comes to now (`Standing`, from facts in hand) and what its Thread is
//! doing (`Pulse`, read from the pane that holds it, if one does). Nothing here reads the disk beyond what a read of the file gave, starts an agent or asks one how it is: a list that is only
//! looked at costs no process.

use super::agent::{Blocked, Part, Standing};
use super::id::AssistantId;
use super::names;
use super::record::{Assistant, Scope};
use super::sheet::Reach;
use super::snapshot::Snapshot;

/// What the Thread of an assistant is doing, as every Thread of the sidebar says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulse {
    /// No Thread of it is at work, or none is open.
    Quiet,
    /// Its agent is at work.
    Working,
    /// It waits for the person: a question, a permission.
    Waiting,
    /// It finished what it was asked and the person has not looked yet.
    Done,
    /// Its last turn failed.
    Failed,
}

/// One assistant as a row of the sidebar says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: AssistantId,
    pub name: String,
    /// What it is for, in the few words that its person gave it; empty where they gave none.
    pub role: String,
    /// The agent that it talks with, by the name of its card (the key as it was kept for an agent that this build has no card for).
    pub agent: String,
    pub reach: Reach,
    /// The folder's name of the Project of a Project's own assistant; empty for a personal one.
    pub place: String,
    /// Another assistant in use has this name: the row says whose it is and where, so that the two are told apart.
    pub twin: bool,
    pub pulse: Pulse,
    /// Why its agent cannot be used and the one thing to do about it, where it cannot: the row says it and the sheet mends it.
    pub repair: Option<Blocked>,
    /// What the assistant was at when the row was made: what a form that is opened from it is made from.
    pub revision: u64,
}

/// An assistant that was put away, for the list that brings one back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Away {
    pub id: AssistantId,
    pub name: String,
    pub reach: Reach,
    pub place: String,
    pub revision: u64,
    /// When it was put away, in seconds since 1970.
    pub since: u64,
}

/// The name of an agent as its card says it; the key as it was kept for a card this build has not got.
pub fn agent_name(key: &str) -> String {
    crate::vendors::by_key(key).filter(|id| id.spec().key == key).map_or_else(|| key.to_string(), |id| id.spec().display_name.to_string())
}

/// The name of the folder of a Project's own assistant, which is what says which Project it is.
fn place_of(one: &Assistant) -> String {
    if one.scope == Scope::Personal {
        return String::new();
    }
    one.allowed.first().and_then(|allowed| std::path::Path::new(&allowed.root).file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The lines of the assistants in use, by their names in the order that a person reads them (case and accents do not count), and the rows of one name by whose they are. The order does not
/// follow what the Threads are doing: a row that moves when its agent starts working is a row that is pressed by mistake, and the dot says how it stands.
pub fn lines(snapshot: &Snapshot, standing: impl Fn(&Assistant) -> Standing, pulse: impl Fn(&Assistant) -> Pulse) -> Vec<Line> {
    let mut made: Vec<Line> = snapshot
        .active()
        .map(|one| Line {
            id: one.id.clone(),
            name: one.name.clone(),
            role: one.role.trim().to_string(),
            agent: agent_name(&one.seat_for(Part::Talks).agent),
            reach: Reach::of(&one.scope),
            place: place_of(one),
            twin: false,
            pulse: pulse(one),
            repair: standing(one).blocked().cloned(),
            revision: one.revision,
        })
        .collect();
    made.sort_by(|a, b| names::key(&a.name).cmp(&names::key(&b.name)).then_with(|| (a.reach as u8).cmp(&(b.reach as u8))).then_with(|| a.place.cmp(&b.place)).then_with(|| a.id.as_str().cmp(b.id.as_str())));
    let keys: Vec<String> = made.iter().map(|line| names::key(&line.name)).collect();
    for (at, line) in made.iter_mut().enumerate() {
        line.twin = keys.iter().enumerate().any(|(other, key)| other != at && *key == keys[at]);
    }
    made
}

/// The assistants that were put away, newest first: where a person finds one to bring it back.
pub fn away(snapshot: &Snapshot) -> Vec<Away> {
    let mut put: Vec<Away> = snapshot
        .all()
        .iter()
        .filter_map(|one| {
            let since = one.archived?;
            Some(Away { id: one.id.clone(), name: one.name.clone(), reach: Reach::of(&one.scope), place: place_of(one), revision: one.revision, since })
        })
        .collect();
    put.sort_by(|a, b| b.since.cmp(&a.since).then_with(|| a.id.as_str().cmp(b.id.as_str())));
    put
}
