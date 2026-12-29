//! A confirmation covers exactly the live work shown to the person. Claim
//! task stops together before sending anything through the Thread bridge.

use super::Fault;
use super::book::Book;
use super::dispatch::Dispatcher;
use super::follow::StopClaim;
use super::id::OperationId;
use super::phase::{Phase, Reason};
use super::ports::{Failed, StopRequest};
use std::collections::BTreeSet;

/// Stable, generation-specific keys. Completed history and evidence are
/// deliberately outside the cancellation interface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingWork {
    pub turns: BTreeSet<String>,
    pub carries: BTreeSet<String>,
    pub recaps: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopAllPlan {
    revision: u64,
    host: String,
    tasks: BTreeSet<OperationId>,
    owner: Option<crate::assistants::id::AssistantId>,
    project: Option<crate::assistants::id::ProjectId>,
    pending: PendingWork,
}

#[derive(Debug)]
pub struct StopResult {
    pub id: OperationId,
    pub reply: Result<(), Failed>,
    pub recorded: Result<(), Fault>,
}

pub(crate) fn can_stop(task: &super::record::Operation) -> bool {
    task.child.is_some() && (
        (matches!(task.phase, Phase::Running | Phase::NeedsAnswer) && task.stopping.is_none())
        || (task.phase == Phase::Uncertain && task.reason == Some(Reason::StopUnproven))
    )
}

impl PendingWork {
    pub(crate) fn collect_carries(&mut self, book: &Book, host: &str, owner: &crate::assistants::id::AssistantId,
        project: &crate::assistants::id::ProjectId) -> Result<(), Fault>
    {
        for task in book.all().iter().filter(|t| t.host == host && &t.owner == owner && &t.project == project && t.queued()) {
            for item in task.carry()? {
                self.carries.insert(format!("{}:{}", task.id, item.press));
            }
        }
        Ok(())
    }
}

impl StopAllPlan {
    /// Each dispatcher owns one Computer. A previous unproven stop may be
    /// retried. A stop already on its way keeps its original receipt.
    pub fn gather(book: &Book, host: &str, pending: &PendingWork) -> Self {
        Self::scoped(book, host, pending, None)
    }

    pub(crate) fn scoped(book: &Book, host: &str, pending: &PendingWork, owner: Option<&crate::assistants::id::AssistantId>) -> Self {
        Self::in_project(book, host, pending, owner, None)
    }

    pub(crate) fn in_project(book: &Book, host: &str, pending: &PendingWork, owner: Option<&crate::assistants::id::AssistantId>,
        project: Option<&crate::assistants::id::ProjectId>) -> Self {
        let tasks = book.all().iter().filter(|task| {
            project.is_none_or(|id| &task.project == id) && owner.is_none_or(|id| &task.owner == id) && task.host == host && can_stop(task)
        }).map(|task| task.id.clone()).collect();
        Self { revision: book.revision(), host: host.to_owned(), tasks, project: project.cloned(), owner: owner.cloned(), pending: pending.clone() }
    }

    pub(crate) fn matches_rows(&self, rows: &[String]) -> bool {
        !rows.is_empty() && self.tasks.len() == rows.len() && self.tasks.iter().all(|id| rows.iter().any(|k| k == id.as_str()))
    }

    pub fn counts(&self) -> (usize, usize, usize, usize) {
        (self.pending.turns.len(), self.tasks.len(), self.pending.carries.len(), self.pending.recaps.len())
    }

