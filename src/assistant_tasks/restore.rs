//! What is done with the tasks when Cursio starts again, and what a person says of a start that could not be proven.
//!
//! The rule for all of it: only what is PROVEN changes a task, and nothing here starts a Thread.
//!
//! - A try that was marked by another run and has no answer is looked for by its key. A Thread that is found is the task's; where none is found, or the Computer cannot be asked, the task is not
//!   sure. "Not found" is not proof that nothing was started (a record can be late), so it never makes the task wait to be started again.
//! - A task that is running in a Thread that the Computer says is not there is interrupted, and what it did stays where it is.
//! - A task that was started and whose Thread was never written in the assistant's own record gets that link now.

use super::Fault;
use super::dispatch::Dispatcher;
use super::id::OperationId;
use super::phase::{Phase, Reason};
use super::ports::Found;
use super::recover::Choice;
use super::record::{Child, Operation};
use super::refusal::Refused;

/// What a pass over the tasks did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Restored {
    /// Tasks whose Thread was found by the key of a start that had no answer.
    pub adopted: Vec<OperationId>,
    /// Tasks whose start cannot be proven either way: a person says what became of them (`Dispatcher::reconcile`).
    pub unsure: Vec<OperationId>,
    /// Tasks that were running in a Thread that is not there any more.
    pub gone: Vec<OperationId>,
    /// Tasks whose Thread was written in the assistant's own record by this pass.
    pub linked: Vec<OperationId>,
}

impl Dispatcher<'_> {
    /// Looks at every task once, as described above.
    pub fn restore(&self) -> Result<Restored, Fault> {
        let book = self.tasks.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault);
        }
        let mut done = Restored::default();
        for op in book.all() {
            match (op.phase, &op.start) {
                (Phase::Waiting, Some(start)) if start.run != self.run => {
                    let found = self.finder.find(&self.lookup(op, Some(&start.key), None));
                    self.settle(op, found, &mut done)?;
                }
                (Phase::Uncertain, Some(start)) if op.reason == Some(Reason::StartUnproven) => {
                    let found = self.finder.find(&self.lookup(op, Some(&start.key), None));
                    self.settle(op, found, &mut done)?;
                }
                (Phase::Running | Phase::NeedsAnswer, _) => {
                    let Some(child) = &op.child else { continue };
                    if self.finder.find(&self.lookup(op, None, Some(&child.native))) == Found::Gone && self.tasks.change(|book, now| book.lost(&op.id, now)).is_ok() {
                        done.gone.push(op.id.clone());
                    }
                }
                _ => {}
            }
        }
        for op in self.tasks.read().all() {
            if let Some(Child { native, .. }) = &op.child
                && !op.linked
                && self.link(op, native)
            {
                done.linked.push(op.id.clone());
            }
        }
        Ok(done)
    }

    /// What a look for the Thread of a try that had no answer found: a Thread that is there is the task's; anything else leaves the task not sure.
    fn settle(&self, op: &Operation, found: Found, done: &mut Restored) -> Result<(), Fault> {
        match found {
            Found::Live { native } | Found::Resting { native, .. } => match self.record(op, &native) {
                Ok(_) => done.adopted.push(op.id.clone()),
                Err(Refused::Fault(Fault::Phase { .. })) => {}
                Err(Refused::Fault(fault)) => return Err(fault),
                Err(_) => done.unsure.push(op.id.clone()),
            },
            Found::Gone | Found::Unknown => {
                if op.phase == Phase::Waiting {
                    let word = "a restart cut the start short and no Thread of it could be found";
                    if let Err(fault) = self.tasks.change(|book, now| book.start_unproven(&op.id, word, now))
                        && !matches!(fault, Fault::Phase { .. } | Fault::NotClaimed(_))
                    {
                        return Err(fault);
                    }
                }
                done.unsure.push(op.id.clone());
            }
        }
        Ok(())
    }

    /// Settles a task whose start could not be proven, as a person said what became of it. A Thread that a person says was started is linked like any other.
    pub fn reconcile(&self, id: &OperationId, choice: Choice) -> Result<(), Refused> {
        let adopted = matches!(choice, Choice::Adopt { .. });
        self.tasks.change(|book, now| book.reconcile(id, choice, now))?;
        if adopted {
            let op = self.task(id)?;
            if let Some(child) = &op.child {
                self.link(&op, &child.native);
            }
        }
        Ok(())
    }
}
