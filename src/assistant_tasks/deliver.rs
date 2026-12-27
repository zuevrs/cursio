//! How a task ends, and what its parent is told of it, as changes to a `Book`.
//!
//! A task ends when its Thread says it is done, cannot go on, or failed (`finish`). What the parent is told is the Thread's OWN last words, kept to a bounded size, and the link to the rest: no
//! model is asked to write a second summary, so nothing is paid for twice. The result is then OWED to the conversation that handed the task out, and it is told exactly once: marked before it is
//! told (`claim_delivery`), acknowledged in the file after (`delivered`), kept and told again when the conversation was closed (`delivery_refused`), and never told twice on a guess
//! (`delivery_unproven`: a person says what became of it, or the parent's side shows it has it). Every result has a key of its own (`OperationId::report_key`), so tasks that end in any order
//! are told in any order and none waits for another.

use super::Fault;
use super::ask::plain;
use super::book::Book;
use super::evidence::WorktreeId;
use super::id::OperationId;
use super::phase::{Outcome, Phase, Reason};
use super::record::{Caller, Delivery, Kind, Link, Report};

/// The most bytes of a result or a blocker that the parent is told. The rest stays in the Thread, which the report links to.
pub const MOST_REPORT: usize = 1_500;

/// What it says where the words are cut.
const CUT: &str = " […]";

/// How the Thread of a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It is done, and said what it did.
    Done,
    /// It could not go on, and said what it needs.
    Blocked,
    /// It ended with an error.
    Failed,
}

/// What is to be told, and to whom, as the task stood at the moment the telling was marked: what is told is what was marked, whatever the task became after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Telling {
    /// What the notice is known by: the same for every try of this result.
    pub key: String,
    pub to: Caller,
    pub task: OperationId,
    pub title: String,
    pub report: Report,
}

/// What a claim for telling the parent came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryClaim {
    /// Tell it.
    Tell(Box<Telling>),
    /// The parent has it already, and this is what it acknowledged it with.
    Already { receipt: String },
}

/// The words that tell the parent, from the Thread's own last words: kept as they are, cut where they are too long, and plain words where the Thread said none.
fn bounded(how: Ending, words: &str) -> (Ending, String, bool) {
    let said = plain(words);
    if said.is_empty() {
        let none = match how {
            Ending::Done | Ending::Blocked => "The task could not go on; its Thread says why.",
            Ending::Failed => "The task ended with an error; its Thread has what it did.",
        };
        return (if how == Ending::Done { Ending::Blocked } else { how }, none.to_string(), false);
    }
    if said.len() <= MOST_REPORT {
        return (how, said, false);
    }
    (how, format!("{}{CUT}", crate::graphemes::head_bytes(&said, MOST_REPORT - CUT.len()).trim_end()), true)
}

/// A saved report can outlive its pane. Validate its source before a new
/// delivery claim, including when the parent is outside the window.
pub(crate) fn worker_report(task: &super::record::Operation) -> Option<&Report> {
    let report = task.report.as_ref()?;
    let child = task.child.as_ref()?;
    (task.host == report.link.host && task.executor.agent == report.link.agent
        && child.native == report.link.thread).then_some(report)
}

impl Book {
    /// Resolve under the write lock. While a worker is being located,
    /// another task can acquire the same provider session.
    pub(crate) fn checked_worker(&self, task: &super::record::Operation) -> Result<Link, Fault> {
        let child = task.child.as_ref().ok_or_else(|| Fault::NotClaimed(task.id.clone()))?;
        let link = Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
        if !self.owns_card(&task.id, &link) {
            return Err(Fault::ChildTaken);
        }
        Ok(link)
    }

