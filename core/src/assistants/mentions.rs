//! What an `@` in the field of any Thread offers of the assistants, and why one that is named is not offered as a choice.
//!
//! The list is for a person to choose from: a start of a name lists the assistants that can be handed something here, and the whole name of one that cannot be (it is not allowed in this folder, its
//! agent cannot be used, it is called something else now) lists that one too, greyed, with the reason, so that a name that was typed does not silently go to nobody. Nothing is handed over by
//! being listed: choosing a row opens the card that says what would be handed over and to whom (`handover`), and only a press on the card hands it over.

use super::agent::{Blocked, Part, Standing};
use super::boundary::Denied;
use super::id::AssistantId;
use super::lines::agent_name;
use super::names;
use super::record::{Assistant, Scope};
use super::sheet::Reach;
use super::snapshot::Snapshot;
use std::path::Path;

/// Why an assistant that was named cannot be handed something from here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// It is not allowed in this folder, or the folder is not what was allowed, or it is on another Computer.
    Folder(Denied),
    /// Its agent cannot be used now: what is the matter and the one thing to do.
    Agent(Blocked),
    /// It is called something else now; the name that was typed is one that it had.
    Renamed { now: String },
}

impl Unusable {
    /// The reason in the words of the data (the window puts its own words where it has them).
    #[cfg(any(test, test_support))]
    pub fn words(&self) -> String {
        match self {
            Unusable::Folder(denied) => denied.to_string(),
            Unusable::Agent(blocked) => blocked.words.clone(),
            Unusable::Renamed { now } => format!("it is called {now} now"),
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: AssistantId,
    pub destination: Destination,
    pub name: String,
    /// The name of the agent's card.
    pub agent: String,
    pub reach: Reach,
    /// The folder's name of the Project of a Project's own assistant; empty for a personal one.
    pub place: String,
    /// Another row has this very name: the row says whose it is, so that the two are told apart (a personal assistant and a Project's own of one name).
    pub twin: bool,
    /// Why it cannot be chosen, none for a row that can.
    pub unusable: Option<Unusable>,
}

pub mod addresses;
mod destination;
pub use destination::Destination;

fn place_of(one: &Assistant) -> String {
    if one.scope == Scope::Personal {
        return String::new();
    }
    one.allowed.first().and_then(|allowed| Path::new(&allowed.root).file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The rows that go with `typed`, the word after the `@`, for a Thread that works in `folder` of the Computer `host`: the assistants that can be handed something here, by their names, and then
/// the ones that were named in full and cannot. An empty `typed` lists the first kind alone. `standing` says what an assistant's agent comes to (the window knows the facts).
pub fn choices(snapshot: &Snapshot, host: &str, folder: &Path, typed: &str, standing: impl Fn(&Assistant) -> Standing) -> Vec<Choice> {
    let key = names::typed_key(typed);
    let mut rows: Vec<Choice> = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    for one in snapshot.active() {
        let own = names::key(&one.name);
        let named = !key.is_empty() && own == key;
        if !own.starts_with(&key) {
            continue;
        }
        *counts.entry(own).or_insert(0usize) += 1;
        let unusable = match one.check_use(host, folder) {
            Err(denied) => Some(Unusable::Folder(denied)),
            Ok(_) => match standing(one) {
                Standing::Blocked(blocked) => Some(Unusable::Agent(blocked)),
                Standing::Ready(_) => None,
            },
        };
        // What cannot be chosen is listed only where its name was typed in full: a list of every assistant that is not for this folder would be noise in every Thread.
        if unusable.is_some() && !named {
            continue;
        }
        rows.push(Choice {
            id: one.id.clone(),
            destination: Destination { folder: folder.to_owned(), revision: one.revision },
            name: one.name.clone(),
            agent: agent_name(&one.seat_for(Part::Talks).agent),
            reach: Reach::of(&one.scope),
            place: place_of(one),
            twin: false,
            unusable,
        });
    }
    // A name that nobody has now and that one had once says who is called what now, and goes to nobody.
    if !key.is_empty() && !rows.iter().any(|row| names::key(&row.name) == key) {
        for one in snapshot.active().filter(|one| one.former_names.iter().any(|old| names::key(old) == key)) {
            *counts.entry(key.clone()).or_insert(0) += 1;
            rows.push(Choice {
                id: one.id.clone(),
                destination: Destination { folder: folder.to_owned(), revision: one.revision },
                name: typed.trim().to_string(),
                agent: agent_name(&one.seat_for(Part::Talks).agent),
                reach: Reach::of(&one.scope),
                place: place_of(one),
                twin: false,
                unusable: Some(Unusable::Renamed { now: one.name.clone() }),
            });
        }
    }
    rows.sort_by(|a, b| a.unusable.is_some().cmp(&b.unusable.is_some()).then_with(|| names::key(&a.name).cmp(&names::key(&b.name))).then_with(|| a.place.cmp(&b.place)).then_with(|| a.id.as_str().cmp(b.id.as_str())));
    // A disabled twin may be hidden until the whole name is typed. Keep the scope
    // of the enabled row visible while narrowing, including in the other Project.
    let mut places = std::collections::BTreeMap::new();
    for row in &rows {
        *places.entry((names::key(&row.name), row.place.clone())).or_insert(0usize) += 1;
    }
    for row in &mut rows {
        let key = names::key(&row.name);
        let collision = places[&(key.clone(), row.place.clone())] > 1;
        row.twin = counts.get(&key).is_some_and(|count| *count > 1);
        if collision && row.reach == Reach::Project
            && let Some(root) = snapshot.get(&row.id).and_then(|one| one.allowed.first())
        {
            row.place = destination::project_tag(Path::new(&root.root), &row.place);
        }
    }
    rows
}

pub mod review;
