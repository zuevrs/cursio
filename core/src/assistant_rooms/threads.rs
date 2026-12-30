//! The original transcript stays in its original slot. Search uses one Room-wide
//! offset, while a coordinator only ever receives the transcript for its own id.
use super::record::{Room, RoomId, RoomTurn};
use super::transcript::{RoomEntry, Sender, Transcript};
use crate::assistants::id::AssistantId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum RoomThreadId {
    #[default]
    Main,
    Branch(RoomId),
}

impl RoomThreadId {
    pub fn fresh() -> Option<Self> { RoomId::fresh().map(Self::Branch) }

    pub fn as_str(&self) -> &str {
        match self { Self::Main => "main", Self::Branch(id) => id.as_str() }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum ReplyMode {
    #[default]
    All,
    Mentions,
    Single(AssistantId),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RoomThread {
    pub id: RoomThreadId,
    pub title: String,
    pub history: Transcript,
    pub generation: u64,
    pub last_read_seq: u64,
    pub turn: Option<RoomTurn>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RoomHistory {
    #[serde(flatten)]
    pub(super) main: Transcript,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) threads: Vec<RoomThread>,
}

impl std::ops::Deref for RoomHistory {
    type Target = Transcript;
    fn deref(&self) -> &Transcript { &self.main }
}

impl std::ops::DerefMut for RoomHistory {
    fn deref_mut(&mut self) -> &mut Transcript { &mut self.main }
}

impl RoomHistory {
    pub fn search<'a>(&'a self, query: &str) -> impl Iterator<Item = (usize, &'a RoomEntry)> + 'a {
        let needle = query.to_lowercase();
        std::iter::once(&self.main).chain(self.threads.iter().map(|t| &t.history))
            .flat_map(Transcript::all).enumerate()
            .filter(move |(_, entry)| needle.is_empty() || entry.text.to_lowercase().contains(&needle))
    }
}

pub struct ThreadRef<'a> {
    pub id: &'a RoomThreadId,
    pub title: &'a str,
    pub history: &'a Transcript,
    pub last_read_seq: u64,
    pub(super) generation: u64,
    pub(super) turn: Option<&'a RoomTurn>,
}

impl ThreadRef<'_> {
    pub fn unread(&self) -> u64 { self.history.reply_seq.saturating_sub(self.last_read_seq) }

    pub fn pending(&self) -> bool {
        use super::record::State;
        self.turn.is_some_and(|turn| turn.deliveries.iter().any(|d| matches!(d.state, State::Queued | State::Uncertain)))
    }
}

impl Room {
    pub fn threads(&self) -> impl Iterator<Item = ThreadRef<'_>> {
        std::iter::once(ThreadRef {
            id: &RoomThreadId::Main, title: &self.main_title, history: &self.history.main,
            generation: self.generation, last_read_seq: self.last_read_seq, turn: self.turn.as_ref(),
        }).chain(self.history.threads.iter().map(|t| ThreadRef {
            id: &t.id, title: &t.title, history: &t.history,
            generation: t.generation, last_read_seq: t.last_read_seq, turn: t.turn.as_ref(),
        }))
    }

    pub fn thread(&self, id: &RoomThreadId) -> Option<ThreadRef<'_>> {
        self.threads().find(|t| t.id == id)
    }

    pub fn locate(&self, mut offset: usize, turn: &str) -> Option<(RoomThreadId, usize)> {
        for t in self.threads() {
            let count = t.history.len();
            if offset < count {
                return (t.history.all().nth(offset)?.turn_id == turn).then(|| (t.id.clone(), offset));
            }
            offset -= count;
        }
        None
    }

    pub fn latest_message(&self) -> Option<&RoomEntry> {
        self.threads().filter_map(|t| t.history.all().next_back()).max_by_key(|row| row.timestamp)
    }
}