    /// The Thread of the task `id` ended as `how`, saying `words`. A task that runs or waits for an answer ends, with what its Thread said and the link to the rest, and the result is owed to the
    /// parent. `tree` is which folder the Worktree of the task is as the disk names it at this moment, asked by whoever knows it and kept with the result (`Operation::tree`); a book reads no disk. The
    /// same news again (a duplicate event) changes nothing, and says so with `false`.
    pub(super) fn finish(&mut self, id: &OperationId, how: Ending, words: &str, now: u64, tree: Option<WorktreeId>) -> Result<bool, Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.child.is_none() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "ended" });
        }
        match one.phase {
            Phase::Ended if one.report.is_some() => return Ok(false),
            Phase::Running | Phase::NeedsAnswer => {}
            Phase::Uncertain if one.reason == Some(Reason::StopUnproven) => {}
            phase => return Err(Fault::Phase { id: id.clone(), phase, doing: "ended" }),
        }
        let isolated = one.access == super::record::Access::Edit && one.host.is_empty();
        let invalid = isolated && (one.tree.is_none() || one.tree != tree);
        let link = self.checked_worker(one)?;
        let (how, text, cut) = bounded(how, words);
        let how = match how {
            Ending::Done if invalid || one.phase == Phase::NeedsAnswer || one.asks.iter().any(|ask| ask.is_live()) => Ending::Blocked,
            other => other,
        };
        let (kind, outcome) = match how {
            Ending::Done => (Kind::Result, Outcome::Done),
            Ending::Blocked => (Kind::Blocker, Outcome::Blocked),
            Ending::Failed => (Kind::Blocker, Outcome::Failed),
        };
        let one = self.go(at, Phase::Ended, "ended", now)?;
        one.outcome = Some(outcome);
        one.reason = None;
        one.note = None;
        one.stopping = None;
        one.report = Some(Report { kind, text, at: now, link, cut });
        if !isolated {
            one.tree = tree;
        }
        one.delivery = Delivery::Owed;
        self.withdraw_asks(at, now);
        Ok(true)
    }

    /// Marks the telling of the result of the task `id` before it is told. Only a task that is over, with a result that nobody has been told, is claimed. A result that is being told, or whose
    /// fate cannot be told, is refused; one that the parent has is answered with what it acknowledged it with.
    pub(super) fn claim_delivery(&mut self, id: &OperationId, run: &str, now: u64) -> Result<DeliveryClaim, Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        let (Phase::Ended, Some(report)) = (one.phase, worker_report(one).cloned()) else {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "told of" });
        };
        // A persisted link can still match its own child after another
        // operation has claimed that session. Replay has no live watcher.
        if !self.owns_card(id, &report.link) {
            return Err(Fault::ChildTaken);
        }
        match &one.delivery {
            Delivery::Owed => {}
            Delivery::Delivered { receipt, .. } => return Ok(DeliveryClaim::Already { receipt: receipt.clone() }),
            Delivery::Dropped { .. } => return Err(Fault::Choice("a person said that nobody needs that result")),
            Delivery::Sending { run: mark, .. } => return Err(Fault::Delivering { here: mark == run }),
            Delivery::Unproven { .. } => return Err(Fault::DeliveryUnproven),
        }
        let telling = Telling { key: id.report_key(one.round), to: one.caller.clone(), task: one.id.clone(), title: one.title.clone(), report };
        let one = self.op_mut(at);
        one.delivery = Delivery::Sending { at: now, run: run.to_string() };
        one.changed = now;
        Ok(DeliveryClaim::Tell(Box::new(telling)))
    }

    /// The parent has the result, and acknowledged it with `receipt`. The same news again changes nothing.
    pub(super) fn delivered(&mut self, id: &OperationId, receipt: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        match self.operations[at].delivery {
            Delivery::Delivered { .. } => return Ok(()),
            Delivery::Sending { .. } | Delivery::Unproven { .. } => {}
            Delivery::Owed | Delivery::Dropped { .. } => return Err(Fault::NotClaimed(id.clone())),
        }
        let one = self.op_mut(at);
        one.delivery = Delivery::Delivered { at: now, receipt: super::one_line(receipt) };
        one.note = None;
        one.changed = now;
        Ok(())
    }

    /// The conversation was closed or could not be reached, for certain: the result is still owed, and is told when it is open again.
    pub(super) fn delivery_refused(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        match self.operations[at].delivery {
            Delivery::Owed => return Ok(()),
            Delivery::Sending { .. } | Delivery::Unproven { .. } => {}
            Delivery::Delivered { .. } | Delivery::Dropped { .. } => return Err(Fault::Choice("that result is told already")),
        }
        let one = self.op_mut(at);
        one.delivery = Delivery::Owed;
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// The result may have reached the parent and it cannot be told: it is not told again until a person says what became of it, or the parent's side shows it has it.
    pub(super) fn delivery_unproven(&mut self, id: &OperationId, why: &str, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        match self.operations[at].delivery {
            Delivery::Unproven { .. } => return Ok(()),
            Delivery::Sending { .. } => {}
            _ => return Err(Fault::NotClaimed(id.clone())),
        }
        let one = self.op_mut(at);
        one.delivery = Delivery::Unproven { at: now, why: super::one_line(why) };
        one.note = Some(super::one_line(why));
        one.changed = now;
        Ok(())
    }

    /// A person says whether a result whose delivery could not be proven arrived: it is then delivered as said, or owed again. The same word again changes nothing.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn settle_delivery(&mut self, id: &OperationId, run: &str, arrived: bool, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let state = self.operations[at].delivery.clone();
        match (state, arrived) {
            (Delivery::Sending { run: mark, .. }, _) if mark == run => Err(Fault::Delivering { here: true }),
            (Delivery::Sending { .. } | Delivery::Unproven { .. }, true) => self.delivered(id, "a person said it arrived", now),
            (Delivery::Delivered { .. }, true) | (Delivery::Owed, false) => Ok(()),
            (Delivery::Sending { .. } | Delivery::Unproven { .. }, false) => self.delivery_refused(id, "a person said it did not arrive", now),
            _ => Err(Fault::Choice("that is not a thing that can have become of that result")),
        }
    }

    /// A result that a run that is over was telling has no answer: it cannot be told now. Says whether there was one.
    pub(super) fn delivery_cut_short(&mut self, id: &OperationId, run: &str, now: u64) -> Result<bool, Fault> {
        let at = self.slot(id)?;
        let Delivery::Sending { run: mark, .. } = &self.operations[at].delivery else { return Ok(false) };
        if mark == run {
            return Ok(false);
        }
        let one = self.op_mut(at);
        one.delivery = Delivery::Unproven { at: now, why: "Cursio stopped while it was being told".to_string() };
        one.changed = now;
        Ok(true)
    }

    /// A person says that nobody needs the result: nothing is owed for it any more. The same word again changes nothing.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn drop_delivery(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase != Phase::Ended || one.report.is_none() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "dropped" });
        }
        match one.delivery {
            Delivery::Dropped { .. } => return Ok(()),
            Delivery::Delivered { .. } => return Err(Fault::Choice("that result is told already")),
            Delivery::Sending { .. } => return Err(Fault::Delivering { here: true }),
            Delivery::Owed | Delivery::Unproven { .. } => {}
        }
        let one = self.op_mut(at);
        one.delivery = Delivery::Dropped { at: now };
        one.note = None;
        one.changed = now;
        Ok(())
    }

    /// A person lets go of a task whose Thread was stopped or is gone and that will not be gone on with: it ends, with what it did left where it is, and nothing is owed for it.
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn give_up(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase == Phase::Ended && matches!(one.outcome, Some(Outcome::Stopped | Outcome::Failed)) && one.report.is_none() {
            return Ok(());
        }
        let outcome = if one.reason == Some(Reason::Gone) { Outcome::Failed } else { Outcome::Stopped };
        if one.phase != Phase::Interrupted {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "let go of" });
        }
        let one = self.go(at, Phase::Ended, "let go of", now)?;
        one.outcome = Some(outcome);
        one.reason = None;
        Ok(())
    }
}
