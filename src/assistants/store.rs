//! The assistants of a person on this computer, on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW,
//! make the change to that copy, and write it whole (`file::save`). So two changes made at the same moment are made one after the other and neither is lost, and a change that
//! a rule refuses writes nothing. A change that depends on what the caller saw (a form that was opened and is saved later) says the revision it was made from, and is
//! refused as `Fault::Stale` when the assistant has changed since.

use super::file;
use super::id::AssistantId;
use super::record::Draft;
use super::snapshot::Snapshot;
use super::Fault;
use std::path::PathBuf;

/// A handle on the file of the assistants. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Store {
    file: PathBuf,
    clock: fn() -> u64,
}

impl Store {
    /// The assistants of this person on this computer.
    pub fn here() -> Store {
        Store::at(file::place())
    }

    /// The assistants kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Store {
        Store { file, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(test)]
    pub fn with_clock(self, clock: fn() -> u64) -> Store {
        Store { clock, ..self }
    }

    /// The assistants as the file holds them now. A file that cannot be read is kept beside itself and the answer is no assistants (`Snapshot::found` says so); one that a newer build
    /// wrote is left as it is and the answer is none as well, until that build is back.
    pub fn read(&self) -> Snapshot {
        Snapshot::from_loaded(file::load(&self.file))
    }

    /// Makes `change` to the newest copy of the assistants and writes the result whole, or writes nothing when `change` says no or the file may not be written over. `change` is given the
    /// copy and the moment now (seconds since 1970).
    pub fn change<T>(&self, change: impl FnOnce(&mut Snapshot, u64) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let _turn = crate::install::hold(&self.file);
        let mut snapshot = Snapshot::from_loaded(file::load(&self.file));
        if let Some(fault) = snapshot.found().forbids_writing() {
            return Err(fault);
        }
        let made = change(&mut snapshot, (self.clock)())?;
        let doc = snapshot.to_doc(snapshot.revision() + 1)?;
        file::save(&self.file, &doc)?;
        Ok(made)
    }

    /// Makes the assistant that `draft` says, and says its id.
    pub fn create(&self, draft: Draft) -> Result<AssistantId, Fault> {
        self.change(|snapshot, now| snapshot.create(draft, now))
    }

    /// Gives the assistant `id`, as it was seen at revision `seen` (`Assistant::revision`), the name `name`: the same assistant under another name (`naming`).
    pub fn rename(&self, id: &AssistantId, name: &str, seen: u64) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.rename(id, name, seen, now))
    }

    /// Lets the assistant `id` go of a name that it had before, so that another assistant of its scope may be given it.
    pub fn release_former_name(&self, id: &AssistantId, name: &str) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.release_former_name(id, name, now))
    }
}