pub(super) fn initial_title(history: &Transcript) -> String {
    let Some(first) = history.all().find(|row| row.sender == Sender::User) else { return String::new() };
    let text = first.text.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&text, 80).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{delivery::{DeliveryError, RoomCoordinator}, record::Attachment, store::RoomStore};
    use crate::assistants::id::ProjectId;
    use crate::{atomic_file, testkit::scratch};
    use std::path::PathBuf;

    fn fixture() -> (PathBuf, Room, [(AssistantId, String); 2]) {
        let path = scratch::fresh("room-threads").join("room.json");
        let names = ["River", "Sky"].map(|name| (AssistantId::fresh(|_| false).unwrap(), name.to_owned()));
        let room = Room::new(RoomId::fresh().unwrap(), "Review", ProjectId::of("", path.parent().unwrap()),
            names.iter().map(|(id, _)| id.clone()).collect());
        (path, room, names)
    }

    #[test]
    fn legacy_main_keeps_its_session_history_cursor_and_uncertain_delivery() {
        let (path, room, names) = fixture();
        let mut turns = RoomCoordinator::new(room.clone());
        turns.post(&names, "ask", "@River old request", 1, vec![]).unwrap();
        let lease = turns.active().unwrap().clone();
        turns.sending(&lease).unwrap();
        let before = format!("{}:0:{}:{}", room.id.as_str(), names[0].0, room.project_id);
        let mut old = serde_json::to_value(room).unwrap();
        for field in ["main_title", "selected", "reply_mode"] { old.as_object_mut().unwrap().remove(field); }
        old["revision"] = 9.into();
        old["history"] = serde_json::to_value(turns.history()).unwrap();
        old["generation"] = turns.generation().into();
        old["turn"] = serde_json::to_value(turns.checkpoint()).unwrap();
        atomic_file::write(&path, &serde_json::to_vec(&old).unwrap(), atomic_file::PRIVATE).unwrap();
        let mut store = RoomStore::open(path.clone()).unwrap();
        assert_eq!(store.room().reply_mode, ReplyMode::All);
        assert_eq!(store.room().threads().count(), 1);
        assert_eq!(store.room().selected, RoomThreadId::Main);
        store.create_thread(9, RoomThreadId::fresh().unwrap()).unwrap();
        let reopened = RoomStore::open(path).unwrap();
        let mut main = reopened.coordinator(&RoomThreadId::Main).unwrap();
        assert_eq!(main.history(), turns.history());
        assert_eq!(main.retry_one(&lease.operation_id, 3).unwrap().session, before);
    }

    #[test]
    fn matching_titles_never_route_a_reply_retry_stop_attachment_or_read_to_a_sibling() {
        let (path, room, names) = fixture();
        let mut store = RoomStore::create(path.clone(), room).unwrap();
        let a = RoomThreadId::fresh().unwrap();
        let b = RoomThreadId::fresh().unwrap();
        store.create_thread(1, a.clone()).unwrap();
        let mut first = store.coordinator(&a).unwrap();
        let file = Attachment { id: RoomId::fresh().unwrap(), path: "one".into(), bytes: 3, modified: std::time::UNIX_EPOCH };
        first.post(&names, "request-a", "@River same", 1, vec![file.clone()]).unwrap();
        let lease_a = first.active().unwrap().clone();
        first.sending(&lease_a).unwrap();
        store.save_turns(&first).unwrap();
        store.create_thread(3, b.clone()).unwrap();
        store.rename_thread(4, &b, "@River same").unwrap();
        let mut second = RoomCoordinator::new(store.room().clone());
        assert_eq!(second.thread_id(), &b);
        second.post(&names, "request-b", "@River another", 2, vec![]).unwrap();
        let lease_b = second.active().unwrap().clone();
        assert_ne!(lease_a.session, lease_b.session);
        assert_ne!(lease_a.operation_id, lease_b.operation_id);
        second.sending(&lease_b).unwrap();
        store.save_turns(&second).unwrap();
        store.sync(&mut first).unwrap();
        assert_eq!(first.attachments(), &[file]);
        assert!(second.attachments().is_empty());
        assert_eq!(second.finish(&lease_a, "wrong", 3), Err(DeliveryError::Stale));
        first.finish(&lease_a, "answer in A", 3).unwrap();
        store.save_turns(&first).unwrap();
        let mut store = RoomStore::open(path.clone()).unwrap();
        assert_eq!(store.room().thread(&a).unwrap().title, store.room().thread(&b).unwrap().title);
        assert_eq!(store.room().selected, b);
        assert_eq!(store.room().unread(), 1);
        store.mark_read(store.room().revision).unwrap();
        assert_eq!(store.room().unread(), 1);
        let (offset, row) = store.room().history.search("answer in A").next().unwrap();
        assert_eq!(store.room().locate(offset, &row.turn_id), Some((a.clone(), 1)));
        assert!(store.room().locate(offset, &lease_b.operation_id).is_none());
        let mut second = store.coordinator(&b).unwrap();
        assert_eq!(second.history().search("answer in A").count(), 0);
        assert!(second.retry_one(&lease_a.operation_id, 4).is_none());
        assert!(second.next_ready(4).is_none());
        let retry = second.retry_one(&lease_b.operation_id, 4).unwrap();
        assert_eq!(retry.session, lease_b.session);
        assert!(retry.generation > lease_b.generation);
        assert_eq!(second.interrupt(), [retry.clone()]);
        assert_eq!(second.finish(&retry, "late", 5), Err(DeliveryError::Stale));
        store.save_turns(&second).unwrap();
        store.select_thread(store.room().revision, &a).unwrap();
        store.mark_read(store.room().revision).unwrap();
        let store = RoomStore::open(path).unwrap();
        assert_eq!(store.room().unread(), 0);
        assert_eq!(store.coordinator(&a).unwrap().history().search("answer in A").count(), 1);
        assert_eq!(store.coordinator(&b).unwrap().pending(), 0);
    }

    #[test]
    fn stopping_a_retry_does_not_cancel_a_sibling_with_the_same_generation() {
        let (path, room, names) = fixture();
        let mut store = RoomStore::create(path.clone(), room).unwrap();
        let branch = RoomThreadId::fresh().unwrap();
        store.create_thread(1, branch.clone()).unwrap();
        for id in [&RoomThreadId::Main, &branch] {
            let mut turns = store.coordinator(id).unwrap();
            turns.post(&names, "ask", "@River same", 1, vec![]).unwrap();
            let lease = turns.active().unwrap().clone();
            turns.sending(&lease).unwrap();
            store.save_turns(&turns).unwrap();
        }
        let mut store = RoomStore::open(path.clone()).unwrap();
        let mut main = store.coordinator(&RoomThreadId::Main).unwrap();
        let mut other = store.coordinator(&branch).unwrap();
        let a = main.retry(2).unwrap();
        let b = other.retry(2).unwrap();
        assert_eq!(a.generation, b.generation);
        assert_eq!(other.interrupt(), [b.clone()]);
        store.save_turns(&other).unwrap();
        assert!(store.sync(&mut main).unwrap().is_empty());
        assert_eq!(main.active(), Some(&a));
        assert_eq!(other.finish(&b, "stale", 3), Err(DeliveryError::Stale));
        main.finish(&a, "still here", 3).unwrap();
        store.save_turns(&main).unwrap();
        let store = RoomStore::open(path).unwrap();
        assert_eq!(store.room().thread(&RoomThreadId::Main).unwrap().unread(), 1);
        assert_eq!(store.room().thread(&branch).unwrap().unread(), 0);
        assert!(!store.room().threads().any(|t| t.pending()));
    }

    #[test]
    fn saved_routing_fails_closed_even_after_removing_the_selected_bot() {
        let (path, room, names) = fixture();
        let mut store = RoomStore::create(path.clone(), room).unwrap();
        store.set_reply_mode(1, ReplyMode::Mentions).unwrap();
        let mut store = RoomStore::open(path.clone()).unwrap();
        let mut turns = store.coordinator(&RoomThreadId::Main).unwrap();
        for text in ["question", "mail@example.com", "@unknown", "@all @unknown", "@River @unknown"] {
            assert_eq!(turns.post(&names, "no", text, 1, vec![]), Err(DeliveryError::Unavailable));
            assert_eq!(turns.history().entries().len(), 0);
            assert!(turns.active().is_none());
        }
        turns.post(&names, "ok", "@River review", 2, vec![]).unwrap();
        store.save_turns(&turns).unwrap();
        let b = RoomThreadId::fresh().unwrap();
        store.create_thread(store.room().revision, b.clone()).unwrap();
        store.set_reply_mode(store.room().revision, ReplyMode::Single(names[0].0.clone())).unwrap();
        let mut store = RoomStore::open(path.clone()).unwrap();
        let mut turns = store.coordinator(&b).unwrap();
        for text in ["@Sky review", "@all", "@missing"] {
            assert!(turns.post(&names, "no", text, 3, vec![]).is_err());
        }
        turns.post(&names, "one", "question", 4, vec![]).unwrap();
        assert_eq!(turns.leases().count(), 1);
        assert_eq!(turns.active().unwrap().speaker, names[0].0);
        store.save_turns(&turns).unwrap();
        store.remove_member(store.room().revision, &names[0].0).unwrap();
        let store = RoomStore::open(path).unwrap();
        assert_eq!(store.room().reply_mode, ReplyMode::Mentions);
        assert!(store.room().threads().all(|t| !t.pending()));
        let mut turns = store.coordinator(&b).unwrap();
        assert!(turns.post(&names[1..], "no", "question", 5, vec![]).is_err());
    }
}
