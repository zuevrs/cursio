//! The assistants as one read of the file left them, in memory: what to ask of them, and the changes that are made to a copy before it is written back.
//!
//! A `Snapshot` is made from one read of the file (`Store::read`) and is not kept: it is the view of that moment, and a change made by another window after it is not in it.
//! Whoever changes assistants does it through `Store::change`, which reads again under the turn to change the file, makes the change to the newest copy and writes it whole.
//! Nothing here touches a disk, so every rule of what may be done is tested on data alone.

use super::boundary::names_its_folder;
use super::file::{Doc, Found, Loaded};
use super::id::AssistantId;
use super::names;
use super::record::{Allowed, Assistant, Draft, Scope, Seat};
use super::{Fault, MOST_ALLOWED, MOST_ASSISTANTS, MOST_UNREAD};
use serde_json::{Map, Value};

/// The assistants of one read of the file.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub(super) assistants: Vec<Assistant>,
    /// Rows that no assistant could be made of (they did not read, or had the id of an assistant that is there), as they were found.
    pub(super) unread: Vec<Value>,
    /// The keys of the file that this build does not know.
    pub(super) other: Map<String, Value>,
    /// How many times the file had been written when it was read.
    pub(super) revision: u64,
    /// What reading found: a file of a newer build, or one that could not be read, is a snapshot that may not be written back.
    pub(super) found: Found,
}

impl Snapshot {
    /// The assistants that a read of the file holds. A row that cannot be read as an assistant is not lost: it is kept as it was (`unread`) and written back with the others.
    pub fn from_loaded(loaded: Loaded) -> Snapshot {
        let Loaded { doc, found } = loaded;
        let Doc { revision, assistants: rows, unread, other, .. } = doc;
        let mut unread = unread;
        let mut assistants: Vec<Assistant> = Vec::with_capacity(rows.len());
        for row in rows {
            match serde_json::from_value::<Assistant>(row.clone()) {
                Ok(one) if !assistants.iter().any(|have| have.id == one.id) => assistants.push(one),
                _ => unread.push(row),
            }
        }
        let over = unread.len().saturating_sub(MOST_UNREAD);
        unread.drain(..over);
        Snapshot { assistants, unread, other, revision, found }
    }

    /// The file as it is to be written: the assistants, the rows that could not be read, and every key that this build does not know, as they were.
    pub(super) fn to_doc(&self, revision: u64) -> Result<Doc, Fault> {
        let assistants = self.assistants.iter().map(serde_json::to_value).collect::<Result<Vec<_>, _>>().map_err(|error| Fault::Disk(error.to_string()))?;
        Ok(Doc { version: super::file::VERSION, revision, assistants, unread: self.unread.clone(), other: self.other.clone() })
    }

    /// What reading found.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// How many times the file had been written when this was read.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Rows of the file that no assistant could be made of, as they were found: nothing in them is used, and nothing in them is lost.
    pub fn unread(&self) -> &[Value] {
        &self.unread
    }

    /// Every assistant, in the order they were made, the archived ones too.
    pub fn all(&self) -> &[Assistant] {
        &self.assistants
    }

    /// The assistants in use.
    pub fn active(&self) -> impl Iterator<Item = &Assistant> {
        self.assistants.iter().filter(|one| one.is_active())
    }

    /// The assistant with this id, archived or not: an id names the assistant that it was made for, whatever has become of its name.
    pub fn get(&self, id: &AssistantId) -> Option<&Assistant> {
        self.assistants.iter().find(|one| &one.id == id)
    }

    /// What the assistant whose folder of its own is `root` is called now, archived or not: found by the id in the path (`owner_of_home`), never by the leaf, which is the name it had when the folder was made.
    /// None where `root` is no such folder, and where this file holds no assistant of that id (it was let go, or the folder came from another file): the folder is all that is left of it then.
    pub fn home_name(&self, root: &std::path::Path) -> Option<&str> {
        let id = super::store::owner_of_home(root.to_str()?)?;
        self.get(&id).map(|one| one.name.as_str())
    }

