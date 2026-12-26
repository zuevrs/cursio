//! The end of a task and what its parent is told of it, at the doors.
//!
//! - The Thread of a task says it is done (`finished`): the task ends with the Thread's own last words, bounded, and the link to the rest, and the result is told to the conversation that handed
//!   the task out. No model is asked for a summary, no Thread is started or written to, and no grant or budget is asked: telling a result costs nothing.
//! - A result is told EXACTLY ONCE (`deliver`): it is marked before it is told, the parent's acknowledgement is written in the file, and a restart finds it as it was. A conversation that is closed
//!   leaves the result owed, and `deliver_owed` tells it when the conversation is open again, each result under a key of its own, in whatever order the tasks ended. A result whose fate cannot
//!   be told is never told again on a guess: the parent's side is asked whether it has it (`Parent::shown`), and otherwise a person says.

use super::Fault;
use super::deliver::{DeliveryClaim, Ending};
use super::dispatch::Dispatcher;
use super::evidence::WorktreeId;
use super::id::OperationId;
use super::phase::Phase;
use super::ports::{Failed, Notice};
use super::record::{Caller, Delivery, Link};
use super::refusal::Refused;
#[cfg(any(test, not(feature = "gui")))]
use super::steer::Actor;

/// How a Thread ended, in its own words.
#[derive(Clone, Copy, Debug)]
pub struct End<'a> {
    pub how: Ending,
    /// The Thread's last words, as they are: kept to a bounded size, never rewritten.
    pub words: &'a str,
}

/// What became of telling the parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// The parent has it, now.
    Delivered { receipt: String },
    /// The parent had it already: nothing was told.
    Already { receipt: String },
    /// The conversation is closed or cannot be reached, for certain: the result is kept, owed, and is told when it is open again.
    Waiting { why: String },
    /// It cannot be told whether the parent has it: a person says what became of it.
    Unproven { why: String },
    /// Another press or run is telling it right now.
    Busy,
}

/// What the end of a task came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub id: OperationId,
    /// Whether this event ended the task (false for a duplicate of an event that did).
    pub fresh: bool,
    pub told: Told,
}

/// What a pass over the results that are owed did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sweep {
    pub delivered: Vec<OperationId>,
    /// Results whose conversation is closed: still owed.
    pub waiting: Vec<OperationId>,
    /// Results whose delivery cannot be proven.
    pub unsure: Vec<OperationId>,
}

