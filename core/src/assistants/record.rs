//! What is kept of an assistant: plain data, with no behaviour that touches a disk, an agent or the network.
//!
//! Nothing here is a secret and nothing here belongs to an agent. An agent is named by the key of its card (`vendors::VendorSpec::key`) and a model by the name that the agent gave it;
//! an account is never part of the record (what an assistant is bound to is in `binding`, by the NAME of the account's folder, never anything inside it).

use super::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Whose an assistant is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Scope {
    /// The person's own. It may be used in no folder until a Project is allowed to it (`Assistant::allowed`): being the person's does not mean having all of their folders.
    Personal,
    /// One Project's: it works in that Project and in none other.
    Project { project: ProjectId },
}

impl Scope {
    /// The Project that owns the assistant, none for a personal one.
    pub fn project(&self) -> Option<&ProjectId> {
        match self {
            Scope::Project { project } => Some(project),
            Scope::Personal => None,
        }
    }
}

/// An agent and a model for one part of an assistant's work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// The key of the agent's card (`claude`, `codex`): the agent that was configured, which no one else takes the place of. A key that this build has no card for is kept as it is.
    pub agent: String,
    /// The model by the name the agent gave it, none for the agent's own choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// What the system calls a folder whatever it is named: the device and the number of it on that device. A folder that was moved keeps it, one that was taken away and made again
/// has another, and so does one that a link was put in the place of (`place`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderId {
    pub dev: u64,
    pub ino: u64,
}

/// A Project that an assistant was allowed to be used in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allowed {
    /// The Project, by the id that the Computer and the place of its folder make (`ProjectId::of`).
    pub project: ProjectId,
    /// The folder, as it was when it was allowed: what was meant, said to a person and used to find the folder again. It is looked at again at every use (`place`) and never trusted.
    pub root: String,
    /// What the system called the folder then, where it has such a thing (a Windows computer has not): a folder that has another now is not the one that was allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    /// When it was allowed, in seconds since 1970.
    #[serde(default)]
    pub since: u64,
}

/// One assistant, as the file holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assistant {
    /// What stands for it for as long as it exists; nothing about it decides the id (`id`).
    pub id: AssistantId,
    /// What it is called, as `names::clean` makes it.
    pub name: String,
    /// What it is for, in a few words; may be empty.
    #[serde(default)]
    pub role: String,
    /// Instructions typed for this assistant alone. Neither a Project decision nor permission to do its work.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub conversation_rules: String,
    pub scope: Scope,
    /// The Computer its agents run on, by the name that the person gave it (`[[machine]]`); empty for this one. A Project it is allowed in is on this Computer too.
    #[serde(default)]
    pub host: String,
    /// The agent and the model it talks with.
    pub talks: Seat,
    /// The agent and the model that do its work, where that is not the one it talks with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works: Option<Seat>,
    /// The Projects that it may be used in, each named by the person (or, for a Project's own, at its making). Nothing else is reachable by it.
    #[serde(default)]
    pub allowed: Vec<Allowed>,
    /// When it was made and last changed, in seconds since 1970.
    #[serde(default)]
    pub made: u64,
    #[serde(default)]
    pub changed: u64,
    /// How many times it was changed: a form that was opened at one number and is saved at another was made from an older view of it (`Fault::Stale`).
    #[serde(default)]
    pub revision: u64,
    /// When it was archived, none while it is in use. An archived assistant is kept as it is, with what it is tied to, and is brought back by `restore`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<u64>,
    /// The revision at the last restore. A quick archive and restore can share a clock tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_revision: Option<u64>,
    /// The names it had before it was renamed, the newest first and no more than `naming::MOST_FORMER_NAMES`: while it keeps one, no other assistant of its scope is given that name, and a
    /// mention of it says who is called what now instead of going to anyone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former_names: Vec<String>,
    /// What ties it to the conversations and tasks that it has: one binding in use for each part and Project, and a few that ended (`binding`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<super::binding::Binding>,
    /// Every key of the row that this build does not know, written back as it was.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Typed view of optional keys in the flattened row. Old builds preserve these
/// keys and new assistants (including copies) start without any inherited access.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotSettings {
    pub connectors: super::connectors::Connectors,
    #[serde(alias = "paths")]
    pub route_paths: Vec<String>,
}

impl Assistant {
    pub fn bot_settings(&self) -> Result<BotSettings, super::Fault> {
        let mut fields = Map::new();
        for key in ["connectors", "route_paths", "paths"] {
            if let Some(value) = self.other.get(key) {
                fields.insert(key.into(), value.clone());
            }
        }
        let settings: BotSettings = serde_json::from_value(Value::Object(fields)).map_err(|_| super::Fault::Unreadable(
            tr!("Check the assistant’s tools and routing settings.").into()))?;
        settings.connectors.validate()?;
        Ok(settings)
    }

    /// It is in use: not archived.
    pub fn is_active(&self) -> bool {
        self.archived.is_none()
    }
}

/// What a person says to make an assistant. Nothing is made until it is asked for: no assistant comes with the program or is made for a person who did not make one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub name: String,
    pub role: String,
    pub scope: Scope,
    pub host: String,
    pub talks: Seat,
    pub works: Option<Seat>,
    /// The Projects it may be used in. A Project's own assistant has that Project and none other; a personal one has the ones that the person names, and may have none.
    pub allowed: Vec<Allowed>,
}
