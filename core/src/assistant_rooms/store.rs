//! One file per room. Lock a stable sibling because atomic replacement changes the data file's identity.

use super::record::Room;
use super::delivery::RoomCoordinator;
use super::threads::{ReplyMode, RoomThread, RoomThreadId, initial_title};
use std::sync::Arc;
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

#[derive(Clone)]
pub struct RoomStore {
    path: PathBuf,
    current: Arc<Room>,
}

impl RoomStore {
    fn try_lock(&self, extension: &str) -> Result<File, StoreError> {
        let file = File::options().create(true).truncate(false).read(true).write(true)
            .open(self.path.with_added_extension(extension))?;
        file.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => StoreError::Conflict,
            std::fs::TryLockError::Error(error) => StoreError::Io(error),
        })?;
        Ok(file)
    }

    /// Retain across a broadcast. Individual revisions have a separate, short writer lock.
    pub fn try_turn(&self) -> Result<File, StoreError> {
        self.try_lock("turn")
    }

    pub fn folder(data: &std::path::Path, project: &crate::assistants::id::ProjectId) -> PathBuf {
        if project == Room::home_project() { data.join("rooms") }
        else { data.join("assistant_rooms").join(project.as_str()) }
    }

    fn read(path: &std::path::Path) -> Result<Room, StoreError> {
        let mut bytes = Vec::new();
        File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err(StoreError::Corrupt);
        }
        let mut room: Room = serde_json::from_slice(&bytes).map_err(|_| StoreError::Corrupt)?;
        room.migrate();
        if !room.valid() || room.revision == 0 {
            return Err(StoreError::Corrupt);
        }
        Ok(room)
    }

    pub fn open(path: PathBuf) -> Result<Self, StoreError> {
        let current = Self::read(&path)?;
        Ok(Self { path, current: Arc::new(current) })
    }

    pub fn create(path: PathBuf, mut room: Room) -> Result<Self, StoreError> {
        if room.revision != 0 {
            return Err(StoreError::Invalid);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        room.migrate();
        let mut store = Self { path, current: Arc::new(room) };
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
            || (room.revision == self.current.revision && room != *self.current)
        {
            return Err(StoreError::Conflict);
        }
        Ok(room)
    }

    pub fn reload(&mut self) -> Result<&Room, StoreError> {
        self.current = Arc::new(self.checked_read()?);
        Ok(self.room())
    }

    fn commit(&mut self, expected: u64, change: impl FnOnce(&mut Room)) -> Result<&Room, StoreError> {
        if self.current.revision != expected {
            return Err(StoreError::Conflict);
        }
        let _lock = self.try_lock("lock")?;
        if expected == 0 {
            match fs::symlink_metadata(&self.path) {
                Ok(_) => return Err(StoreError::Conflict),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        } else if self.checked_read()?.revision != expected {
            return Err(StoreError::Conflict);
        }
        let mut next = self.room().clone();
        change(&mut next);
        if !next.valid() {
            return Err(StoreError::Invalid);
        }
        if expected != 0 && next == *self.current {
            return Ok(self.room());
        }
        next.revision = expected.checked_add(1).ok_or(StoreError::Invalid)?;
        let bytes = serde_json::to_vec(&next).map_err(|_| StoreError::Invalid)?;
        if bytes.len() as u64 > LIMIT {
            return Err(StoreError::Invalid);
        }
        atomic_file::write(&self.path, &bytes, atomic_file::PRIVATE)?;
        self.current = Arc::new(next);
        Ok(self.room())
    }

    pub fn coordinator(&self, id: &RoomThreadId) -> Option<RoomCoordinator> {
        RoomCoordinator::for_thread(self.current.clone(), id)
    }

    pub fn sync(&self, turns: &mut RoomCoordinator) -> Result<Vec<super::record::TurnReservation>, StoreError> {
        turns.sync_snapshot(self.current.clone()).map_err(|_| StoreError::Conflict)
    }

    pub fn create_thread(&mut self, revision: u64, id: RoomThreadId) -> Result<&Room, StoreError> {
        if self.current.archived || self.current.thread(&id).is_some() { return Err(StoreError::Invalid); }
        self.commit(revision, |room| {
            room.selected = id.clone();
            room.history.threads.push(RoomThread {
                id, title: String::new(), history: Default::default(), generation: 0, last_read_seq: 0, turn: None,
            });
        })
    }

    pub fn select_thread(&mut self, revision: u64, id: &RoomThreadId) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.selected = id.clone())
    }

    pub fn rename_thread(&mut self, revision: u64, id: &RoomThreadId, title: &str) -> Result<&Room, StoreError> {
        let title = crate::graphemes::head(title.trim(), 120);
        if self.current.archived || title.is_empty() || self.current.thread(id).is_none() { return Err(StoreError::Invalid); }
        self.commit(revision, |room| {
            if let Some(t) = room.history.threads.iter_mut().find(|t| &t.id == id) { t.title = title.into(); }
            else { room.main_title = title.into(); }
        })
    }

    pub fn set_reply_mode(&mut self, revision: u64, mode: ReplyMode) -> Result<&Room, StoreError> {
        if self.current.archived { return Err(StoreError::Invalid); }
        self.commit(revision, |room| room.reply_mode = mode)
    }

    pub fn save_history(&mut self, revision: u64, history: &super::transcript::Transcript) -> Result<&Room, StoreError> {
        self.commit(revision, |room| {
            let (target, title) = if let Some(t) = room.history.threads.iter_mut().find(|t| t.id == room.selected) {
                (&mut t.history, &mut t.title)
            } else { (&mut room.history.main, &mut room.main_title) };
            if title.is_empty() { *title = initial_title(history); }
            *target = history.clone();
        })
    }

    /// The revision fences stale owners. A completion always updates the
    /// coordinator's own Thread, even after another one has been selected.
    pub fn save_turns(&mut self, turns: &RoomCoordinator) -> Result<&Room, StoreError> {
        if turns.room() != self.room() { return Err(StoreError::Conflict); }
        self.commit(turns.room().revision, |room| {
            let (history, title, turn, generation) = if turns.thread_id() == &RoomThreadId::Main {
                (&mut room.history.main, &mut room.main_title, &mut room.turn, &mut room.generation)
            } else {
                let t = room.history.threads.iter_mut().find(|t| &t.id == turns.thread_id()).expect("stored Thread");
                (&mut t.history, &mut t.title, &mut t.turn, &mut t.generation)
            };
            *history = turns.history().clone();
            if title.is_empty() { *title = initial_title(history); }
            *turn = turns.checkpoint();
            *generation = turns.generation();
        })
    }

    pub fn mark_read(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.mark_thread_read(revision, &self.current.selected.clone())
    }

    pub fn mark_thread_read(&mut self, revision: u64, id: &RoomThreadId) -> Result<&Room, StoreError> {
        if self.current.thread(id).is_none() { return Err(StoreError::Invalid); }
        self.commit(revision, |room| {
            if let Some(t) = room.history.threads.iter_mut().find(|t| &t.id == id) { t.last_read_seq = t.history.reply_seq; }
            else { room.last_read_seq = room.history.reply_seq; }
        })
    }

    pub fn set_members(&mut self, revision: u64, members: Vec<AssistantId>) -> Result<&Room, StoreError> {
        self.commit(revision, |room| {
            for slot in std::iter::once(&mut room.turn).chain(room.history.threads.iter_mut().map(|t| &mut t.turn)) {
                if let Some(turn) = slot {
                    turn.retain(&members);
                    if turn.deliveries.is_empty() { *slot = None; }
                }
            }
            if matches!(&room.reply_mode, ReplyMode::Single(id) if !members.contains(id)) {
                room.reply_mode = ReplyMode::Mentions;
            }
            room.scopes.retain(|id, _| members.contains(id));
            room.members = members;
        })
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        let _lock = self.try_lock("lock")?;
        if !self.current.archived || self.checked_read()? != *self.current {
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

    pub fn add_selected(&mut self, revision: u64, one: &crate::assistants::record::Assistant) -> Result<&Room, StoreError> {
        let project = Room::candidate(one, &self.current.project_id).ok_or(StoreError::Invalid)?.clone();
        self.commit(revision, |room| {
            if project != room.project_id { room.scopes.insert(one.id.clone(), project); }
            room.members.push(one.id.clone());
        })
    }

    pub fn remove_member(&mut self, revision: u64, member: &AssistantId) -> Result<&Room, StoreError> {
        if !self.current.members.contains(member) { return Err(StoreError::Invalid); }
        let mut members = self.current.members.clone();
        members.retain(|id| id != member);
        self.set_members(revision, members)
    }

    pub fn archive(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| {
            room.archived = true;
            for t in &mut room.history.threads { t.turn = None; }
            room.turn = None;
        })
    }

    pub fn restore(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.archived = false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_rooms::delivery::{DeliveryError, RoomCoordinator};
    use crate::assistant_rooms::{record::RoomId, transcript::{RoomEntry, Sender}};
    use crate::assistants::id::ProjectId;

    fn create(label: &str) -> RoomStore {
        let path = crate::testkit::scratch::fresh(label).join("room.json");
        let project = ProjectId::of("", path.parent().unwrap());
        let room = Room::new(RoomId::fresh().unwrap(), "Review", project, vec![AssistantId::fresh(|_| false).unwrap()]);
        RoomStore::create(path, room).unwrap()
    }

    #[test]
    fn concurrent_delivery_and_writer_contention_return_without_waiting() {
        let mut store = create("room-contention");
        let owner = store.try_turn().unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        turns.reserve(store.room().members[0].clone(), "r", "ask", 0).unwrap();
        let writer = store.try_lock("lock").unwrap();
        let mut peer = store.clone();
        let (send, receive) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let busy = matches!(peer.try_turn(), Err(StoreError::Conflict))
                && matches!(peer.save_turns(&turns), Err(StoreError::Conflict))
                && matches!(peer.delete(), Err(StoreError::Conflict));
            let _ = send.send(busy);
            turns
        });
        assert!(receive.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(2))).unwrap());
        drop(writer);
        let turns = worker.join().unwrap();
        store.save_turns(&turns).unwrap();
        drop(owner);
        let _new_owner = store.try_turn().unwrap();
        assert_eq!(RoomCoordinator::new(store.room().clone()).pending(), 1);
    }

    #[test]
    fn stop_during_a_checkpoint_wins_over_the_late_save_and_reopen() {
        let mut store = create("room-stop-save");
        let _owner = store.try_turn().unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let speaker = store.room().members[0].clone();
        let lease = turns.reserve(speaker, "r", "ask", 0).unwrap();
        turns.sending(&lease).unwrap();
        let writing = turns.clone();
        assert_eq!(turns.interrupt(), [lease.clone()]);
        turns.sync(store.save_turns(&writing).unwrap()).unwrap();
        assert_eq!(turns.finish(&lease, "late", 1), Err(DeliveryError::Stale));
        store.save_turns(&turns).unwrap();
        let mut reopened = RoomCoordinator::new(RoomStore::open(store.path).unwrap().room().clone());
        assert_eq!(reopened.pending(), 0);
        assert!(reopened.retry(2).is_none());
        assert!(!reopened.fill_ready(2));
    }

    #[test]
    fn personal_members_run_in_separate_folders_even_after_reopening() {
        use crate::assistants::fixtures::{personal, place, store_at};
        let people = store_at(&place("two-homes"));
        let make = |name| {
            let id = people.create(personal(name)).unwrap();
            let home = people.home_of(&id, name);
            std::fs::create_dir_all(&home).unwrap();
            let grant = people.allow_folder(&id, people.read().get(&id).unwrap().revision, &home).unwrap();
            (id, grant.project)
        };
        let (a, first) = make("aaa");
        let (b, second) = make("ммм");
        assert_ne!(first, second);
        let selected = vec![a.clone(), b.clone()];
        let snapshot = people.read();
        let room = Room::from_selection(RoomId::fresh().unwrap(), "", first.clone(), selected.clone(), &snapshot).unwrap();
        assert!(room.title.contains("aaa") && room.title.contains("ммм"));
        assert_eq!(&room.project_id, Room::home_project());
        let data = crate::testkit::scratch::fresh("room-homes");
        let path = RoomStore::folder(&data, &room.project_id).join(room.id.as_str()).with_extension("json");
        assert_eq!(path.parent().unwrap(), data.join("rooms"));
        let mut store = RoomStore::create(path.clone(), room).unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let lease = turns.address(&selected, "request", "review", 1).unwrap();
        assert_eq!(turns.room().member_project(&snapshot, &lease.speaker), Some(&first));
        turns.finish(&lease, "first answer", 2).unwrap();
        store.save_turns(&turns).unwrap();
        let mut store = RoomStore::open(path).unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let next = turns.next_turn(3).unwrap();
        assert_eq!(next.speaker, b);
        assert_eq!(turns.room().member_project(&snapshot, &next.speaker), Some(&second));
        turns.finish(&next, "second answer", 4).unwrap();
        let room = store.save_turns(&turns).unwrap();
        assert_eq!(room.history.entries().len(), 3);
        people.archive(&b, snapshot.get(&b).unwrap().revision).unwrap();
        assert!(room.member_project(&people.read(), &b).is_none());
    }

    // A bot from another Project can now join. Its own grant must survive
    // reopening without conferring either Project on the other bot.
    #[test]
    fn separate_projects_use_cursio_home_and_revalidate_each_scope() {
        use crate::assistants::fixtures::{empty, of_project};
        let mut people = empty();
        let a = people.create(of_project("River", "/work/here"), 1).unwrap();
        let b = people.create(of_project("Sky", "/work/other"), 1).unwrap();
        let here = people.get(&a).unwrap().allowed[0].project.clone();
        let other = people.get(&b).unwrap().allowed[0].project.clone();
        let members = vec![a.clone(), b.clone()];
        let room = Room::from_selection(RoomId::fresh().unwrap(), "Review", here.clone(), members.clone(), &people).unwrap();
        assert_eq!(&room.project_id, Room::home_project());
        let data = crate::testkit::scratch::fresh("room-projects");
        let path = RoomStore::folder(&data, &room.project_id).join("room.json");
        RoomStore::create(path.clone(), room).unwrap();
        let store = RoomStore::open(path).unwrap();
        assert_eq!(store.room().member_project(&people, &a), Some(&here));
        assert_eq!(store.room().member_project(&people, &b), Some(&other));
        let revision = people.get(&b).unwrap().revision;
        people.archive(&b, revision, 2).unwrap();
        assert_eq!(store.room().member_project(&people, &b), None);
        assert!(Room::from_selection(RoomId::fresh().unwrap(), "", here, members, &people).is_none());
    }

    #[test]
    fn a_revoked_folder_cannot_be_replaced_on_retry_by_a_different_grant() {
        use crate::assistants::fixtures::{allowed, empty, of_project, personal};
        let mut people = empty();
        let a = people.create(of_project("River", "/work/here"), 1).unwrap();
        let b = people.create(personal("Mira"), 1).unwrap();
        let here = people.get(&a).unwrap().allowed[0].project.clone();
        let other = allowed("/work/other");
        people.grant(&b, people.get(&b).unwrap().revision, other.clone(), 2).unwrap();
        let room = Room::from_selection(RoomId::fresh().unwrap(), "", here.clone(), vec![a, b.clone()], &people).unwrap();
        assert_eq!(room.member_project(&people, &b), Some(&other.project));
        people.revoke(&b, people.get(&b).unwrap().revision, &other.project, 3).unwrap();
        people.grant(&b, people.get(&b).unwrap().revision, allowed("/work/here"), 4).unwrap();
        assert_eq!(Room::candidate(people.get(&b).unwrap(), &here), Some(&here));
        assert_eq!(room.member_project(&people, &b), None);
    }

    #[test]
    fn only_a_shared_local_project_uses_the_project_index() {
        use crate::assistants::fixtures::{empty, of_project, personal};
        let mut people = empty();
        let a = people.create(of_project("River", "/work/here"), 1).unwrap();
        let b = people.create(of_project("Sky", "/work/here"), 1).unwrap();
        let c = people.create(personal("Mira"), 1).unwrap();
        let here = people.get(&a).unwrap().allowed[0].project.clone();
        let select = |members| Room::from_selection(RoomId::fresh().unwrap(), "", here.clone(), members, &people);
        assert!(select(vec![a.clone()]).is_none());
        assert!(select(vec![a.clone(), a.clone()]).is_none());
        assert_eq!(select(vec![a.clone(), b.clone()]).unwrap().project_id, here);
        let room = select(vec![a.clone(), b, c.clone()]).unwrap();
        assert_eq!(&room.project_id, Room::home_project());
        assert_eq!(room.member_project(&people, &a), Some(&here));
        assert_eq!(room.member_project(&people, &c), None);
    }

    #[test]
    fn room_commands_leave_a_visible_boundary_without_sending_the_recap() {
        use super::super::transcript::{DisplayRow, TopicDivider};
        let mut store = create("room-divider");
        let members = store.room().members.clone();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let lease = turns.address(&members, "one", "old request", 1).unwrap();
        turns.finish(&lease, "old reply", 2).unwrap();
        for command in ["/new @plan", "/new"] {
            turns.new_topic(TopicDivider::from_command(command, None, 3).unwrap()).unwrap();
        }
        store.save_turns(&turns).unwrap();
        let restored = RoomStore::open(store.path).unwrap();
        let turns = RoomCoordinator::new(restored.room().clone());
        assert!(turns.request().is_none() && turns.history().context(&members[0]).is_empty());
        assert!(matches!(turns.history().recent().as_slice(),
            [DisplayRow::Message(_), DisplayRow::Message(_), DisplayRow::Topic(first, Some(last)), DisplayRow::Topic(second, None)]
            if first.title == "@plan" && last.text == "old reply" && second.title.is_empty()));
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

    fn save(store: &mut RoomStore, turns: &mut RoomCoordinator, sending: bool) {
        if sending {
            let lease = turns.active().unwrap().clone();
            turns.sending(&lease).unwrap();
        }
        let saved = store.save_turns(turns).unwrap();
        turns.sync(saved).unwrap();
    }

    #[test]
    fn interruption_between_members_keeps_the_request_and_one_copy_of_each_answer() {
        let mut store = create("room-resume");
        let second = AssistantId::fresh(|_| false).unwrap();
        store.add_member(1, second.clone()).unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let first = turns.address(&store.room().members, "r", "@all review", 10).unwrap();
        save(&mut store, &mut turns, false);
        save(&mut store, &mut turns, true);
        turns.finish(&first, "first answer", 11).unwrap();
        save(&mut store, &mut turns, false);
        let mut reopened = RoomStore::open(store.path.clone()).unwrap();
        let mut recovered = RoomCoordinator::new(reopened.room().clone());
        assert_eq!(recovered.request(), Some("@all review"));
        assert_eq!(recovered.pending(), 1);
        let next = recovered.next_turn(500_000).unwrap();
        assert_eq!(next.speaker, second);
        assert!(next.generation > first.generation);
        assert_eq!(recovered.finish(&first, "late", 500_001), Err(DeliveryError::Stale));
        save(&mut reopened, &mut recovered, true);
        assert!(matches!(store.save_turns(&turns), Err(StoreError::Conflict)));
        recovered.finish(&next, "second answer", 500_002).unwrap();
        assert_eq!(recovered.finish(&next, "again", 500_003), Err(DeliveryError::Stale));
        save(&mut reopened, &mut recovered, false);
        let done = RoomStore::open(store.path).unwrap();
        assert_eq!(done.room().history.entries().map(|e| e.text.as_str()).collect::<Vec<_>>(),
            ["@all review", "first answer", "second answer"]);
        // Keep receipts visible after reopening, with no pending recipients.
        assert_eq!(RoomCoordinator::new(done.room().clone()).pending(), 0);
    }

    #[test]
    fn uncertain_delivery_requires_explicit_retry_and_stop_survives_reopen() {
        let mut store = create("room-uncertain");
        store.add_member(1, AssistantId::fresh(|_| false).unwrap()).unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        let original = turns.address(&store.room().members, "r", "ask", 0).unwrap();
        save(&mut store, &mut turns, true);
        let mut recovered = RoomCoordinator::new(RoomStore::open(store.path.clone()).unwrap().room().clone());
        assert!(recovered.needs_retry());
        // The unsent sibling can proceed before the uncertain recipient is retried.
        let safe = recovered.next_turn(1).unwrap();
        assert_ne!(safe.speaker, original.speaker);
        recovered.finish(&safe, "safe", 1).unwrap();
        let retry = recovered.retry(1).unwrap();
        assert_eq!(retry.speaker, original.speaker);
        assert!(recovered.delivery_uncertain());
        assert_eq!(recovered.finish(&original, "late", 2), Err(DeliveryError::Stale));
        assert_eq!(recovered.stop_room(), Some(retry.clone()));
        assert_eq!(recovered.finish(&retry, "stopped", 3), Err(DeliveryError::Stale));
        save(&mut store, &mut recovered, false);
        let mut done = RoomCoordinator::new(RoomStore::open(store.path).unwrap().room().clone());
        assert!(done.next_turn(4).is_none());
        // Stop preserves the sibling's confirmed reply.
        assert_eq!(done.history().entries().len(), 2);
    }

    #[test]
    fn reopened_work_never_follows_new_members_or_removed_addresses() {
        let mut store = create("room-roster-recovery");
        let removed = store.room().members[0].clone();
        let kept = AssistantId::fresh(|_| false).unwrap();
        store.add_member(1, kept.clone()).unwrap();
        let mut turns = RoomCoordinator::new(store.room().clone());
        turns.address(&store.room().members, "r", "@all review", 1).unwrap();
        save(&mut store, &mut turns, true);
        store.remove_member(3, &removed).unwrap();
        store.add_member(4, AssistantId::fresh(|_| false).unwrap()).unwrap();
        let mut recovered = RoomCoordinator::new(RoomStore::open(store.path.clone()).unwrap().room().clone());
        assert!(!recovered.needs_retry());
        assert_eq!(recovered.next_turn(2).unwrap().speaker, kept);
        assert_eq!(recovered.pending(), 0);
        store.archive(5).unwrap();
        store.restore(6).unwrap();
        assert!(store.room().turn.is_none());
    }
}
