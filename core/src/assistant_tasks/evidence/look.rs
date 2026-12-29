//! The doors to a Worktree: the one that says whether it may be read now (`Reach`), the one that reads it (`Witness`), and the look that asks both, in that order.
//!
//! Each door has a default that gives nothing, so that nothing is read until whoever owns the allowances has put theirs in its place (the same way as the doors in `ports`). A look reads and changes
//! nothing, starts no check and asks no model.

use super::*;

/// The patch of a task's changes with no lines of context, as bounded text: what the flags are read from and what a link to a line of the diff is true to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patch {
    pub text: String,
    /// All of the patch is in `text`: nothing was cut, and the time did not run out.
    pub whole: bool,
}

/// What a `Witness` found of a Worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub anchor: Anchor,
    pub changes: Changes,
    pub patch: Patch,
}

/// What was seen of a task's Worktree, tied to the task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub binding: Binding,
    /// When it was seen (seconds since 1970).
    pub at: u64,
    pub anchor: Anchor,
    pub changes: Changes,
    pub patch: Patch,
}

impl Seen {
    /// What of this to keep, to tell a later look from it.
    pub fn stamp(&self) -> Stamp {
        Stamp { binding: self.binding.clone(), anchor: self.anchor.clone(), at: self.at }
    }
}

/// A look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Seen(Box<Seen>),
    Unavailable(Why),
}

/// Reads one Worktree, once. It is read only, takes a bounded time and a bounded number of bytes, runs no program of the Worktree's and no check, and asks no model.
pub trait Witness: Sync {
    fn look(&self, place: &Place) -> Result<Found, Why>;
}

/// The default: nothing reads a Worktree.
#[cfg(test)]
pub struct NoWitness;

#[cfg(test)]
impl Witness for NoWitness {
    fn look(&self, _place: &Place) -> Result<Found, Why> {
        Err(Why::NoWitness)
    }
}

/// Whether the assistant that owns a task may still be used in the task's folder, asked each time and never answered from before.
pub trait Reach: Sync {
    fn still(&self, task: &Operation) -> Result<(), String>;
}

/// The default: nothing says that a Worktree may be read, so none is.
#[cfg(test)]
pub struct NoReach;

#[cfg(test)]
impl Reach for NoReach {
    fn still(&self, _task: &Operation) -> Result<(), String> {
        Err("nothing says that it may be".to_string())
    }
}

/// The assistants of a person say it, in the questions that the one search of tasks asks before it shows one: the assistant must still answer for the task by the Project that it was made in (it is in use, and
/// allowed in that Project now by an allowance that is not newer than the task: a Project that was taken back and allowed again does not give back what the first allowance covered), and the folder must still
/// be one that it was allowed in, as the disk has it now, and in that same Project.
impl Reach for crate::assistants::store::Store {
    fn still(&self, task: &Operation) -> Result<(), String> {
        let people = self.read();
        people.held_for(&task.owner, &task.project, &task.host, task.made).map_err(|held| held.to_string())?;
        let cleared = people.clear(&task.owner, &task.host, std::path::Path::new(&task.folder)).map_err(|denied| denied.to_string())?;
        if cleared.project != task.project {
            return Err(crate::assistants::boundary::Held::Project.to_string());
        }
        Ok(())
    }
}

/// Whether the folder of the Worktree came into being after the result of the task was reported. A Worktree is made before its task begins, so a folder that is younger than the result is another task's,
/// made under the name that the first one left free when it was taken away, and what stands in it is not what this task did. Where the system does not say when a folder was made, nothing is claimed. This
/// only ever refuses: a time in whole seconds cannot show that a folder is the task's, since another folder made in the same second or before the report passes it. Which folder it is, as the disk tells it, is
/// what `WorktreeId` keeps, in the record of the task from the moment that it ended and else from the first look, and `assess` holds a later look to it.
fn replaced(task: &Operation, place: &Place) -> bool {
    let Some(report) = &task.report else { return false };
    // Refuse the replacement before asking Git for any contents. The later check still catches a change during the read.
    if let Some(expected) = task.tree
        && WorktreeId::of(std::path::Path::new(&place.path)) != Some(expected)
    {
        return true;
    }
    let born = std::fs::metadata(&place.path).and_then(|meta| meta.created()).ok().and_then(|born| born.duration_since(std::time::UNIX_EPOCH).ok());
    born.is_some_and(|born| born.as_secs() > report.at)
}

/// Looks at the Worktree of `task` at the time `now`. A task of another Computer is not looked at from here; the assistant's allowance for the folder is asked next, for a task that only reads as well as for
/// one that changes files (what the Thread of either ran and said is shown only while the assistant may be used there), and before the disk is, so that a Worktree that an assistant may no longer be used
/// for is never read; a task with no Worktree has no files of its own to look at; and a folder that is younger than the result of the task is not its Worktree, and is not read.
pub fn look(task: &Operation, now: u64, reach: &dyn Reach, witness: &dyn Witness) -> Look {
    if !task.host.is_empty() {
        return Look::Unavailable(Why::Elsewhere { host: task.host.clone() });
    }
    if let Err(words) = reach.still(task) {
        return Look::Unavailable(Why::Revoked { words: super::plain(&words) });
    }
    let Some(place) = &task.place else { return Look::Unavailable(Why::NoWorktree) };
    if replaced(task, place) {
        return Look::Unavailable(Why::Gone);
    }
    match witness.look(place) {
        Ok(found) => Look::Seen(Box::new(Seen { binding: Binding::of(task), at: now, anchor: found.anchor, changes: found.changes, patch: found.patch })),
        Err(why) => Look::Unavailable(why),
    }
}
