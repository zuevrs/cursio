//! How much work may be handed out, so that a task never hands out work without end: how deep, how many at once for a Thread, for an assistant and in all, and how many may wait for a yes.
//!
//! The caps are looked at when a task is written down (what waits for a yes, how deep it is) and again when it is claimed for a start (what runs), each time on the book as it is NOW under the
//! turn to change the file, so that two presses at one moment cannot both take the last place.

use super::book::Book;
use super::phase::Phase;
use super::record::{Caller, Operation};
use crate::assistants::id::AssistantId;
use std::fmt;

/// The caps. They are one value that a caller may be given another of, and the defaults are what a person gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// How deep a task may be: 1 is a task that the Thread of an assistant handed out, which hands out none of its own.
    pub depth: u32,
    /// The most tasks of one Thread that run, or are being started, at once.
    pub per_thread: usize,
    /// The most tasks of one assistant that run at once.
    pub per_owner: usize,
    /// The most tasks that run at once for everyone.
    pub active: usize,
    /// The most tasks of one assistant that wait for a yes.
    pub proposed: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { depth: 1, per_thread: 4, per_owner: 6, active: 12, proposed: 12 }
    }
}

/// Which cap a task ran into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The Thread that handed it out is the Thread of a task, and tasks do not hand out tasks.
    Recursion,
    /// It would be deeper than tasks may be.
    Depth { most: u32 },
    /// The assistant has as many tasks waiting for a yes as it may.
    Proposed { most: usize },
    /// The Thread has as many tasks running as it may.
    PerThread { most: usize },
    /// The assistant has as many tasks running as it may.
    PerOwner { most: usize },
    /// As many tasks are running as may run at once.
    Active { most: usize },
}

impl fmt::Display for Limit {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Limit::Recursion => out.write_str("a task's own Thread does not hand work on to others: ask the assistant that gave it the task"),
            Limit::Depth { most } => write!(out, "work is handed on at most {most} deep"),
            Limit::Proposed { most } => write!(out, "this assistant already has {most} tasks waiting for a yes: answer some of them first"),
            Limit::PerThread { most } => write!(out, "this Thread already has {most} tasks running: wait for one of them to finish"),
            Limit::PerOwner { most } => write!(out, "this assistant already has {most} tasks running: wait for one of them to finish"),
            Limit::Active { most } => write!(out, "{most} tasks are running on this computer: wait for one of them to finish"),
        }
    }
}

fn same_thread(caller: &Caller, other: &Caller) -> bool {
    caller.host == other.host && caller.agent == other.agent && caller.thread == other.thread
}

impl Limits {
    /// How deep a task is that is handed out by `caller`: one more than the task whose Thread `caller` is, where it is one, else 1.
    pub(super) fn depth_of(&self, book: &Book, caller: &Caller) -> Result<u32, Limit> {
        let depth = book.child_of_thread(&caller.host, &caller.agent, &caller.thread).map_or(1, |parent| parent.depth + 1);
        if depth <= self.depth {
            Ok(depth)
        } else if self.depth <= 1 {
            Err(Limit::Recursion)
        } else {
            Err(Limit::Depth { most: self.depth })
        }
    }

    /// Whether the assistant `owner` may have one more task waiting for a yes.
    pub(super) fn room_to_propose(&self, book: &Book, owner: &AssistantId) -> Result<(), Limit> {
        let waiting = book.all().iter().filter(|one| &one.owner == owner && one.phase == Phase::Proposed).count();
        if waiting >= self.proposed { Err(Limit::Proposed { most: self.proposed }) } else { Ok(()) }
    }

    /// Whether `task` may be started now, on top of what already runs.
    pub(super) fn room_to_start(&self, book: &Book, task: &Operation) -> Result<(), Limit> {
        let mut all = 0;
        let mut of_owner = 0;
        let mut of_thread = 0;
        for one in book.all().iter().filter(|one| one.id != task.id && one.is_active()) {
            all += 1;
            of_owner += usize::from(one.owner == task.owner);
            of_thread += usize::from(same_thread(&one.caller, &task.caller));
        }
        if of_thread >= self.per_thread {
            Err(Limit::PerThread { most: self.per_thread })
        } else if of_owner >= self.per_owner {
            Err(Limit::PerOwner { most: self.per_owner })
        } else if all >= self.active {
            Err(Limit::Active { most: self.active })
        } else {
            Ok(())
        }
    }
}
