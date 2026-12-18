//! Where a Worktree stood when it was looked at, and what a fact is tied to.

use super::*;

/// How much of a Worktree differs from the commit that it stands on (HEAD).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dirty {
    /// Files that git tracks and that differ from HEAD, staged or not.
    pub edited: usize,
    /// Files that git does not know yet and does not ignore.
    pub fresh: usize,
    /// These are least counts: a list was cut at its bound, or the time ran out before all of it was read.
    #[serde(default, skip_serializing_if = "is_false")]
    pub partly: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Dirty {
    /// Nothing differs from HEAD, and all of it was looked at.
    #[cfg(test)]
    pub fn is_clean(&self) -> bool {
        self.edited == 0 && self.fresh == 0 && !self.partly
    }
}

/// Where a Worktree stood at one look.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    /// The commit that HEAD was on.
    pub revision: String,
    pub dirty: Dirty,
    /// One fingerprint of what differed from the commit the task began from, as the names, kinds, sizes and times of its files, with the revision. Two looks that give the same fingerprint saw the same
    /// files; it is a cheap way to tell that something moved, and it is no proof of what a file holds.
    pub state: String,
    /// The newest time (seconds since 1970) that any of those files was changed, or 0 where none could be asked.
    pub touched: u64,
}

/// What a fact is tied to: the task, the Thread that does it, the Worktree it works in and the commit it began from. A fact that is told with another binding is another task's, and is not taken in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub task: OperationId,
    /// The agent's own name for the Thread that does the work; empty before it started.
    pub thread: String,
    /// The Worktree's name, its branch and its folder, and the commit it was made from; empty for a task with no Worktree.
    pub worktree: String,
    pub branch: String,
    pub path: String,
    pub base: String,
}

/// What differs between two bindings that should be one, the first that is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mismatch {
    /// It is another task.
    Task,
    /// It is another Thread: the task was started again, or the facts are of a Thread that is not the task's.
    Thread,
    /// It is another Worktree: another name, branch or folder.
    Worktree,
    /// The Worktree was made from another commit.
    Base,
}

impl Binding {
    /// What a task is tied to now.
    pub fn of(task: &Operation) -> Binding {
        let place = task.place.as_ref();
        let text = |pick: fn(&Place) -> &String| place.map(|place| pick(place).clone()).unwrap_or_default();
        Binding {
            task: task.id.clone(),
            thread: task.child.as_ref().map(|child| child.native.clone()).unwrap_or_default(),
            worktree: text(|place| &place.name),
            branch: text(|place| &place.branch),
            path: text(|place| &place.path),
            base: text(|place| &place.commit),
        }
    }

    /// The first thing that is not the same in `other`, or none where they are one binding.
    pub fn differs(&self, other: &Binding) -> Option<Mismatch> {
        if self.task != other.task {
            Some(Mismatch::Task)
        } else if self.thread != other.thread {
            Some(Mismatch::Thread)
        } else if (&self.worktree, &self.branch, &self.path) != (&other.worktree, &other.branch, &other.path) {
            Some(Mismatch::Worktree)
        } else if self.base != other.base {
            Some(Mismatch::Base)
        } else {
            None
        }
    }

    /// Whether a Thread that said something is the one that does this task. A task that has not started has no Thread, and nothing is said by it.
    pub fn owns_thread(&self, thread: &str) -> bool {
        !self.thread.is_empty() && self.thread == thread
    }
}

/// What is kept of a result when it is seen, so that a later look can tell whether it still stands: what it was tied to and where the Worktree stood. It holds no file name and no text of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub binding: Binding,
    pub anchor: Anchor,
    /// When it was seen (seconds since 1970).
    pub at: u64,
}
