//! Stable room identity and the path taken by one request.

use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::{record::Assistant, snapshot::Snapshot, store::owner_of_home};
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
    // Absence means the room Project, including on older records. A personal
    // grant is pinned when picked so a retry cannot switch working folders.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) personal: BTreeMap<AssistantId, ProjectId>,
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
            personal: BTreeMap::new(),
            revision: 0,
            archived: false,
            last_read_seq: 0,
            history: Default::default(),
            turn: None,
        }
    }

    /// The only alternative to the room Project is this assistant's own home.
    pub fn candidate<'a>(one: &'a Assistant, project: &'a ProjectId) -> Option<&'a ProjectId> {
        if one.opening_folder(Some(project), None).is_some() { return Some(project); }
        let home = one.allowed.iter().find(|place| owner_of_home(&place.root).as_ref() == Some(&one.id))?;
        one.opening_folder(Some(&home.project), None)?;
        Some(&home.project)
    }

    pub fn from_selection(id: RoomId, title: &str, project: ProjectId, members: Vec<AssistantId>, people: &Snapshot) -> Option<Self> {
        if members.len() < 2 { return None; }
        let names;
        let title = if title.trim().is_empty() {
            names = members.iter().map(|id| Some(people.get(id)?.name.as_str())).collect::<Option<Vec<_>>>()?.join(", ");
            &names
        } else { title };
        let mut room = Self::new(id, title, project, members);
        for id in &room.members {
            let scope = Self::candidate(people.get(id)?, &room.project_id)?;
            if scope != &room.project_id { room.personal.insert(id.clone(), scope.clone()); }
        }
        room.valid().then_some(room)
    }

    /// The stored scope is a selection, never a grant. Revalidate it at dispatch.
    pub fn member_project(&self, people: &Snapshot, id: &AssistantId) -> Option<&ProjectId> {
        if !self.members.contains(id) { return None; }
        let one = people.get(id)?;
        let project = self.personal.get(id).unwrap_or(&self.project_id);
        let folder = one.opening_folder(Some(project), None)?;
        if project != &self.project_id && owner_of_home(folder.to_str()?).as_ref() != Some(id) { return None; }
        Some(project)
    }

    pub fn unread(&self) -> u64 {
        self.history.reply_seq.saturating_sub(self.last_read_seq)
    }

    pub(super) fn valid(&self) -> bool {
        RoomId::parse(self.id.as_str()).is_some()
            && !self.members.is_empty()
            && self.personal.iter().all(|(id, scope)| self.members.contains(id) && scope != &self.project_id)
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
