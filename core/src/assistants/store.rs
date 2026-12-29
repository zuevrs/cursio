//! The assistants of a person on this computer, on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW,
//! make the change to that copy, and write it whole (`file::save`). So two changes made at the same moment are made one after the other and neither is lost, and a change that
//! a rule refuses writes nothing. A change that depends on what the caller saw (a form that was opened and is saved later) says the revision it was made from, and is
//! refused as `Fault::Stale` when the assistant has changed since.

use super::agent::Part;
use super::binding::Identity;
use super::boundary::{Cleared, Denied};
#[cfg(any(test, test_support))]
use super::boundary;
use super::file;
use super::id::{AssistantId, BindingId, ProjectId};
#[cfg(any(test, test_support))]
use super::lifecycle::Edit;
#[cfg(any(test, test_support))]
use super::record::{Allowed, Draft};
use super::snapshot::Snapshot;
use super::Fault;
use std::path::Path;
use std::path::PathBuf;

/// The folder, beside the file, that holds a folder of its own for each assistant that works in no Project of the person's.
const HOMES: &str = "assistant-homes";

/// Whether `root`, the folder of an allowance, is the folder of its own of some assistant (`Store::home_of`): it is no Project that a person named, so it is not offered, shown or taken back as one.
pub fn is_home(root: &str) -> bool {
    Path::new(root).parent().and_then(Path::parent).and_then(Path::file_name).is_some_and(|name| name == std::ffi::OsStr::new(HOMES))
}

/// The assistant that the folder of its own at `root` was made for. Its id is the folder above the leaf (`Store::home_of`); the leaf is only the name the assistant had when the folder was made, and a rename leaves
/// the folder where it is (an agent keeps its conversations by the place of the folder), so the leaf says whose folder it is no longer, and two folders can have one. None where `root` is no such folder or what
/// stands where the id should is not the shape of one.
pub fn owner_of_home(root: &str) -> Option<AssistantId> {
    if !is_home(root) {
        return None;
    }
    AssistantId::parse(Path::new(root).parent()?.file_name()?.to_str()?)
}

/// A handle on the file of the assistants. It holds no copy of what is in it: every call reads the file, so a window that was opened long ago sees what another changed since.
#[derive(Clone, Debug)]
pub struct Store {
    file: PathBuf,
    availability: PathBuf,
    clock: fn() -> u64,
}

impl Store {
    /// The assistants of this person on this computer.
    pub fn here() -> Store {
        Store { availability: crate::assistant_availability::folder(), ..Store::at(file::place()) }
    }

    /// The assistants kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Store {
        let availability = file.with_file_name("availability");
        Store { file, availability, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(any(test, test_support))]
    pub fn with_clock(self, clock: fn() -> u64) -> Store {
        Store { clock, ..self }
    }

    /// The folder of its own that the assistant `id`, called `name`, works in where no Project is allowed to it: a place made for it alone, in Cursio's own folder beside the file, which is no Project
    /// of the person's, so that nothing of theirs is within reach of its first conversation. The id is what no other assistant has; the leaf is the name, so that a card that says where it works reads it.
    pub fn home_of(&self, id: &AssistantId, name: &str) -> PathBuf {
        let leaf: String = name.chars().filter(|letter| letter.is_alphanumeric() || matches!(letter, ' ' | '-' | '_')).collect();
        let leaf = leaf.trim();
        let base = self.file.parent().map_or_else(|| PathBuf::from(HOMES), |dir| dir.join(HOMES));
        base.join(id.as_str()).join(if leaf.is_empty() { "Assistant" } else { leaf })
    }

    /// What the file looks like from the outside, when it was written and how long it is, with nothing read of it: a window that holds a reading of the file looks at this to know that another
    /// window wrote it since. None where the file is not there.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        let meta = std::fs::metadata(&self.file).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// The assistants as the file holds them now. A file that cannot be read is kept beside itself and the answer is no assistants (`Snapshot::found` says so); one that a newer build
    /// wrote is left as it is and the answer is none as well, until that build is back.
    pub fn read(&self) -> Snapshot {
        Snapshot::from_loaded(file::load(&self.file))
    }

    pub fn inspect(&self) -> Snapshot {
        Snapshot::from_loaded(file::inspect(&self.file))
    }

