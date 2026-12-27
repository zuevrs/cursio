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
use super::evidence::{Reach, WorktreeId};
use super::id::OperationId;
use super::phase::Phase;
use super::ports::{Failed, Notice};
use super::record::{Access, Delivery, Link, Operation};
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

/// A confirmed cancellation is durable in the task itself. Its row is local
/// to the caller, with a different key from any later successful result.
pub(crate) fn stopped_row(task: &super::record::Operation) -> Option<(String, Link)> {
    if task.phase != Phase::Interrupted || task.reason != Some(super::phase::Reason::Stopped) || task.stopping.is_some() {
        return None;
    }
    let child = task.child.as_ref()?;
    let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
    Some((task.id.stop_key(task.stops), link))
}

impl Dispatcher<'_> {
    pub(super) fn return_allowed(&self, task: &Operation) -> bool {
        if self.people.still(task).is_err() {
            return false;
        }
        let caller = &task.caller;
        let people = self.people.read();
        // A headless address has no binding. It must not be used once the
        // provider session has been claimed, even by a retired conversation.
        if caller.binding.is_none() {
            return people.owner_of_conversation(&caller.host, &caller.agent, &caller.thread).is_none();
        }
        people.sole_holder_of(&caller.thread)
            .is_some_and(|(owner, binding)| super::recover::supervised_by(task, &owner.id, binding))
    }

    pub(super) fn verified_return(&self, task: &Operation) -> Option<WorktreeId> {
        let place = task.place.as_ref()?;
        self.people.still(task).ok()?;
        let cwd = std::path::Path::new(&place.cwd);
        if !super::dispatch::in_scope(task, cwd, false) {
            return None;
        }
        task.tree
    }

    /// Synchronous sources report the current round of the Thread.
    pub fn finished(&self, from: &Link, end: &End<'_>) -> Result<Finished, Refused> {
        let id = self.task_of(from)?;
        let task = self.task(&id)?;
        self.finished_for(from, &id.report_key(task.round), end)
    }

    /// Keep the key observed by the watcher across background evidence collection.
    /// A delayed footer from a previous round cannot finish a follow-up.
    pub(crate) fn finished_for(&self, from: &Link, key: &str, end: &End<'_>) -> Result<Finished, Refused> {
        self.finish_observed(from, key, end, |_, _, _| {})
    }

    /// The local reader needs the committed result even if the parent closes
    /// or its acknowledgement fails. Run outside the lock, before contacting
    /// the parent, and only for the round that actually changed.
    pub(crate) fn finish_observed(
        &self, from: &Link, key: &str, end: &End<'_>,
        committed: impl FnOnce(&OperationId, u32, super::phase::Outcome),
    ) -> Result<Finished, Refused> {
        let id = self.task_of(from)?;
        let task = self.task(&id)?;
        if id.report_key(task.round) != key {
            return Err(Fault::NotClaimed(id).into());
        }
        // Ask Git outside the book's write lock. An unverified return cannot
        // supply a folder for a successful result.
        let tree = self.verified_return(&task);
        let (fresh, outcome) = self.tasks.change(|book, now| {
            book.check_report(&id, key)?;
            let current = book.get(&id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if current.host != from.host || current.caller != task.caller || current.child != task.child || current.executor != task.executor || current.owner != task.owner
                || current.place != task.place || current.tree != task.tree || current.digest != task.digest
            {
                return Err(Fault::NotClaimed(id.clone()));
            }
            let fresh = book.finish(&id, end.how, end.words, now, tree)?;
            Ok((fresh, book.get(&id).and_then(|ended| ended.outcome)))
        })?;
        if fresh && let Some(result) = outcome {
            committed(&id, task.round, result);
        }
        let told = self.deliver_for(&id, Some(key))?;
        Ok(Finished { id, fresh, told })
    }

    /// Tells the conversation that handed the task `id` out what became of it, once. A result that was told is answered as it was; one that is being told, or whose fate cannot be told, is
    /// not told again.
    pub fn deliver(&self, id: &OperationId) -> Result<Told, Refused> {
        self.deliver_for(id, None)
    }

    pub(crate) fn deliver_for(&self, id: &OperationId, key: Option<&str>) -> Result<Told, Refused> {
        // A closed parent can reopen long after the worker finished. Leave
        // the result owed until its own checkout can be verified again.
        let saved = self.task(id)?;
        let round = id.report_key(saved.round);
        if key.is_some_and(|expected| expected != round) {
            return Err(Fault::NotClaimed(id.clone()).into());
        }
        // A restart may outlive either the original conversation or its
        // folder allowance. Refuse before marking a send or exposing text.
        if saved.delivery == Delivery::Owed && !self.return_allowed(&saved) {
            return Ok(Told::Waiting { why: "the original conversation cannot receive this result".into() });
        }
        if saved.delivery == Delivery::Owed && saved.access == Access::Edit
            && saved.host.is_empty() && saved.outcome == Some(super::phase::Outcome::Done)
            && (self.verified_return(&saved).is_none() || !super::evidence::saved::unchanged(&saved))
        {
            return Err(Refused::Isolation("the task result could not be verified".into()));
        }
        let (claim, mark) = match self.tasks.change(|book, now| {
            book.check_report(id, &round)?;
            let current = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if current.delivery == Delivery::Owed && current != &saved {
                return Err(Fault::NotClaimed(id.clone()));
            }
            let claim = book.claim_delivery(id, self.run, now)?;
            Ok((claim, book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?.delivery.clone()))
        }) {
            Ok(pair) => pair,
            Err(Fault::Delivering { .. }) => return Ok(Told::Busy),
            Err(Fault::DeliveryUnproven) => return Ok(Told::Unproven { why: "it cannot be told whether the conversation has it".to_string() }),
            Err(fault) => return Err(fault.into()),
        };
        let telling = match claim {
            DeliveryClaim::Already { receipt } => return Ok(Told::Already { receipt }),
            DeliveryClaim::Tell(telling) => telling,
        };
        let report = &telling.report;
        let notice = Notice { to: &telling.to, task: &telling.task, title: &telling.title, key: &telling.key, kind: report.kind, text: &report.text, cut: report.cut, link: &report.link };
        let reply = self.parent.tell(&notice);
        self.tasks.change(|book, now| {
            book.check_report(id, &telling.key)?;
            let current = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if let Delivery::Delivered { receipt, .. } = &current.delivery {
                return Ok(Told::Already { receipt: receipt.clone() });
            }
            if current.delivery != mark {
                return Err(Fault::NotClaimed(id.clone()));
            }
            match reply {
                Ok(receipt) => {
                    book.delivered(id, &receipt, now)?;
                    Ok(Told::Delivered { receipt: super::one_line(&receipt) })
                }
                Err(Failed::Nothing(why)) => {
                    book.delivery_refused(id, &why, now)?;
                    Ok(Told::Waiting { why: super::one_line(&why) })
                }
                Err(Failed::Unknown(why)) => {
                    book.delivery_unproven(id, &why, now)?;
                    Ok(Told::Unproven { why: super::one_line(&why) })
                }
            }
        }).map_err(Into::into)
    }

    /// Tells every result that is owed, oldest first, each on its own: the order the tasks ended in does not matter, and a conversation that refuses (it is closed) is not asked again for its other
    /// results in this pass. Asked when a conversation opens, and once when Cursio starts.
    pub fn deliver_owed(&self) -> Result<Sweep, Fault> {
        let book = self.tasks.read();
        let mut owed: Vec<_> = book.all().iter()
            .filter(|one| one.phase == Phase::Ended && one.delivery == Delivery::Owed)
            .filter_map(|one| one.report.as_ref().map(|report| (report.at, one)))
            .collect();
        owed.sort_by_key(|left| left.0);
        let mut sweep = Sweep::default();
        let mut closed = Vec::new();
        for (_, task) in owed {
            let id = task.id.clone();
            // The same provider session can be rebound. A refusal for the
            // previous holder must not defer the current holder's result.
            let address = (&task.caller, &task.owner, &task.project, &task.account);
            if closed.contains(&address) {
                sweep.waiting.push(id);
                continue;
            }
            let key = id.report_key(task.round);
            match self.deliver_for(&id, Some(&key)) {
                Ok(Told::Delivered { .. }) => sweep.delivered.push(id),
                Ok(Told::Waiting { .. }) => {
                    closed.push(address);
                    sweep.waiting.push(id);
                }
                Ok(Told::Unproven { .. }) => sweep.unsure.push(id),
                Ok(Told::Already { .. } | Told::Busy) => {}
                Err(Refused::Fault(Fault::ChildTaken)) => sweep.waiting.push(id),
                Err(Refused::Fault(Fault::Phase { .. } | Fault::Choice(_) | Fault::Unknown(_) | Fault::NotClaimed(_))) => {}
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
