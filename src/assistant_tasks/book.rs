//! The tasks as one read of the file left them, in memory: what to ask of them, and the changes that are made to a copy before it is written back.
//!
//! A `Book` is made from one read of the file (`Tasks::read`) and is not kept: it is the view of that moment. Whoever changes tasks does it through `Tasks::change`, which reads again under the
//! turn to change the file, makes the change to the newest copy and writes it whole. Nothing here touches a disk, so every rule of what may be done is tested on data alone; the changes
//! themselves are in `life`, `follow`, `ask` and `deliver`, each a topic of its own on this same type.

use super::file::{Doc, Found, Loaded};
use super::id::OperationId;
use super::record::Operation;
use super::{Fault, MOST_UNREAD};
use serde_json::{Map, Value};

/// The tasks of one read of the file.
#[derive(Clone, Debug)]
pub struct Book {
    pub(super) operations: Vec<Operation>,
    /// Rows that no task could be made of (they did not read, or had the id of a task that is there), as they were found.
    pub(super) unread: Vec<Value>,
    /// The keys of the file that this build does not know.
    pub(super) other: Map<String, Value>,
    /// How many times the file had been written when it was read.
    pub(super) revision: u64,
    /// What reading found: a file of a newer build, or one that could not be read, is a book that may not be written back.
    pub(super) found: Found,
    /// Whether a change was made to it: a change that finds everything as it should be writes nothing, so a duplicate event costs no write.
    pub(super) dirty: bool,
}

impl Book {
    /// The tasks that a read of the file holds. A row that cannot be read as a task is not lost: it is kept as it was (`unread`) and written back with the others.
    pub fn from_loaded(loaded: Loaded) -> Book {
        let Loaded { doc, found } = loaded;
        let Doc { revision, operations: rows, unread, other, .. } = doc;
        let mut unread = unread;
        let mut operations: Vec<Operation> = Vec::with_capacity(rows.len());
        for row in rows {
            match serde_json::from_value::<Operation>(row.clone()) {
                Ok(one) if !operations.iter().any(|have| have.id == one.id) => operations.push(one),
                _ => unread.push(row),
            }
        }
        let over = unread.len().saturating_sub(MOST_UNREAD);
        unread.drain(..over);
        Book { operations, unread, other, revision, found, dirty: false }
    }

    /// The file as it is to be written: the tasks, the rows that could not be read, and every key that this build does not know, as they were.
    pub(super) fn to_doc(&self, revision: u64) -> Result<Doc, Fault> {
        let operations = self.operations.iter().map(serde_json::to_value).collect::<Result<Vec<_>, _>>().map_err(|error| Fault::Disk(error.to_string()))?;
        Ok(Doc { version: super::file::VERSION, revision, operations, unread: self.unread.clone(), other: self.other.clone() })
    }

    /// What reading found.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// How many times the file had been written when this was read.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Rows of the file that no task could be made of, as they were found: nothing in them is used, and nothing in them is lost.
    pub fn unread(&self) -> &[Value] {
        &self.unread
    }

    /// Every task, in the order they were made, the ended ones too.
    pub fn all(&self) -> &[Operation] {
        &self.operations
    }

    /// The task with this id.
    pub fn get(&self, id: &OperationId) -> Option<&Operation> {
        self.operations.iter().find(|one| &one.id == id)
    }

    /// The task that the press, event or scheduled run `press` made, where there is one.
    pub fn by_press(&self, press: &str) -> Option<&Operation> {
        self.operations.iter().find(|one| one.press == press)
    }

    /// The task whose own Thread this is, ended or not: where a Thread is a task's, it hands out no work (`Limits`) and nothing it says is taken for its parent's.
    pub fn child_of_thread(&self, host: &str, agent: &str, thread: &str) -> Option<&Operation> {
        self.operations.iter().find(|one| one.host == host && one.executor.agent == agent && one.child.as_ref().is_some_and(|child| child.native == thread))
    }

    /// The tasks that were handed out from the Thread `thread` of `agent` on the Computer `host`, in the order they were made.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn of_thread<'a>(&'a self, host: &'a str, agent: &'a str, thread: &'a str) -> impl Iterator<Item = &'a Operation> {
        self.operations.iter().filter(move |one| one.caller.host == host && one.caller.agent == agent && one.caller.thread == thread)
    }

    /// Replies from the starter arrive outside the lock. Only the claim that
    /// issued the request can record a Thread, a refusal or a Worktree.
    pub(super) fn check_start(&self, id: &OperationId, key: &str) -> Result<(), Fault> {
        let task = &self.operations[self.slot(id)?];
        if task.start.as_ref().is_some_and(|mark| mark.key == key) {
            Ok(())
        } else {
            Err(Fault::NotClaimed(id.clone()))
        }
    }

    /// A delayed acknowledgement must never settle the next round's notice.
    pub(super) fn check_report(&self, id: &OperationId, key: &str) -> Result<(), Fault> {
        let task = &self.operations[self.slot(id)?];
        if id.report_key(task.round) == key {
            Ok(())
        } else {
            Err(Fault::NotClaimed(id.clone()))
        }
    }

    /// The index of the task `id`, or why there is none.
    pub(super) fn slot(&self, id: &OperationId) -> Result<usize, Fault> {
        self.operations.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))
    }

    /// The task at `at` to be changed: asking for it is saying that something is to change, so the book is written back after.
    pub(super) fn op_mut(&mut self, at: usize) -> &mut Operation {
        self.dirty = true;
        &mut self.operations[at]
    }
}

#[path = "siblings.rs"]
mod siblings;
pub(crate) use siblings::SiblingWork;
