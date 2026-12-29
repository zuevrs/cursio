//! Stable room identity and the path taken by one request.

use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::{record::Assistant, snapshot::Snapshot, store::is_home};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoomId(String);

impl RoomId {
    pub fn fresh() -> Option<Self> {
        AssistantId::fresh(|_| false).map(|id| Self(id.as_str().replacen("asst-", "room-", 1)))
    }

    pub fn parse(value: &str) -> Option<Self> {
        AssistantId::parse(&format!("asst-{}", value.strip_prefix("room-")?))?;
        Some(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub id: RoomId,
    pub title: String,
    pub project_id: ProjectId,
    pub members: Vec<AssistantId>,
    // Keep the original wire name. Project rooms default to their Project.
    // In a Cursio room only an explicitly pinned member can run a turn.
    #[serde(default, rename = "personal", skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) scopes: BTreeMap<AssistantId, ProjectId>,
    pub revision: u64,
    pub archived: bool,
    #[serde(default)]
    pub last_read_seq: u64,
    #[serde(default)]
    pub history: super::transcript::Transcript,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) turn: Option<RoomTurn>,
}

impl Room {
    pub fn new(id: RoomId, title: &str, project_id: ProjectId, members: Vec<AssistantId>) -> Self {
        Self {
            id,
            title: crate::graphemes::head(title.trim(), 120).to_owned(),
            project_id,
            members,
            scopes: BTreeMap::new(),
            revision: 0,
            archived: false,
            last_read_seq: 0,
            history: Default::default(),
            turn: None,
        }
    }

    /// A storage namespace, never a local folder grant. Keep it stable if
    /// the user moves the Cursio data directory to another machine.
    pub fn home_project() -> &'static ProjectId {
        static HOME: std::sync::OnceLock<ProjectId> = std::sync::OnceLock::new();
        HOME.get_or_init(|| ProjectId::of("cursio", std::path::Path::new("rooms")))
    }

    /// Show the same folder the bot would open on its own. Never pick an
    /// arbitrary grant for a bot with several Projects and no conversation.
    pub fn candidate<'a>(one: &'a Assistant, project: &'a ProjectId) -> Option<&'a ProjectId> {
        if one.opening_folder(Some(project), None).is_some() { return Some(project); }
        let root = one.opening_folder(None, None)
            .or_else(|| one.opening_folder(None, crate::assistants::opening::last_folder(one)))?;
        one.allowed.iter().find(|place| std::path::Path::new(&place.root) == root).map(|place| &place.project)
    }

    pub fn from_selection(id: RoomId, title: &str, project: ProjectId, members: Vec<AssistantId>, people: &Snapshot) -> Option<Self> {
        if members.len() < 2 { return None; }
        let names;
        let title = if title.trim().is_empty() {
            names = members.iter().map(|id| Some(people.get(id)?.name.as_str())).collect::<Option<Vec<_>>>()?.join(", ");
            &names
        } else { title };
        let mut room = Self::new(id, title, project, members);
        let mut shared = true;
        for id in &room.members {
            let one = people.get(id).filter(|one| one.is_active())?;
            if let Some(scope) = Self::candidate(one, &room.project_id) {
                shared &= scope == &room.project_id && !is_home(&one.bound_folder(scope)?.root);
                room.scopes.insert(id.clone(), scope.clone());
            } else {
                // Membership grants no access. A bot without a usable folder
                // can join but cannot receive a request until explicitly rebound.
                shared = false;
            }
        }
        if shared {
            room.scopes.clear();
        } else {
            room.project_id = Self::home_project().clone();
        }
        room.valid().then_some(room)
    }

    /// The stored scope is a selection, never a grant. Revalidate it at dispatch.
    pub fn member_project(&self, people: &Snapshot, id: &AssistantId) -> Option<&ProjectId> {
        if !self.members.contains(id) { return None; }
        let one = people.get(id)?;
        let project = self.scopes.get(id).unwrap_or(&self.project_id);
        if project == Self::home_project() { return None; }
        one.opening_folder(Some(project), None)?;
        Some(project)
    }

    pub fn unread(&self) -> u64 {
        self.history.reply_seq.saturating_sub(self.last_read_seq)
    }

    pub(super) fn valid(&self) -> bool {
        RoomId::parse(self.id.as_str()).is_some()
            && !self.members.is_empty()
            && self.scopes.iter().all(|(id, scope)| self.members.contains(id) && scope != &self.project_id)
            && self.last_read_seq <= self.history.reply_seq
            && self.history.valid()
            && self.turn.as_ref().is_none_or(|turn| turn.valid(self))
            && !self.title.trim().is_empty()
            && crate::graphemes::head(&self.title, 120) == self.title
            && self.members.iter().collect::<HashSet<_>>().len() == self.members.len()
    }
}

/// Serial delivery journal. Only the first outstanding recipient can have
/// crossed the Thread boundary. The original words and receipts live in history.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RoomTurn {
    pub request_id: String,
    pub generation: u64,
    pub remaining: Vec<AssistantId>,
    pub uncertain: bool,
}

impl RoomTurn {
    fn valid(&self, room: &Room) -> bool {
        !room.archived && !self.request_id.trim().is_empty() && self.request_id.len() <= 200
            && self.generation < u64::MAX
            && !self.remaining.is_empty()
            && self.remaining.iter().collect::<HashSet<_>>().len() == self.remaining.len()
            && self.remaining.iter().all(|id| room.members.contains(id))
            && room.history.unanswered(&self.request_id, &self.remaining)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnReservation {
    pub speaker: AssistantId,
    pub request_id: String,
    pub generation: u64,
    pub expires_ms: u64,
}

#[derive(Clone, Debug)]
pub struct HandoffChain(Vec<AssistantId>);

#[derive(Debug, Eq, PartialEq)]
pub enum HandoffError {
    Cycle,
    Depth,
}

impl HandoffChain {
    pub fn start(speaker: AssistantId) -> Self {
        Self(vec![speaker])
    }

    pub fn extend(&self, peer: &AssistantId) -> Result<Self, HandoffError> {
        if self.0.contains(peer) {
            return Err(HandoffError::Cycle);
        }
        // The root speaker consumes no handoff.
        if self.0.len() > 4 {
            return Err(HandoffError::Depth);
        }
        let mut path = self.clone();
        path.0.push(peer.clone());
        Ok(path)
    }
}