    /// Keep exclusive ownership of the live queue through the claim. The
    /// callback revokes queued work and interrupts independent turns before
    /// the first task stop. Never hold a file lock across a bridge call.
    pub fn execute<T>(self, dispatcher: &Dispatcher<'_>, live: &mut PendingWork, cancel: impl FnOnce(PendingWork) -> T)
        -> Result<(T, Vec<StopResult>), Fault>
    {
        let claims = dispatcher.tasks.change(|book, now| {
            if self != Self::in_project(book, dispatcher.starter.computer(), live, self.owner.as_ref(), self.project.as_ref()) {
                return Err(Fault::StopBusy);
            }
            // Stop claims increment the counter in a carry's identity. Drain
            // the confirmed queue first, in the same transaction, including
            // messages waiting for a worker that has already finished.
            if let (Some(owner), Some(project)) = (&self.owner, &self.project) {
                let mut current = PendingWork::default();
                current.collect_carries(book, &self.host, owner, project)?;
                if current.carries != live.carries { return Err(Fault::StopBusy) }
                let queued: Vec<_> = book.all().iter().filter(|t| t.host == self.host && &t.owner == owner
                    && &t.project == project && t.queued()).map(|t| t.id.clone()).collect();
                for id in queued {
                    let task = book.get(&id).ok_or(Fault::StopBusy)?.clone();
                    for item in task.carry()? {
                        let current = book.get(&id).ok_or(Fault::StopBusy)?.clone();
                        book.take_carry(&current, &super::steer::FollowUp { id: &id, by: super::steer::Actor::Person,
                            press: &item.press, text: &item.text })?;
                    }
                }
            }
            let mut claims = Vec::new();
            for id in &self.tasks {
                let StopClaim::Send(claim) = book.claim_stop(id, dispatcher.run, now)? else {
                    return Err(Fault::StopBusy);
                };
                let task = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
                let native = task.child.as_ref().ok_or(Fault::StopBusy)?.native.clone();
                claims.push((id.clone(), claim.key, task.account.clone(), task.executor.agent.clone(), native));
            }
            Ok(claims)
        })?;
        let cancelled = cancel(std::mem::take(live));
        let mut results = Vec::new();
        for (id, key, account, agent, native) in claims {
            let reply = dispatcher.starter.stop(&StopRequest {
                id: &id, key: &key, host: &self.host, account: &account, agent: &agent, native: &native,
            });
            let recorded = dispatcher.tasks.change(|book, now| book.apply_stop_reply(&id, &key, &reply, now));
            results.push(StopResult { id, reply, recorded });
        }
        Ok((cancelled, results))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::fakes::{Reply, Rig};
    use super::super::phase::Outcome;

    fn pending() -> PendingWork {
        PendingWork {
            turns: BTreeSet::from(["turn".into()]),
            carries: BTreeSet::from(["carry".into()]),
            recaps: BTreeSet::from(["recap".into()]),
        }
    }

    #[test]
    fn only_confirmed_rows_for_the_selected_assistant_can_be_stopped() {
        let rig = Rig::new("one-owner");
        let (id, _) = rig.running("first");
        let mut task = rig.op(&id);
        assert!(can_stop(&task));
        task.phase = Phase::Waiting;
        assert!(!can_stop(&task));
        task.phase = Phase::Running;
        task.child = None;
        assert!(!can_stop(&task));
        let owner = task.owner;
        let other = crate::assistants::id::AssistantId::fresh(|id| id == &owner).unwrap();
        let dispatcher = rig.dispatcher("one-run");
        let mut live = PendingWork::default();
        let host = dispatcher.starter.computer();
        let book = dispatcher.tasks.read();
        let plan = StopAllPlan::scoped(&book, host, &live, Some(&owner));
        let rows = vec![id.as_str().to_owned()];
        assert!(plan.matches_rows(&rows));
        assert!(!plan.matches_rows(&[]));
        assert!(!StopAllPlan::scoped(&book, host, &live, Some(&other)).matches_rows(&rows));
        rig.running("second");
        assert!(matches!(plan.execute(&dispatcher, &mut live, |_| ()), Err(Fault::StopBusy)));
        assert!(rig.agents.stops().is_empty());
    }

    #[test]
    fn one_claim_precedes_all_effects_and_completed_work_survives() {
        let rig = Rig::new("all-claim");
        let (done, _) = rig.running("done");
        rig.ended(&done, Outcome::Done);
        let before = rig.op(&done);
        let (a, _) = rig.running("a");
        let (b, _) = rig.running("b");
        let dispatcher = rig.dispatcher("run-a");
        let mut live = pending();
        let plan = StopAllPlan::gather(&dispatcher.tasks.read(), dispatcher.starter.computer(), &live);
        assert_eq!(plan.counts(), (1, 2, 1, 1));
        let (removed, results) = plan.execute(&dispatcher, &mut live, |removed| {
            assert!(rig.agents.stops().is_empty());
            assert!(rig.op(&a).stopping.is_some() && rig.op(&b).stopping.is_some());
            removed
        }).unwrap();
        assert_eq!(removed, pending());
        assert_eq!(live, PendingWork::default());
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|result| result.reply.is_ok() && result.recorded.is_ok()));
        for id in [a, b] {
            let task = rig.op(&id);
            assert_eq!((task.phase, task.reason, task.outcome), (Phase::Interrupted, Some(Reason::Stopped), None));
            assert!(task.child.is_some() && task.report.is_none());
        }
        assert_eq!(rig.op(&done), before);
    }

