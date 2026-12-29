//! The folders of the Projects on the disk: the one place that reads the file and the one that writes it.
//!
//! Every change is made the same way: take the turn to change the folder (`install::hold`, shared by two windows and by Cursio and the programs it starts), read the file as it is NOW, make the change
//! to that copy, and write it whole (`file::save`). So two changes made at the same moment are made one after the other and neither is lost, and a change that a rule refuses writes nothing. A handle holds no copy
//! of what is in the file: every read asks the file, so a window that was opened long ago sees what another changed since.
//!
//! Nothing here looks beside a folder to find one: a folder is found by the id that was made when it was added, and by nothing else.

use super::file::{self, Doc, Found, Loaded};
use super::standing::{self, Refused};
use super::{Folder, FolderId, Project, MOST_PROJECTS};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Why the folders could not be read or changed. Each says what is the matter, so that a person can mend it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A rule refused the folder.
    Refused(Refused),
    /// A newer build wrote the file (this is its version): it is left as it is until that build is back.
    Newer(u64),
    /// The file could not be read and could not be kept either (the words say why): nothing is written over it.
    Unreadable(String),
    /// The disk would not take the write (the words say why).
    Disk(String),
    /// The file would grow past the most that is ever read: no more Projects are given folders.
    TooBig,
}

impl From<Refused> for Fault {
    fn from(refused: Refused) -> Fault {
        Fault::Refused(refused)
    }
}

/// What the file held when it was read, with each Project as a Project and the rows that were not one kept apart.
#[derive(Clone, Debug)]
pub struct Snapshot {
    doc: Doc,
    found: Found,
    projects: Vec<Project>,
}

impl Snapshot {
    /// The Projects of a file that was read. A row that is no Project goes to `unread` and is written back as it was.
    pub fn from_loaded(loaded: Loaded) -> Snapshot {
        let Loaded { mut doc, found } = loaded;
        let mut projects = Vec::new();
        for row in std::mem::take(&mut doc.projects) {
            match serde_json::from_value::<Project>(row.clone()) {
                Ok(project) if !project.root.is_empty() => projects.push(project),
                _ => doc.unread.push(row),
            }
        }
        Snapshot { doc, found, projects }
    }

    /// What reading found.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// How many times the file was written.
    pub fn revision(&self) -> u64 {
        self.doc.revision
    }

    /// Every Project that keeps folders, in the order that they were first given one.
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// The folders that the Project at `root` of the Computer `computer` (empty for this one) keeps: none where it keeps none, which is every Project that was never given one. `root` is matched
    /// by its words (`Project::is_of`); `folders_for` is the same where the name of the folder may be another spelling of the place.
    pub fn folders_of(&self, computer: &str, root: &Path) -> &[Folder] {
        self.projects.iter().find(|project| project.is_of(computer, root)).map_or(&[], |project| project.folders.as_slice())
    }

    /// `folders_of`, and where no Project has the words of `root` the place that `root` really is (a link in its name followed): the disk is asked, and a place that is not there has none.
    pub fn folders_for(&self, computer: &str, root: &Path) -> &[Folder] {
        let plain = self.folders_of(computer, root);
        if !plain.is_empty() || self.projects.is_empty() {
            return plain;
        }
        crate::os_fs::canonical(root).map_or(&[], |real| self.folders_of(computer, &real))
    }

    /// The folder with this id and the Project that keeps it, where it is kept.
    pub fn folder(&self, id: &str) -> Option<(&Project, &Folder)> {
        self.projects.iter().find_map(|project| project.folders.iter().find(|folder| folder.id == id).map(|folder| (project, folder)))
    }

    fn taken(&self, id: &str) -> bool {
        self.projects.iter().any(|project| project.folders.iter().any(|folder| folder.id == id))
    }

    /// The file as it is written for this copy: the revision after the one that was read, every Project and every row that was not one.
    fn to_doc(&self, revision: u64) -> Result<Doc, Fault> {
        let mut doc = self.doc.clone();
        doc.revision = revision;
        doc.projects = self.projects.iter().map(|project| serde_json::to_value(project).map_err(|error| Fault::Disk(error.to_string()))).collect::<Result<Vec<Value>, Fault>>()?;
        Ok(doc)
    }

    /// Adds the folder `chosen` to the Project at `root`, as it is now (`standing::admit`). A Project that kept none is made.
    fn add(&mut self, computer: &str, root: &Path, chosen: &Path, expect: Option<FolderId>, now: u64) -> Result<Folder, Fault> {
        if !computer.is_empty() {
            return Err(Refused::OtherComputer.into());
        }
        let own = match standing::real_folder(root) {
            Ok((own, _)) => own,
            Err(Refused::Unreadable(why)) => return Err(Refused::Unreadable(why).into()),
            Err(_) => return Err(Refused::ProjectMissing.into()),
        };
        let text = own.to_str().ok_or(Refused::NotText)?.to_string();
        let at = self.projects.iter().position(|project| project.is_of(computer, &own));
        if at.is_none() && self.projects.len() >= MOST_PROJECTS {
            return Err(Fault::TooBig);
        }
        let listed = at.map_or(&[][..], |at| self.projects[at].folders.as_slice());
        let id = fresh_id(|id| self.taken(id)).ok_or_else(|| Fault::Disk("no id could be made".to_string()))?;
        let folder = standing::admit(&own, listed, chosen, expect, id, now)?;
        match at {
            Some(at) => self.projects[at].folders.push(folder.clone()),
            None => self.projects.push(Project { computer: computer.to_string(), root: text, folders: vec![folder.clone()], other: Default::default() }),
        }
        Ok(folder)
    }

