//! Putting a task right when what it knew is no longer what is true: a start whose answer was lost, a Thread that is gone, a link that was not written.
//!
//! Nothing here starts anything. The changes only record what was proven (a Thread was found, a Thread is not there) or what a person said (`Choice`), so that no path of recovery is a second
//! launch in disguise.

use super::Fault;
use super::book::Book;
use super::id::OperationId;
#[cfg(any(test, not(feature = "gui")))]
use super::phase::{Outcome, Phase, Reason};
#[cfg(any(test, not(feature = "gui")))]
use super::record::Child;

/// What a person says became of something that was sent and that could not be proven.
#[cfg(any(test, not(feature = "gui")))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The Thread was started, and this is it.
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
    #[cfg(any(test, not(feature = "gui")))]
    pub(super) fn reconcile(&mut self, id: &OperationId, choice: Choice, now: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let one = &self.operations[at];
        match &choice {
            Choice::Adopt { native } if one.phase == Phase::Running && one.child.as_ref().is_some_and(|have| &have.native == native) => return Ok(()),
            Choice::NotStarted if one.phase == Phase::Waiting && one.start.is_none() => return Ok(()),
            Choice::Drop if one.phase == Phase::Ended && one.outcome == Some(Outcome::Dropped) => return Ok(()),
            Choice::Stopped if one.phase == Phase::Interrupted && one.reason == Some(Reason::Stopped) => return Ok(()),
            Choice::StillRunning if matches!(one.phase, Phase::Running | Phase::NeedsAnswer) && one.stopping.is_none() => return Ok(()),
            _ => {}
        }
        let not_sure = (one.phase == Phase::Uncertain).then_some(one.reason).flatten();
        match (choice, not_sure) {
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

    /// The Thread of a task that was running is not there any more, on a look that could ask: the task is interrupted, and what it had done stays where it was. The same news again changes nothing.
    #[cfg(any(test, not(feature = "gui")))]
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
