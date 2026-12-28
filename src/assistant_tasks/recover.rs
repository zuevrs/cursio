//! Putting a task right when what it knew is no longer what is true: a start whose answer was lost, a Thread that is gone, a link that was not written.
//!
//! Nothing here starts anything. The changes only record what was proven (a Thread was found, a Thread is not there) or what a person said (`Choice`), so that no path of recovery is a second
//! launch in disguise.

use super::Fault;
use super::book::Book;
use super::id::OperationId;
use super::phase::{Outcome, Phase, Reason};
#[cfg(any(test, not(feature = "gui")))]
use super::record::Child;

mod carry;

#[path = "recover/supervisor.rs"]
mod supervisor;
pub(crate) use supervisor::{current_agents, supervised_by};

#[path = "recover/receipt.rs"]
mod receipt;
pub(crate) use receipt::launch_stamp;
pub(super) use receipt::confirmed;

/// What a person says became of something that was sent and that could not be proven.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The Thread was started, and this is it.
    #[cfg(any(test, not(feature = "gui")))]
    Adopt { native: String },
    /// Nothing was started: the task goes back to waiting, and the next try has a key of its own.
    NotStarted,
    /// Stop following the task, whatever became of it: it ends, and nothing more is owed for it.
    Drop,
    /// The stop worked: the Thread is not working any more.
    Stopped,
    /// The stop did not work: the Thread is still working.
    StillRunning,
}

/// Only explicit observations are available to the window. No action starts a
/// worker or takes a session identifier from the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Missing,
    Review,
    Abandon,
    Stopped,
    Observe,
}

impl Decision {
    pub(crate) fn available(self, op: &super::record::Operation) -> bool {
        if !matches!(op.origin, super::record::Origin::OnDemand) || !op.host.is_empty() || !op.account.is_empty()
            || op.caller.binding.is_none() || !op.caller.host.is_empty()
        {
            return false;
        }
        match self {
            Self::Missing => matches!(op.phase, Phase::Running | Phase::NeedsAnswer) && op.child.is_some() && op.stopping.is_none() && op.start.is_none(),
            Self::Review | Self::Abandon => op.phase == Phase::Uncertain && op.reason == Some(Reason::StartUnproven)
                && op.has_start_claim(),
            Self::Stopped | Self::Observe => op.phase == Phase::Uncertain && op.reason == Some(Reason::StopUnproven)
                && op.child.is_some() && op.start.is_none()
                && op.stopping.as_ref().is_some_and(|mark| op.stops > 0 && mark.attempt == op.stops && mark.key == op.id.stop_key(op.stops)),
        }
    }
}

/// Loss has no provider footer. Keep it visible to the original parent
/// across reopen without ending the task or consuming a later result key.
pub(crate) fn missing_row(task: &super::record::Operation) -> Option<(String, super::record::Link)> {
    if task.phase != Phase::Interrupted || task.reason != Some(Reason::Gone) || task.stopping.is_some() {
        return None;
    }
    let child = task.child.as_ref()?;
    let link = super::record::Link { host: task.host.clone(), agent: task.executor.agent.clone(), thread: child.native.clone() };
    Some((format!("{}-gone", task.id.report_key(task.round)), link))
}

impl Book {
    /// A retry can take over while the executor is answering the previous stop.
    pub(super) fn apply_stop_reply(&mut self, id: &OperationId, key: &str, reply: &Result<(), super::ports::Failed>, now: u64) -> Result<(), Fault> {
        use super::ports::Failed;
        let at = self.slot(id)?;
        if self.operations[at].stopping.as_ref().is_none_or(|claim| claim.key != key) {
            return Err(Fault::StopBusy);
        }
        match reply {
            Ok(()) => self.stopped(id, now),
            // Refusing a retry says nothing about an earlier unconfirmed cancellation.
            Err(Failed::Nothing(_)) if self.operations[at].phase == super::phase::Phase::Uncertain => Ok(()),
            Err(Failed::Nothing(why)) => self.stop_refused(id, why, now),
            Err(Failed::Unknown(why)) => self.stop_unproven(id, why, now),
        }
    }