    #[test]
    fn project_stop_drains_persisted_messages_before_cancelling_the_turn() {
        use super::super::steer::{Actor, FollowUp, Followed};
        let rig = Rig::new("stop-queued");
        let (id, _) = rig.running("busy");
        let door = rig.dispatcher("stop");
        for press in ["one", "two"] {
            let ask = FollowUp { id: &id, by: Actor::Person, press, text: press };
            assert_eq!(door.queue_follow_up(&ask, &rig.here()), Ok(Followed::Queued));
        }
        let task = rig.op(&id);
        let mut live = pending();
        live.carries.clear();
        live.collect_carries(&rig.book(), &task.host, &task.owner, &task.project).unwrap();
        let plan = StopAllPlan::in_project(&rig.book(), &task.host, &live, Some(&task.owner), Some(&task.project));
        assert_eq!(plan.counts(), (1, 1, 2, 1));
        let mut active = live.clone();
        let (_, replies) = plan.execute(&door, &mut live, |removed| {
            assert!(!rig.op(&id).queued());
            active.turns.retain(|key| !removed.turns.contains(key));
            active.recaps.retain(|key| !removed.recaps.contains(key));
            active.carries.retain(|key| !removed.carries.contains(key));
        }).unwrap();
        assert_eq!(active, PendingWork::default());
        assert!(replies[0].reply.is_ok() && replies[0].recorded.is_ok());
        assert_eq!(rig.op(&id).reason, Some(Reason::Stopped));
    }

    #[test]
    fn stale_confirmation_cannot_cancel_replacement_work() {
        let rig = Rig::new("all-stale");
        let (id, _) = rig.running("a");
        let dispatcher = rig.dispatcher("run-a");
        let mut live = pending();
        let plan = StopAllPlan::gather(&dispatcher.tasks.read(), dispatcher.starter.computer(), &live);
        live.turns.insert("new".into());
        assert!(matches!(plan.clone().execute(&dispatcher, &mut live, |_| ()), Err(Fault::StopBusy)));
        live = pending();
        rig.ended(&id, Outcome::Done);
        assert!(matches!(plan.execute(&dispatcher, &mut live, |_| ()), Err(Fault::StopBusy)));
        assert_eq!(live, pending());
        assert!(rig.agents.stops().is_empty());
    }

    #[test]
    fn an_unknown_reply_does_not_skip_the_next_stop() {
        let rig = Rig::new("all-unknown");
        rig.running("a");
        rig.running("b");
        rig.agents.script_stop([Reply::LostBefore("offline"), Reply::Thread]);
        let dispatcher = rig.dispatcher("run-a");
        let mut live = PendingWork::default();
        let plan = StopAllPlan::gather(&dispatcher.tasks.read(), dispatcher.starter.computer(), &live);
        let (_, results) = plan.execute(&dispatcher, &mut live, |_| ()).unwrap();
        assert!(results[0].reply.is_err());
        assert_eq!(rig.op(&results[0].id).reason, Some(Reason::StopUnproven));
        assert_eq!(rig.op(&results[1].id).reason, Some(Reason::Stopped));
    }
}
