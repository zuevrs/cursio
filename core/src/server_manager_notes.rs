//! The server's side of the notes of a Project's Manager (`manager_notes`): what the helpers of a Manager do is kept as it is heard and
//! written to the notes of the Manager's Project by the one-second tick of the saving thread, with the disk waited for there and never
//! under a pane (`note_feed` is called with a helper's lock held).
//!
//! Only a server that keeps files writes notes (`remember_in`, which the standalone server calls): one inside a window is private to it
//! and nothing of it outlives the window, as for `lineage.json`, so it keeps none either. The notes go in the folder of that file.
//!
//! Lock order: a pane's lock first, and neither lock here is held while one is taken: the Manager's folder is read under its lock and
//! let go of before `waiting` is asked for, and the Project is looked for on the disk when the tick has no lock at all.

use super::*;
use crate::manager_notes::{self, Heard};
use std::path::PathBuf;

/// How many lines wait for the tick at the most. A disk that cannot be written to for long must not grow the memory of a server without
/// an end: the oldest are let go of, and the notes say what is newer.
pub(super) const WAITING_MOST: usize = 400;

/// What was heard and is not yet written, each with the folder its Manager was in when it was heard.
#[derive(Default)]
pub(super) struct Notes {
    waiting: Mutex<Vec<(String, Heard)>>,
    /// Held while a batch is written, so that two ticks never write at once and the lines of one go in before the lines of the next.
    writing: Mutex<()>,
}

impl Server {
    /// What happened to a helper of the Manager `manager`, as its feed has it: kept for the next tick to write. A Manager that has no
    /// folder known has no Project to write to.
    pub(super) fn notes_hear(&self, manager: u32, event: &wire::FeedEvent) {
        if self.kept_in().is_none() {
            return;
        }
        let Some(folder) = self.pane(manager).and_then(|pane| lock(&pane.inner).cwd.clone()) else { return };
        let heard = Heard { at: manager_notes::now(), name: event.name.clone(), kind: event.kind, took: event.took, said: event.said.clone() };
        let mut waiting = lock(&self.notes.waiting);
        if waiting.len() >= WAITING_MOST {
            waiting.remove(0);
        }
        waiting.push((folder, heard));
    }

    /// Writes what waits, in the order it was heard, to the notes of each Project it belongs to. Called with no pane's lock held. A Project
    /// whose file cannot be written is put back in front of what came meanwhile, and the next tick asks again; the others are written.
    pub(super) fn notes_flush(&self) -> std::io::Result<()> {
        let _one_write = lock(&self.notes.writing);
        let taken = std::mem::take(&mut *lock(&self.notes.waiting));
        if taken.is_empty() {
            return Ok(());
        }
        let Some(data) = self.kept_in() else { return Ok(()) };
        let mut by_project: Vec<(PathBuf, Vec<Heard>)> = Vec::new();
        for (folder, heard) in taken {
            let Some(project) = manager_notes::project_of(std::path::Path::new(&folder)) else { continue };
            match by_project.iter_mut().find(|(known, _)| *known == project) {
                Some((_, list)) => list.push(heard),
                None => by_project.push((project, vec![heard])),
            }
        }
        let mut result = Ok(());
        for (project, list) in by_project {
            if let Err(error) = manager_notes::add_heard_in(&data, &project, &list) {
                let folder = project.to_string_lossy().into_owned();
                let mut waiting = lock(&self.notes.waiting);
                waiting.splice(0..0, list.into_iter().map(|heard| (folder.clone(), heard)));
                let over = waiting.len().saturating_sub(WAITING_MOST);
                waiting.drain(..over);
                result = Err(error);
            }
        }
        result
    }

    /// How many lines wait for the tick.
    #[cfg(any(test, test_support))]
    pub(super) fn notes_waiting(&self) -> usize {
        lock(&self.notes.waiting).len()
    }
}