    /// Makes `change` to the newest copy of the assistants and writes the result whole, or writes nothing when `change` says no or the file may not be written over. `change` is given the
    /// copy and the moment now (seconds since 1970).
    pub fn change<T>(&self, change: impl FnOnce(&mut Snapshot, u64) -> Result<T, Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let turn = crate::install::hold(&self.file);
        if turn.gave_up() {
            return Err(Fault::Disk(tr!("Assistant settings are busy. Try again.").to_string()));
        }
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
    #[cfg(any(test, test_support))]
    pub fn create(&self, draft: Draft) -> Result<AssistantId, Fault> {
        self.change(|snapshot, now| snapshot.create(draft, now))
    }

    /// Gives the assistant `id`, as it was seen at revision `seen` (`Assistant::revision`), the name `name`: the same assistant under another name (`naming`).
    #[cfg(any(test, test_support))]
    pub fn rename(&self, id: &AssistantId, name: &str, seen: u64) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.rename(id, name, seen, now))
    }

    /// Lets the assistant `id` go of a name that it had before, so that another assistant of its scope may be given it.
    #[cfg(any(test, test_support))]
    pub fn release_former_name(&self, id: &AssistantId, name: &str) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.release_former_name(id, name, now))
    }

    /// Allows the assistant `id`, as it was seen at revision `seen`, in the Project at `folder` of its Computer: the folder is looked at now, and what the system calls it is kept with it (`boundary`).
    /// Says what was allowed.
    #[cfg(any(test, test_support))]
    pub fn allow_folder(&self, id: &AssistantId, seen: u64, folder: &Path) -> Result<Allowed, Fault> {
        self.change(|snapshot, now| {
            let host = snapshot.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?.host.clone();
            let allowed = boundary::grant(&host, folder, now).map_err(Fault::Place)?;
            snapshot.grant(id, seen, allowed.clone(), now)?;
            Ok(allowed)
        })
    }

    /// Takes the Project `project` back from the assistant `id`, as it was seen at revision `seen`.
    #[cfg(any(test, test_support))]
    pub fn revoke_project(&self, id: &AssistantId, seen: u64, project: &ProjectId) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.revoke(id, seen, project, now))
    }

    /// Whether the assistant `id` may be used in `folder` of the Computer `host` now: the file is read again, and so is the disk (`boundary`).
    pub fn clear(&self, id: &AssistantId, host: &str, folder: &Path) -> Result<Cleared, Denied> {
        self.read().clear(id, host, folder)
    }

    /// Ties the assistant `id` to `who` for `part` in `project`, and says the binding: the one in use where it is for the same identity, else a new one that carries nothing of the old (`binding`).
    pub fn bind(&self, id: &AssistantId, part: Part, project: &ProjectId, who: &Identity) -> Result<BindingId, Fault> {
        self.change(|snapshot, now| snapshot.bind(id, part, project, who, now))
    }

    /// Records the agent's own name for the conversation of a binding.
    pub fn attach_conversation(&self, id: &AssistantId, binding: &BindingId, conversation: &str) -> Result<(), Fault> {
        self.change(|snapshot, _| snapshot.attach_conversation(id, binding, conversation))
    }

    /// Records a task that was given in a binding, and what the agent calls it where it says.
    pub fn attach_task(&self, id: &AssistantId, binding: &BindingId, task: &str, native: Option<&str>) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.attach_task(id, binding, task, native, now))
    }

    /// Ends a binding on purpose.
    pub fn close_binding(&self, id: &AssistantId, binding: &BindingId) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.close_binding(id, binding, now))
    }

    /// Ends every binding that was made on an account of an agent that is gone, for every assistant, and says how many ended.
    #[cfg(any(test, test_support))]
    pub fn end_account(&self, host: &str, agent: &str, account: &str) -> Result<usize, Fault> {
        self.change(|snapshot, now| Ok(snapshot.end_account(host, agent, account, now)))
    }

    /// Changes the assistant `id`, as it was seen at revision `seen`, as the form `edit` says (`lifecycle`).
    #[cfg(any(test, test_support))]
    pub fn edit(&self, id: &AssistantId, seen: u64, edit: Edit) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.edit(id, edit, seen, now))
    }

    /// Puts the assistant `id`, as it was seen at revision `seen`, away: it is kept whole and is out of every list and use until it is brought back.
    pub fn archive(&self, id: &AssistantId, seen: u64) -> Result<(), Fault> {
        self.change(|snapshot, now| snapshot.archive(id, seen, now))
    }

    /// Brings the assistant `id` back, with its name or with `rename` (`lifecycle`).
    pub fn restore(&self, id: &AssistantId, seen: u64, rename: Option<&str>) -> Result<(), Fault> {
        self.change(|snapshot, now| {
            snapshot.restore(id, seen, rename, now)?;
            // Publish the inactive switch before exposing the profile. A failed
            // catalog write leaves it archived and a retry can repeat this step.
            crate::assistant_availability::save(&self.availability, id.as_str(), true).map_err(Fault::Disk)?;
            Ok(())
        })
    }

    /// Lets go of the assistant `id`, that was put away, and what it held. No session of an agent or of a Thread is touched.
    #[cfg(any(test, test_support))]
    pub fn let_go(&self, id: &AssistantId, seen: u64) -> Result<(), Fault> {
        self.change(|snapshot, _| snapshot.let_go(id, seen))
    }
}