impl Dispatcher<'_> {
    /// The Thread `from` of a task ended as `end` says. The task ends and its result is owed; it is told to the conversation that handed the task out right away, and where that cannot be done
    /// it stays owed. The same event again is the same end: an end is the Thread's, not a turn's, so one that comes after a follow-up took the task up again is that round's end, and the source of
    /// the events says each end once. Which folder the Worktree of the task is, as the disk names it, is asked as the Thread ends and kept with the result: it is the folder that the result is of, whatever
    /// is made at its path later (`WorktreeId`).
    pub fn finished(&self, from: &Link, end: &End<'_>) -> Result<Finished, Refused> {
        let id = self.task_of(from)?;
        // Ask Git outside the book's write lock. An unverified return cannot
        // supply a folder for a successful result.
        let task = self.task(&id)?;
        let tree = task.place.as_ref().and_then(|place| {
            let cwd = std::path::Path::new(&place.cwd);
            if super::dispatch::in_scope(&task, cwd, false) { WorktreeId::of_task(&task) } else { None }
        });
        let fresh = self.tasks.change(|book, now| book.finish(&id, end.how, end.words, now, tree))?;
        let told = self.deliver(&id)?;
        Ok(Finished { id, fresh, told })
    }

    /// Tells the conversation that handed the task `id` out what became of it, once. A result that was told is answered as it was; one that is being told, or whose fate cannot be told, is
    /// not told again.
    pub fn deliver(&self, id: &OperationId) -> Result<Told, Refused> {
        let telling = match self.tasks.change(|book, now| book.claim_delivery(id, self.run, now)) {
            Ok(DeliveryClaim::Already { receipt }) => return Ok(Told::Already { receipt }),
            Ok(DeliveryClaim::Tell(telling)) => telling,
            Err(Fault::Delivering { .. }) => return Ok(Told::Busy),
            Err(Fault::DeliveryUnproven) => return Ok(Told::Unproven { why: "it cannot be told whether the conversation has it".to_string() }),
            Err(fault) => return Err(fault.into()),
        };
        let report = &telling.report;
        let notice = Notice { to: &telling.to, task: &telling.task, title: &telling.title, key: &telling.key, kind: report.kind, text: &report.text, cut: report.cut, link: &report.link };
        match self.parent.tell(&notice) {
            Ok(receipt) => {
                self.tasks.change(|book, now| book.delivered(id, &receipt, now))?;
                Ok(Told::Delivered { receipt: super::one_line(&receipt) })
            }
            Err(Failed::Nothing(why)) => {
                let _ = self.tasks.change(|book, now| book.delivery_refused(id, &why, now));
                Ok(Told::Waiting { why: super::one_line(&why) })
            }
            Err(Failed::Unknown(why)) => {
                let _ = self.tasks.change(|book, now| book.delivery_unproven(id, &why, now));
                Ok(Told::Unproven { why: super::one_line(&why) })
            }
        }
    }

    /// Tells every result that is owed, oldest first, each on its own: the order the tasks ended in does not matter, and a conversation that refuses (it is closed) is not asked again for its other
    /// results in this pass. Asked when a conversation opens, and once when Cursio starts.
    pub fn deliver_owed(&self) -> Result<Sweep, Fault> {
        let mut owed: Vec<(u64, OperationId, Caller)> = self
            .tasks
            .read()
            .all()
            .iter()
            .filter(|one| one.phase == Phase::Ended && one.delivery == Delivery::Owed)
            .filter_map(|one| one.report.as_ref().map(|report| (report.at, one.id.clone(), one.caller.clone())))
            .collect();
        owed.sort_by_key(|left| left.0);
        let mut sweep = Sweep::default();
        let mut closed: Vec<Caller> = Vec::new();
        for (_, id, caller) in owed {
            if closed.contains(&caller) {
                sweep.waiting.push(id);
                continue;
            }
            match self.deliver(&id) {
                Ok(Told::Delivered { .. }) => sweep.delivered.push(id),
                Ok(Told::Waiting { .. }) => {
                    closed.push(caller);
                    sweep.waiting.push(id);
                }
                Ok(Told::Unproven { .. }) => sweep.unsure.push(id),
                Ok(Told::Already { .. } | Told::Busy) => {}
                Err(Refused::Fault(Fault::Phase { .. } | Fault::Choice(_) | Fault::Unknown(_))) => {}
                Err(Refused::Fault(fault)) => return Err(fault),
                Err(_) => sweep.waiting.push(id),
            }
        }
        Ok(sweep)
    }

    /// A person says whether a result whose delivery could not be proven arrived: it is then delivered as said, or owed again and told under the same key.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn settle_delivery(&self, id: &OperationId, arrived: bool) -> Result<(), Refused> {
        self.tasks.change(|book, now| book.settle_delivery(id, self.run, arrived, now))?;
        Ok(())
    }

    /// A person says that nobody needs the result any more: nothing is owed for it.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn drop_delivery(&self, id: &OperationId) -> Result<(), Refused> {
        self.tasks.change(|book, now| book.drop_delivery(id, now))?;
        Ok(())
    }

    /// A person (or the conversation that handed the task out) lets go of a task whose Thread was stopped or is gone and that will not be gone on with: it ends, and what it did stays where it is.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn give_up(&self, id: &OperationId, by: Actor<'_>) -> Result<(), Refused> {
        let op = self.task(id)?;
        if !by.may_steer(&op) {
            return Err(Refused::ForeignThread);
        }
        self.tasks.change(|book, now| book.give_up(id, now))?;
        Ok(())
    }
}