    /// What `add` would keep, looked at now, and nothing changed: the folder as it would be added, with an id that is never kept. The page shows it before the person says yes.
    pub fn preview(&self, computer: &str, root: &Path, chosen: &Path, now: u64) -> Result<Folder, Fault> {
        self.clone().add(computer, root, chosen, None, now)
    }

    /// Takes the folder `id` away from its Project, and the Project with it where it keeps no more. Only the entry goes: nothing on the disk is touched.
    fn remove(&mut self, id: &str) -> Option<Folder> {
        let at = self.projects.iter().position(|project| project.folders.iter().any(|folder| folder.id == id))?;
        let place = self.projects[at].folders.iter().position(|folder| folder.id == id)?;
        let gone = self.projects[at].folders.remove(place);
        if self.projects[at].folders.is_empty() {
            self.projects.remove(at);
        }
        Some(gone)
    }
}

/// Sixteen random bytes. The system's own generator where it has one; where it has none (a sandbox with no `/dev/urandom`) the keys that every `RandomState` is made with, which differ for every one that is
/// made, and the moment: an id is no secret, it has only to be one that no other folder has.
fn random() -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if crate::os_fs::random_bytes(&mut bytes).is_some() {
        return bytes;
    }
    use std::hash::{BuildHasher as _, Hasher as _};
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    for half in bytes.chunks_mut(8) {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(moment);
        hasher.write_u32(std::process::id());
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes
}

/// The word that every id of a folder begins with, and the digits after it.
pub const ID_WORD: &str = "fld-";
const DIGITS: usize = 32;

/// Whether `text` is the shape of an id of a folder: `fld-` and 32 lower case hexadecimal digits. A word of a start line that is not one is no id.
pub fn is_id(text: &str) -> bool {
    text.strip_prefix(ID_WORD).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// A new id that `taken` does not name. A generator that gives `taken` names sixteen times over is broken, and no id is made.
fn fresh_id(taken: impl Fn(&str) -> bool) -> Option<String> {
    (0..16).map(|_| format!("{ID_WORD}{}", random().iter().map(|byte| format!("{byte:02x}")).collect::<String>())).find(|id| !taken(id))
}

/// A handle on the file of the folders. It holds no copy of what is in it.
#[derive(Clone, Debug)]
pub struct Store {
    file: PathBuf,
    clock: fn() -> u64,
}

impl Store {
    /// The folders of the Projects of this person on this computer.
    pub fn here() -> Store {
        Store::at(file::place())
    }

    /// The folders kept in the file at `file`: how a test, or a computer with its data in another place, says where.
    pub fn at(file: PathBuf) -> Store {
        Store { file, clock: crate::manager_notes::now }
    }

    /// The same with its own clock, for a test that needs to say when things happened.
    #[cfg(any(test, test_support))]
    pub fn with_clock(self, clock: fn() -> u64) -> Store {
        Store { clock, ..self }
    }

    /// The file as it is now. A file that cannot be read is kept beside itself and the answer is no folders (`Snapshot::found` says so); one that a newer build wrote is left as it is and the answer is none as
    /// well, until that build is back.
    pub fn read(&self) -> Snapshot {
        Snapshot::from_loaded(file::load(&self.file))
    }

    /// Makes `change` to the newest copy and writes the result whole, or writes nothing when `change` says no, says that it changed nothing (the `bool`), or the file may not be written over. `change` is
    /// given the copy and the moment now (seconds since 1970).
    fn change<T>(&self, change: impl FnOnce(&mut Snapshot, u64) -> Result<(T, bool), Fault>) -> Result<T, Fault> {
        if let Some(folder) = self.file.parent() {
            crate::atomic_file::make_private_folders(folder).map_err(|error| Fault::Disk(crate::io_words::why(&error)))?;
        }
        let _turn = crate::install::hold(&self.file);
        let mut snapshot = Snapshot::from_loaded(file::load(&self.file));
        if let Some(fault) = snapshot.found().forbids_writing() {
            return Err(fault);
        }
        let (made, changed) = change(&mut snapshot, (self.clock)())?;
        if changed {
            let doc = snapshot.to_doc(snapshot.revision() + 1)?;
            file::save(&self.file, &doc)?;
        }
        Ok(made)
    }

    /// Adds the folder `chosen` to the Project at `root` of the Computer `computer`, and says what was added: the folder is looked at now and what the system calls it is kept with it (`standing::admit`).
    /// `expect` is what the person was shown when they asked to add it: where it is another folder now, nothing is added (`Refused::Changed`).
    pub fn add(&self, computer: &str, root: &Path, chosen: &Path, expect: Option<FolderId>) -> Result<Folder, Fault> {
        self.change(|snapshot, now| snapshot.add(computer, root, chosen, expect, now).map(|folder| (folder, true)))
    }

    /// What adding `chosen` to the Project at `root` would add, looked at now, and nothing written: its real place and what the system calls it, which the page shows before the person says yes. `add` is then
    /// given that very identity, so a folder that is another one by then is refused.
    pub fn preview(&self, computer: &str, root: &Path, chosen: &Path) -> Result<Folder, Fault> {
        let snapshot = self.read();
        if let Some(fault) = snapshot.found().forbids_writing() {
            return Err(fault);
        }
        snapshot.preview(computer, root, chosen, (self.clock)())
    }

    /// Takes the folder `id` away from its Project and says which one it was, or none where it is not kept (taken away already by another window: the same answer, nothing to do). Nothing on the disk is
    /// touched, and no Thread that has the folder loses it before it restarts (`reach`).
    pub fn remove(&self, id: &str) -> Result<Option<Folder>, Fault> {
        self.change(|snapshot, _| {
            let gone = snapshot.remove(id);
            let changed = gone.is_some();
            Ok((gone, changed))
        })
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
