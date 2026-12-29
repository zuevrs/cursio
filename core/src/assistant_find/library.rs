//! The window's way into the tasks: the two files of the person, the gate over them, and the look. It keeps nothing but where the files are: each call reads them again and judges again.

use super::access::{Disk, Gated, Ground};
use super::engine::{self, Limits, Where, stopped, thread_source, where_is};
use crate::task_find::hit::{Found, Gone, Hit, Source};
use crate::task_find::port::Tasks as Door;
use super::query::Query;
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::store::Tasks;
use crate::assistants::store::Store;
use crate::session_index::Index;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Library {
    people: Store,
    tasks: Tasks,
    ground: Arc<dyn Ground>,
    limits: Limits,
}

impl Library {
    /// The assistants and tasks of this person on this Computer, judged by the disk and the accounts of this Computer.
    pub fn here() -> Library {
        Library::at(Store::here(), Tasks::here(), Arc::new(Disk))
    }

    pub fn at(people: Store, tasks: Tasks, ground: Arc<dyn Ground>) -> Library {
        Library { people, tasks, ground, limits: Limits::default() }
    }

    /// A library that stops looking sooner, for the tests of the limits.
    #[cfg(any(test, test_support))]
    pub fn limited(mut self, limits: Limits) -> Library {
        self.limits = limits;
        self
    }
}

impl Door for Library {
    fn find(&self, typed: &str, index: Option<&Index>, stop: &AtomicBool) -> Found {
        // A look that is not wanted any more reads nothing.
        if stop.load(Ordering::Relaxed) {
            return stopped();
        }
        let gated = Gated::read(&self.people, &self.tasks, &*self.ground);
        let query = Query::parse(typed, gated.people());
        let mut found = engine::search(&gated, index, &query, &self.limits, stop);
        // The rights that the rows were judged by, which a window that shows them compares with the stamp that it asks of the door after the look (`Found::stamp`).
        found.stamp = Some(gated.stamp());
        found
    }

    fn open(&self, hit: &Hit) -> Result<Source, Gone> {
        let id = OperationId::parse(&hit.task).ok_or(Gone::Closed)?;
        let gated = Gated::read_one(&self.people, &self.tasks, &*self.ground, &id).map_err(|why| why.map_or(Gone::Closed, Gone::Unreadable))?;
        let view = gated.views().into_iter().next().ok_or(Gone::Closed)?;
        // A restored task file can reuse an operation and native session id.
        // Recheck the stable owner and project even for a row made before launch.
        if view.assistant.id.as_str() != hit.owner.id || view.op.project.as_str() != hit.project.id
            || view.op.executor.agent != hit.executor.agent {
            return Err(Gone::Closed);
        }
        match where_is(&view) {
            Where::Elsewhere(host) => Err(Gone::Elsewhere(host.to_string())),
            Where::Nothing | Where::Unknown => Err(Gone::NoThread),
            Where::Here(product, native) => match &hit.source {
                // The task must still have the Thread that the row was made from: another is never opened in its place.
                Source::Message(was) if was.product != product || was.id != native || !was.file.symlink_metadata().is_ok_and(|meta| {
                    meta.is_file() && (meta.len(), crate::session_index::stamp_of(&meta)) == was.seen
                }) => Err(Gone::NoThread),
                Source::Thread { product: was, id, .. } if *was != product || id != native => Err(Gone::NoThread),
                // The file that the row was made from has to be where the account of the task keeps its Threads now: a row that was given for an account is not gone to for another.
                Source::Message(was) if !view.keeps(&was.file) => Err(Gone::Closed),
                Source::Message(_) => Ok(hit.source.clone()),
                _ => Ok(thread_source(&view)),
            },
        }
    }

    fn stamp(&self) -> u64 {
        Gated::read(&self.people, &self.tasks, &*self.ground).stamp()
    }
}
