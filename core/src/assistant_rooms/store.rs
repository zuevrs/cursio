//! One file per room. Lock a stable sibling because atomic replacement changes the data file's identity.

use super::record::Room;
use crate::assistants::id::AssistantId;
use crate::atomic_file;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;

// Bound the whole room, including archived topics. Refuse an oversized save without evicting history.
const LIMIT: u64 = 13 * 1024 * 1024;

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    Corrupt,
    Conflict,
    Invalid,
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct RoomStore {
    path: PathBuf,
    current: Room,
}

impl RoomStore {
    fn read(path: &std::path::Path) -> Result<Room, StoreError> {
        let mut bytes = Vec::new();
        File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err(StoreError::Corrupt);
        }
        let room: Room = serde_json::from_slice(&bytes).map_err(|_| StoreError::Corrupt)?;
        if !room.valid() || room.revision == 0 {
            return Err(StoreError::Corrupt);
        }
        Ok(room)
    }

    pub fn open(path: PathBuf) -> Result<Self, StoreError> {
        let current = Self::read(&path)?;
        Ok(Self { path, current })
    }

    pub fn create(path: PathBuf, room: Room) -> Result<Self, StoreError> {
        if room.revision != 0 {
            return Err(StoreError::Invalid);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut store = Self { path, current: room };
        store.commit(0, |_| {})?;
        Ok(store)
    }

    pub fn room(&self) -> &Room {
        &self.current
    }

    fn checked_read(&self) -> Result<Room, StoreError> {
        let room = Self::read(&self.path)?;
        if room.id != self.current.id || room.project_id != self.current.project_id
            || room.revision < self.current.revision
            || (room.revision == self.current.revision && room != self.current)
        {
            return Err(StoreError::Conflict);
        }
        Ok(room)
    }

    pub fn reload(&mut self) -> Result<&Room, StoreError> {
        self.current = self.checked_read()?;
        Ok(self.room())
    }

    fn commit(&mut self, expected: u64, change: impl FnOnce(&mut Room)) -> Result<&Room, StoreError> {
        if self.current.revision != expected {
            return Err(StoreError::Conflict);
        }
        let lock = File::options().create(true).truncate(false).read(true).write(true)
            .open(self.path.with_added_extension("lock"))?;
        lock.lock()?;
        if expected == 0 {
            match fs::symlink_metadata(&self.path) {
                Ok(_) => return Err(StoreError::Conflict),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        } else if self.checked_read()?.revision != expected {
            return Err(StoreError::Conflict);
        }
        let mut next = self.current.clone();
        change(&mut next);
        if !next.valid() {
            return Err(StoreError::Invalid);
        }
        if expected != 0 && next == self.current {
            return Ok(self.room());
        }
        next.revision = expected.checked_add(1).ok_or(StoreError::Invalid)?;
        let bytes = serde_json::to_vec(&next).map_err(|_| StoreError::Invalid)?;
        if bytes.len() as u64 > LIMIT {
            return Err(StoreError::Invalid);
        }
        atomic_file::write(&self.path, &bytes, atomic_file::PRIVATE)?;
        self.current = next;
        Ok(self.room())
    }

    pub fn save_history(&mut self, revision: u64, history: &super::transcript::Transcript) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.history = history.clone())
    }

    pub fn mark_read(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.last_read_seq = room.history.reply_seq)
    }

    pub fn set_members(&mut self, revision: u64, members: Vec<AssistantId>) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.members = members)
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        let lock = File::options().read(true).write(true).open(self.path.with_added_extension("lock"))?;
        lock.lock()?;
        if !self.current.archived || self.checked_read()? != self.current {
            return Err(StoreError::Conflict);
        }
        fs::remove_file(&self.path)?;
        Ok(())
    }

    pub fn add_member(&mut self, revision: u64, member: AssistantId) -> Result<&Room, StoreError> {
        let mut members = self.current.members.clone();
        members.push(member);
        self.set_members(revision, members)
    }

    pub fn remove_member(&mut self, revision: u64, member: &AssistantId) -> Result<&Room, StoreError> {
        if !self.current.members.contains(member) { return Err(StoreError::Invalid); }
        let mut members = self.current.members.clone();
        members.retain(|id| id != member);
        self.set_members(revision, members)
    }

    pub fn archive(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.archived = true)
    }

    pub fn restore(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.archived = false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_rooms::{record::RoomId, transcript::{RoomEntry, Sender}};
    use crate::assistants::id::ProjectId;

    fn create(label: &str) -> RoomStore {
        let path = crate::testkit::scratch::fresh(label).join("room.json");
        let project = ProjectId::of("", path.parent().unwrap());
        let room = Room::new(RoomId::fresh().unwrap(), "Review", project, vec![AssistantId::fresh(|_| false).unwrap()]);
        RoomStore::create(path, room).unwrap()
    }

    #[test]
    fn a_room_can_return_to_one_member_but_never_zero() {
        let mut store = create("room-roster");
        let first = store.room().members[0].clone();
        let other = AssistantId::fresh(|_| false).unwrap();
        assert!(matches!(store.remove_member(1, &first), Err(StoreError::Invalid)));
        assert!(matches!(store.remove_member(1, &other), Err(StoreError::Invalid)));
        store.add_member(1, other.clone()).unwrap();
        assert!(matches!(store.add_member(2, other.clone()), Err(StoreError::Invalid)));
        store.remove_member(2, &first).unwrap();
        assert_eq!(RoomStore::open(store.path).unwrap().room().members, vec![other]);
    }

    #[test]
    fn new_topic_is_searchable_after_rollover_and_restore_but_excludes_old_context() {
        use super::super::transcript::TopicDivider;
        let mut store = create("room-topic");
        let mut history = store.room().history.clone();
        let member = store.room().members[0].clone();
        for n in 0..130 {
            history.append(RoomEntry { sender: Sender::Assistant(member.clone()), timestamp: n,
                text: format!("earlier reply {n}"), turn_id: n.to_string() });
        }
        assert!(TopicDivider::from_command("/newer", None, 130).is_none());
        let divider = TopicDivider::from_command("/new Plans", Some("carry\nonly".into()), 130).unwrap();
        history.new_topic(divider.clone());
        history.append(RoomEntry { sender: Sender::User, timestamp: 131, text: "next".into(), turn_id: "r".into() });
        store.save_history(1, &history).unwrap();
        let restored = RoomStore::open(store.path).unwrap();
        let log = &restored.room().history;
        assert_eq!(log.dividers(), &[(130, divider)]);
        assert_eq!(log.search("EARLIER").count(), 130);
        assert_eq!(log.search("reply 0").next().unwrap().0, 0);
        assert_eq!(restored.room().unread(), 130);
        let context = log.context(&member);
        assert_eq!(context.lines().count(), 2);
        assert!(context.contains("carry") && context.contains("next") && !context.contains("earlier"));
        history.new_topic(TopicDivider::from_command("/new", None, 132).unwrap());
        assert!(history.context(&member).is_empty());
    }

    #[test]
    fn only_replies_advance_unread_even_after_history_rolls_over() {
        let mut store = create("room-unread");
        let mut history = store.room().history.clone();
        let entry = |sender| RoomEntry { sender, timestamp: 7, text: "same".into(), turn_id: "r".into() };
        let reply = entry(Sender::Assistant(store.room().members[0].clone()));
        history.append(entry(Sender::User));
        assert_eq!(store.save_history(1, &history).unwrap().unread(), 0);
        for _ in 0..130 { history.append(reply.clone()); }
        assert_eq!(store.save_history(2, &history).unwrap().unread(), 130);
        let mut reopened = RoomStore::open(store.path.clone()).unwrap();
        assert_eq!(reopened.room().unread(), 130);
        assert_eq!(reopened.mark_read(3).unwrap().unread(), 0);
        assert!(matches!(store.mark_read(3), Err(StoreError::Conflict)));
        history.append(reply);
        assert_eq!(reopened.save_history(4, &history).unwrap().unread(), 1);
        assert_eq!(RoomStore::open(store.path).unwrap().room().unread(), 1);
    }
}
