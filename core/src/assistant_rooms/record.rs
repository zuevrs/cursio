//! Stable room identity and the path taken by one request.

use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::{record::Assistant, snapshot::Snapshot, store::is_home};
use super::threads::{ReplyMode, RoomHistory, RoomThreadId, ThreadRef};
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
    pub(super) generation: u64,
    #[serde(default)]
    pub history: RoomHistory,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) main_title: String,
    #[serde(default)]
    pub reply_mode: ReplyMode,
    #[serde(default)]
    pub selected: RoomThreadId,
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
            generation: 0,
            history: Default::default(),
            main_title: String::new(),
            reply_mode: ReplyMode::All,
            selected: RoomThreadId::Main,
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
        self.threads().fold(0, |sum, t| sum.saturating_add(t.unread()))
    }

    pub(super) fn session_at(&self, thread: &RoomThreadId, id: &AssistantId, topic: usize) -> String {
        let project = self.scopes.get(id).unwrap_or(&self.project_id);
        match thread {
            RoomThreadId::Main => format!("{}:{}:{}:{}", self.id.as_str(), topic, id, project),
            RoomThreadId::Branch(key) => format!("{}:{}:{topic}:{id}:{project}", self.id.as_str(), key.as_str()),
        }
    }

    pub(super) fn migrate(&mut self) {
        if self.main_title.is_empty() { self.main_title = super::threads::initial_title(&self.history); }
        let Some(mut turn) = self.turn.take() else { return };
        if let Some(old) = turn.legacy.take() {
            self.generation = old.generation;
            for (index, speaker) in old.remaining.into_iter().enumerate() {
                let mut row = Delivery::root(speaker.clone(), format!("{}:{index}", turn.request_id), old.generation,
                    self.session_at(&RoomThreadId::Main, &speaker, self.history.dividers().len()));
                if index == 0 && old.uncertain { row.state = State::Uncertain; }
                turn.deliveries.push(row);
            }
        }
        self.turn = Some(turn);
    }

    pub(super) fn valid(&self) -> bool {
        let mut ids = HashSet::new();
        RoomId::parse(self.id.as_str()).is_some()
            && !self.members.is_empty()
            && self.scopes.iter().all(|(id, scope)| self.members.contains(id) && scope != &self.project_id)
            && self.threads().all(|t| ids.insert(t.id)
                && (t.id == &RoomThreadId::Main || RoomId::parse(t.id.as_str()).is_some())
                && crate::graphemes::head(t.title, 120) == t.title
                && t.last_read_seq <= t.history.reply_seq && t.history.valid()
                && t.turn.is_none_or(|turn| turn.valid(self, &t)))
            && ids.contains(&self.selected)
            && !matches!(&self.reply_mode, ReplyMode::Single(id) if !self.members.contains(id))
            && !self.title.trim().is_empty()
            && crate::graphemes::head(&self.title, 120) == self.title
            && self.members.iter().collect::<HashSet<_>>().len() == self.members.len()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum State {
    Queued,
    Uncertain,
    Confirmed,
    Skipped,
    NoReply,
    Failed,
    Stopped,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub speaker: AssistantId,
    pub operation_id: String,
    pub generation: u64,
    pub session: String,
    pub state: State,
    pub(super) chain: HandoffChain,
    pub(super) parent: Option<String>,
}

impl Delivery {
    pub(super) fn root(speaker: AssistantId, operation_id: String, generation: u64, session: String) -> Self {
        Self {
            session, chain: HandoffChain::start(speaker.clone()), speaker,
            operation_id, generation, state: State::Queued, parent: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    generation: u64,
    remaining: Vec<AssistantId>,
    uncertain: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub id: RoomId,
    pub path: String,
    pub bytes: u64,
    pub modified: std::time::SystemTime,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "WireTurn")]
pub(super) struct RoomTurn {
    pub request_id: String,
    pub deliveries: Vec<Delivery>,
    pub audience: Vec<AssistantId>,
    pub attachments: Vec<Attachment>,
    #[serde(skip)]
    legacy: Option<Legacy>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireTurn {
    Current(Current),
    Old { request_id: String, #[serde(flatten)] legacy: Legacy },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Current {
    request_id: String,
    deliveries: Vec<Delivery>,
    audience: Vec<AssistantId>,
    attachments: Vec<Attachment>,
}

impl From<WireTurn> for RoomTurn {
    fn from(value: WireTurn) -> Self {
        match value {
            WireTurn::Current(Current { request_id, deliveries, audience, attachments }) =>
                Self { request_id, deliveries, audience, attachments, legacy: None },
            WireTurn::Old { request_id, legacy } =>
                Self { request_id, deliveries: vec![], audience: vec![], attachments: vec![], legacy: Some(legacy) },
        }
    }
}

impl RoomTurn {
    pub(super) fn new(request_id: String, deliveries: Vec<Delivery>, audience: Vec<AssistantId>) -> Self {
        Self { request_id, deliveries, audience, attachments: Vec::new(), legacy: None }
    }

    pub(super) fn retain(&mut self, members: &[AssistantId]) {
        self.audience.retain(|id| members.contains(id));
        self.deliveries.retain(|row| members.contains(&row.speaker));
    }

    fn valid(&self, room: &Room, thread: &ThreadRef<'_>) -> bool {
        let mut operations = HashSet::new();
        let mut roots = HashSet::new();
        let mut handoffs = HashSet::new();
        self.legacy.is_none() && !room.archived && !self.request_id.trim().is_empty() && self.request_id.len() <= 200
            && thread.generation < u64::MAX && !self.deliveries.is_empty()
            && thread.history.request(&self.request_id).is_some_and(|text| !text.trim().is_empty())
            && self.audience.iter().all(|id| room.members.contains(id))
            && self.attachments.len() <= 8 && self.attachments.iter().all(|file| RoomId::parse(file.id.as_str()).is_some())
            && self.deliveries.iter().all(|row| {
                let chain = &row.chain.0;
                room.members.contains(&row.speaker) && row.session == room.session_at(thread.id, &row.speaker, thread.history.dividers().len())
                    && row.generation <= thread.generation && !row.operation_id.is_empty() && row.operation_id.len() <= 256
                    && operations.insert(&row.operation_id) && chain.last() == Some(&row.speaker)
                    && chain.len() <= 5 && chain.iter().collect::<HashSet<_>>().len() == chain.len()
                    && if row.parent.is_some() {
                        chain.len() > 1 && self.audience.contains(&row.speaker) && handoffs.insert(&row.speaker)
                    } else {
                        chain.len() == 1 && roots.insert(&row.speaker)
                            && (!matches!(row.state, State::Queued | State::Uncertain)
                                || thread.history.unanswered(&self.request_id, std::slice::from_ref(&row.speaker)))
                    }
            })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TurnReservation {
    pub speaker: AssistantId,
    pub request_id: String,
    pub generation: u64,
    pub operation_id: String,
    pub session: String,
    pub expires_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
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
