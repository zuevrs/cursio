//! Stable room identity and the path taken by one request.

use crate::assistants::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
            revision: 0,
            archived: false,
            last_read_seq: 0,
            history: Default::default(),
            turn: None,
        }
    }

    pub fn unread(&self) -> u64 {
        self.history.reply_seq.saturating_sub(self.last_read_seq)
    }

    pub(super) fn valid(&self) -> bool {
        RoomId::parse(self.id.as_str()).is_some()
            && !self.members.is_empty()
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