    /// Settles a task whose start or stop could not be proven, as a person said. The same choice again changes nothing; a choice that is not one that can be made of a task in this place is refused.
    pub(super) fn reconcile(&mut self, id: &OperationId, choice: Choice, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        match &choice {
            #[cfg(any(test, not(feature = "gui")))]
            Choice::Adopt { native } if one.phase == Phase::Running && one.child.as_ref().is_some_and(|have| &have.native == native) => return Ok(()),
            Choice::NotStarted if one.phase == Phase::Waiting && one.start.is_none() => return Ok(()),
            Choice::Drop if one.phase == Phase::Ended && one.outcome == Some(Outcome::Dropped) => return Ok(()),
            Choice::Stopped if one.phase == Phase::Interrupted && one.reason == Some(Reason::Stopped) => return Ok(()),
            Choice::StillRunning if matches!(one.phase, Phase::Running | Phase::NeedsAnswer) && one.stopping.is_none() => return Ok(()),
            _ => {}
        }
        let not_sure = (one.phase == Phase::Uncertain).then_some(one.reason).flatten();
        match (choice, not_sure) {
            #[cfg(any(test, not(feature = "gui")))]
            (Choice::Adopt { native }, Some(Reason::StartUnproven)) => self.started(id, Child { native, started: now }, now),
            (Choice::NotStarted, Some(Reason::StartUnproven)) => {
                let one = self.go(at, Phase::Waiting, "settled", now)?;
                one.start = None;
                one.reason = None;
                one.note = Some(super::one_line("a person said the start did not happen"));
                Ok(())
            }
            (Choice::Stopped, Some(Reason::StopUnproven)) => self.stopped(id, now),
            (Choice::StillRunning, Some(Reason::StopUnproven)) => {
                let one = self.go(at, Phase::Running, "settled", now)?;
                one.stopping = None;
                one.reason = None;
                one.note = Some(super::one_line("a person said the stop did not work"));
                // A failed stop resumes the same Thread. Its question may have closed while the stop was uncertain.
                if one.asks.iter().any(|ask| ask.is_live()) {
                    self.go(at, Phase::NeedsAnswer, "resumed with a question", now)?;
                }
                Ok(())
            }
            (Choice::Drop, Some(Reason::StartUnproven | Reason::StopUnproven)) => {
                let one = self.go(at, Phase::Ended, "settled", now)?;
                one.outcome = Some(Outcome::Dropped);
                one.start = None;
                one.stopping = None;
                one.reason = None;
                one.packet.text = None;
                self.withdraw_asks(at, now);
                Ok(())
            }
            _ => Err(Fault::Choice("that is not a thing that can have become of a task in the place it is in")),
        }
    }

    /// A menu may stay open across another window's reply or a new attempt.
    /// Bind the answer to the complete record shown when the menu opened.
    pub(crate) fn confirm_recovery(
        &mut self,
        seen: &super::record::Operation,
        owner: &crate::assistants::id::AssistantId,
        project: &crate::assistants::id::ProjectId,
        decision: Decision,
        now: u64,
    ) -> Result<(), Fault> {
        if &seen.owner != owner || &seen.project != project || self.get(&seen.id) != Some(seen) || !decision.available(seen) {
            return Err(Fault::NotClaimed(seen.id.clone()));
        }
        match decision {
            Decision::Missing => self.lost(&seen.id, now),
            Decision::Review => self.reconcile(&seen.id, Choice::NotStarted, now),
            Decision::Abandon => self.reconcile(&seen.id, Choice::Drop, now),
            Decision::Stopped => self.reconcile(&seen.id, Choice::Stopped, now),
            Decision::Observe => self.reconcile(&seen.id, Choice::StillRunning, now),
        }
    }

    /// The Thread of a task that was running is not there any more, on a look that could ask: the task is interrupted, and what it had done stays where it was. The same news again changes nothing.
    pub(super) fn lost(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.phase == Phase::Interrupted && one.reason == Some(Reason::Gone) {
            return Ok(());
        }
        if !matches!(one.phase, Phase::Running | Phase::NeedsAnswer)
            && !(one.phase == Phase::Uncertain && one.reason == Some(Reason::StopUnproven))
        {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "marked as gone" });
        }
        let one = self.go(at, Phase::Interrupted, "marked as gone", now)?;
        one.reason = Some(Reason::Gone);
        one.stopping = None;
        self.withdraw_asks(at, now);
        Ok(())
    }

    /// The Thread of the task is written in the assistant's own record (`assistants`): said once, and a second time changes nothing.
    pub(super) fn linked(&mut self, id: &OperationId, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        if one.child.is_none() {
            return Err(Fault::Phase { id: id.clone(), phase: one.phase, doing: "linked" });
        }
        if one.linked {
            return Ok(());
        }
        let one = self.op_mut(at);
        one.linked = true;
        one.changed = now;
        Ok(())
    }
}

#[cfg(test)]
#[path = "recover/storage.rs"]
mod storage;

#[cfg(test)]
mod conversation_tests;