    /// Makes the assistant that `draft` says, in the moment `now`, and says its id. Nothing is made when anything of the draft is refused.
    pub fn create(&mut self, draft: Draft, now: u64) -> Result<AssistantId, Fault> {
        if self.assistants.len() >= MOST_ASSISTANTS {
            return Err(Fault::Full { what: "assistants", most: MOST_ASSISTANTS });
        }
        let Draft { name, role, scope, host, talks, works, allowed } = draft;
        let name = names::clean(&name).map_err(Fault::Name)?;
        let role = names::line(&role, "role", true)?;
        let host = names::line(&host, "Computer's name", true)?;
        let talks = seat(talks, "agent it talks with")?;
        let works = works.map(|works| seat(works, "agent it works with")).transpose()?;
        scope_agrees(&host, &scope, &allowed)?;
        self.name_is_free(&scope, &name, None)?;
        let id = AssistantId::fresh(|id| self.get(id).is_some()).ok_or(Fault::NoId)?;
        self.assistants.push(Assistant {
            id: id.clone(),
            name,
            role,
            conversation_rules: String::new(),
            scope,
            host,
            talks,
            works,
            allowed,
            made: now,
            changed: now,
            revision: 1,
            archived: None,
            restored_revision: None,
            former_names: Vec::new(),
            bindings: Vec::new(),
            other: Map::new(),
        });
        Ok(id)
    }

    /// The assistant `id` for a change that the caller made from a view of it at revision `seen`: it has to be there, in use, and not changed since that view. A change that is made to what
    /// it was not made from would take away what another made in between.
    pub(super) fn open_for_change(&mut self, id: &AssistantId, seen: u64) -> Result<&mut Assistant, Fault> {
        let one = self.assistants.iter_mut().find(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if !one.is_active() {
            return Err(Fault::Archived(id.clone()));
        }
        if one.revision != seen {
            return Err(Fault::Stale { revision: one.revision });
        }
        Ok(one)
    }
}

/// An agent and a model as they may be kept: no blank words, and a blank model is no model (the agent's own choice).
pub(super) fn seat(raw: Seat, what: &'static str) -> Result<Seat, Fault> {
    let agent = names::line(&raw.agent, what, false)?;
    // An agent that this build has a card for is kept by the key of its card, however it was said (`Claude Code`, `claude-code`): the one word of it that never changes. Any other word is
    // kept as it is, for a build that has the card (`agent::resolve` says that this one has not).
    let agent = crate::vendors::by_key(&agent).map_or(agent, |id| id.spec().key.to_string());
    let model = match raw.model {
        Some(model) => Some(names::line(&model, "model", true)?).filter(|model| !model.is_empty()),
        None => None,
    };
    Ok(Seat { agent, model })
}

/// A Project's own assistant is allowed in that Project and no other, a personal one in the Projects that are named (each once, and no more than `MOST_ALLOWED`), and each
/// Project says by its id which folder of the Computer `host` it is.
fn scope_agrees(host: &str, scope: &Scope, allowed: &[Allowed]) -> Result<(), Fault> {
    if allowed.len() > MOST_ALLOWED {
        return Err(Fault::Full { what: "Projects for one assistant", most: MOST_ALLOWED });
    }
    if allowed.iter().any(|one| !names_its_folder(host, one)) {
        return Err(Fault::Scope("the Project is not the one at that folder"));
    }
    let twice = allowed.iter().enumerate().any(|(at, one)| allowed[..at].iter().any(|before| before.project == one.project));
    if twice {
        return Err(Fault::Scope("a Project is named twice"));
    }
    match scope {
        Scope::Personal => Ok(()),
        Scope::Project { project } if allowed.len() == 1 && &allowed[0].project == project => Ok(()),
        Scope::Project { .. } => Err(Fault::Scope("a Project's assistant is allowed in that Project and in no other")),
    }
}
