//! One file per room. Lock a stable sibling because atomic replacement changes the data file's identity.

use super::record::Room;
use crate::assistants::id::AssistantId;
use crate::atomic_file;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;

// Up to 128 entries of 16 KiB, including JSON escaping.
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

    pub fn set_members(&mut self, revision: u64, members: Vec<AssistantId>) -> Result<&Room, StoreError> {
        if members.len() < 2 { return Err(StoreError::Invalid); }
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
        self.commit(revision, |room| room.members.push(member))
    }

    pub fn remove_member(&mut self, revision: u64, member: &AssistantId) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.members.retain(|id| id != member))
    }

    pub fn archive(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.archived = true)
    }

    pub fn restore(&mut self, revision: u64) -> Result<&Room, StoreError> {
        self.commit(revision, |room| room.archived = false)
    }
}
