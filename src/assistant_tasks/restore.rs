//! What is done with the tasks when Cursio starts again, and what a person says of a start that could not be proven.
//!
//! The rule for all of it: only what is PROVEN changes a task, and nothing here starts a Thread.
//!
//! - A try that was marked by another run and has no answer is looked for by its key. A Thread that is found is the task's; where none is found, or the Computer cannot be asked, the task is not
//!   sure. "Not found" is not proof that nothing was started (a record can be late), so it never makes the task wait to be started again.
//! - A task that is running in a Thread that the Computer says is not there is interrupted, and what it did stays where it is.
//! - A task that was started and whose Thread was never written in the assistant's own record gets that link now.
//! - A question whose time has run out is closed, and an answer that a run that is over was giving is not known to have arrived: a person says what became of it.
//! - A result that a run that is over was telling is looked for in the conversation that was to have it: where it is there, it is delivered; else a person says what became of it.

use super::Fault;
use super::book::Book;
use super::dispatch::Dispatcher;
use super::id::OperationId;
use super::phase::{Phase, Reason};
use super::ports::{Found, Shown};
#[cfg(any(test, not(feature = "gui")))]
use super::{recover::Choice, refusal::Refused};
use super::record::{AskState, Child, Delivery, FollowState, Operation};
use crate::assistant_grants::{book::Book as GrantsBook, ledger::Grants, record::State as GrantState};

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
    /// Tasks whose stop was proven by a look: their Thread is at rest.
    pub stopped: Vec<OperationId>,
    /// Tasks with a follow-up that a run that is over was sending: it cannot be told whether it arrived (`Dispatcher::settle_follow`).
    pub unsent: Vec<OperationId>,
    /// Tasks with an answer that a run that is over was giving: it cannot be told whether it arrived (`Dispatcher::settle_answer`).
    pub unanswered: Vec<OperationId>,
    /// Tasks that had a question whose time ran out.
    pub expired: Vec<OperationId>,
    /// Results whose delivery could not be proven and that the parent's side showed it has: they are delivered now.
    pub delivered: Vec<OperationId>,
    /// Results whose delivery cannot be proven: a person says what became of them (`Dispatcher::settle_delivery`).
    pub undelivered: Vec<OperationId>,
}

/// Only the keyed window row can be reconstructed without an acknowledgement.
/// A current writer, a receipt and an explicit dismissal all take precedence.
fn interrupted_row(delivery: &Delivery, run: &str) -> bool {
    match delivery {
        Delivery::Sending { run: writer, .. } => writer != run,
        Delivery::Unproven { .. } => true,
        Delivery::Owed | Delivery::Dropped { .. } | Delivery::Delivered { .. } => false,
    }
}

impl Dispatcher<'_> {
    /// Looks at every task once, as described above.
    pub fn restore(&self) -> Result<Restored, Fault> {
        self.restore_for(false, None)
    }

    /// Local report rows disappear with the window. Their durable source is the
    /// task book and the window deduplicates them by operation and round.
    #[cfg(test)]
    pub(crate) fn restore_window(&self) -> Result<Restored, Fault> {
        self.restore_for(true, None)
    }

    /// The guarded starter commits its receipt before the task writer gets
    /// the Thread id. An open pane is not required to recover that identity.
    pub(crate) fn restore_with_grants(&self, grants: &Grants) -> Result<Restored, Fault> {
        let saved = grants.read();
        let refusal = crate::assistant_grants::file::forbids_writing(saved.found());
        // Other tasks still need their question, stop and delivery repairs.
        // An unreadable ledger yields an empty book. Let the next session retry.
        let restored = self.restore_for(true, Some(&saved))?;
        if let Some(why) = refusal {
            return Err(Fault::Unreadable(why.to_string()));
        }
        Ok(restored)
    }

    fn restore_for(&self, window: bool, grants: Option<&GrantsBook>) -> Result<Restored, Fault> {
        let book = self.tasks.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(fault);
        }
        let mut done = Restored::default();
        for op in book.all() {
            // Resolve abandoned sends under one lock. Use the resulting snapshot
            // for the lookup so that our own repairs don't invalidate its answer.
            let pending = op.follows.iter().any(|have| have.state == FollowState::Claimed && have.run != self.run)
                || op.asks.iter().any(|ask| matches!(&ask.state, AskState::Sending { run, .. } if *run != self.run));
            let repaired;
            let op = if pending {
                let Some((unsent, unanswered, current)) = self.tasks.change(|book, now| {
                    if book.get(&op.id) != Some(op) {
                        return Ok(None);
                    }
                    let unsent = book.follows_cut_short(&op.id, self.run, now)?;
                    let unanswered = book.answers_cut_short(&op.id, self.run, now)?;
                    Ok(Some((unsent, unanswered, book.get(&op.id).cloned())))
                })? else { continue };
                if unsent > 0 {
                    done.unsent.push(op.id.clone());
                }
                if unanswered > 0 {
                    done.unanswered.push(op.id.clone());
                }
                let Some(current) = current else { continue };
                repaired = current;
                &repaired
            } else {
                op
            };
            match (op.phase, &op.start) {
                (Phase::Waiting | Phase::Uncertain, Some(start)) if op.has_start_claim()
                    && ((op.phase == Phase::Waiting && start.run != self.run)
                        || (op.phase == Phase::Uncertain && op.reason == Some(Reason::StartUnproven))) =>
                {
                    if let Some(book) = grants {
                        // A cached pane cannot override a durable refusal or a different attempt.
                        let grant = book.grant_for(&op.id).ok().filter(|grant| op.grant.as_deref() == Some(grant.id.as_str()));
                        match grant.map(|one| &one.state) {
                            Some(GrantState::Started { .. }) => {
                                self.settle_child(op, grant.and_then(|one| super::recover::confirmed(op, one)), &mut done)?;
                                continue;
                            }
                            Some(GrantState::Starting { key, run, .. }) if key == &start.key && run == &start.run => {}
                            Some(GrantState::Uncertain { key, .. }) if key == &start.key => {}
                            _ => {
                                self.settle_child(op, None, &mut done)?;
                                continue;
                            }
                        }
                    }
                    let found = self.finder.find(&self.lookup(op, Some(&start.key), None));
                    self.settle(op, found, &mut done)?;
                }
                (Phase::Uncertain, _) if op.reason == Some(Reason::StopUnproven) => self.settle_stop(op, &mut done, window)?,
                (Phase::Running | Phase::NeedsAnswer, _) => self.look_at_running(op, &mut done, window)?,
                _ => {}
            }
        }
        done.expired = self.expire_questions()?;
        self.look_at_deliveries(&mut done, window)?;
        // Repairing a link writes to the assistant registry. A reopened
        // conversation with a new binding cannot inherit the old worker.
        for op in self.tasks.read().all() {
            if let Some(Child { native, .. }) = &op.child
                && !op.linked
                && (!window || op.caller.binding.is_some())
                && self.return_allowed(op)
                && self.link(op, native)
            {
                // A recovered start is already counted under adopted. List only
                // repairs to earlier links separately, as on a normal start.
                if !done.adopted.contains(&op.id) {
                    done.linked.push(op.id.clone());
                }
            }
        }
        for op in self.tasks.read().all().iter().filter(|task| task.queued()) {
            if let Some(here) = self.wake {
                if let Err(super::refusal::Refused::Fault(fault)) = self.wake_queued(&op.id, &here, false) {
                    return Err(fault);
                }
                continue;
            }
            self.invalidate_carry(op, None)?;
        }
        Ok(done)
    }

    /// A result that a run that is over was telling has no answer, so it is not sure. Every result that is not sure is looked for in the conversation that was to have it: where that has the
    /// notice, the result is delivered; where it has not, or cannot be asked, a person says what became of it. Nothing is told again here.
    fn look_at_deliveries(&self, done: &mut Restored, window: bool) -> Result<(), Fault> {
        if window {
            for op in self.tasks.read().all() {
                if op.phase != Phase::Ended || super::deliver::worker_report(op).is_none() || !interrupted_row(&op.delivery, self.run) {
                    continue;
                }
                self.tasks.change(|book, now| {
                    let Some(current) = book.get(&op.id) else { return Ok(()) };
                    if current == op {
                        book.delivery_refused(&op.id, "The window closed before confirming the result", now)?;
                    }
                    Ok(())
                })?;
            }
            return Ok(());
        }
        for op in self.tasks.read().all() {
            if op.phase == Phase::Ended && matches!(&op.delivery, Delivery::Sending { run, .. } if *run != self.run) {
                match self.tasks.change(|book, now| {
                    let Some(current) = book.get(&op.id) else { return Ok(false) };
                    if current != op {
                        return Ok(false);
                    }
                    book.delivery_cut_short(&op.id, self.run, now)
                }) {
                    Ok(_) | Err(Fault::Phase { .. }) => {}
                    Err(fault) => return Err(fault),
                }
            }
        }
        for op in self.tasks.read().all() {
            if op.phase != Phase::Ended || super::deliver::worker_report(op).is_none() || !matches!(op.delivery, Delivery::Unproven { .. }) {
                continue;
            }
            // A receipt lookup also discloses the operation and round.
            if !self.return_allowed(op) {
                done.undelivered.push(op.id.clone());
                continue;
            }
            match self.parent.shown(&op.caller, &op.id.report_key(op.round)) {
                #[cfg(any(test, not(feature = "gui")))]
                Shown::Has { receipt } => match self.tasks.change(|book, now| {
                    let current = &book.operations[book.slot(&op.id)?];
                    if current != op {
                        return Ok(false);
                    }
                    book.delivered(&op.id, &receipt, now)?;
                    Ok(true)
                }) {
                    Ok(true) => done.delivered.push(op.id.clone()),
                    Ok(false) => {}
                    Err(Fault::Phase { .. } | Fault::NotClaimed(_)) => {}
                    Err(fault) => return Err(fault),
                },
                #[cfg(any(test, not(feature = "gui")))]
                Shown::Hasnt => done.undelivered.push(op.id.clone()),
                Shown::Unknown => done.undelivered.push(op.id.clone()),
            }
        }
        Ok(())
    }

    // A window can see a quiet transcript during replay or while a question
    // waits. Only the executor lookup can attest to an actual stop.
    fn child_status(&self, op: &Operation, child: &Child, window: bool) -> Found {
        let found = self.finder.find(&self.lookup(op, None, Some(&child.native)));
        if window && matches!(found, Found::Resting { .. }) {
            return Found::Unknown;
        }
        found
    }

    /// A task that runs: its Thread is looked for. A Thread that is not there makes it interrupted; a stop that a run that is over was making is settled where the Thread shows it: at rest is
    /// stopped, and still working is not proven stopped.
    fn look_at_running(&self, op: &Operation, done: &mut Restored, window: bool) -> Result<(), Fault> {
        let Some(child) = &op.child else { return Ok(()) };
        let cut = op.stopping.as_ref().is_some_and(|mark| mark.run != self.run);
        match self.child_status(op, child, window) {
            state if confirmed_gone(&state) => self.change_once(op, &mut done.gone, |book, id, now| book.lost(id, now))?,
            Found::Resting { native, .. } if cut && native == child.native => self.change_once(op, &mut done.stopped, |book, id, now| book.stopped(id, now))?,
            _ if cut => {
                self.change_once(op, &mut done.unsure, |book, id, now| book.stop_unproven(id, "a restart cut the stop short and the stop could not be confirmed", now))?;
            }
            _ => {}
        }
        Ok(())
    }

    /// A task whose stop could not be proven: a Thread at rest is stopped, one that is not there is gone, and one that is working or cannot be asked is still not sure.
    fn settle_stop(&self, op: &Operation, done: &mut Restored, window: bool) -> Result<(), Fault> {
        let Some(child) = &op.child else { return Ok(()) };
        match self.child_status(op, child, window) {
            Found::Resting { native, .. } if native == child.native => self.change_once(op, &mut done.stopped, |book, id, now| book.stopped(id, now)),
            state if confirmed_gone(&state) => self.change_once(op, &mut done.gone, |book, id, now| book.lost(id, now)),
            _ => {
                done.unsure.push(op.id.clone());
                Ok(())
            }
        }
    }

    /// Makes one change to the task `op` and lists it in `list` when it was made. A task that moved on since the look is left as it is.
    fn change_once(&self, op: &Operation, list: &mut Vec<OperationId>, change: impl FnOnce(&mut Book, &OperationId, u64) -> Result<(), Fault>) -> Result<(), Fault> {
        match self.tasks.change(|book, now| {
            let Some(current) = book.get(&op.id) else { return Ok(false) };
            // The lookup ran outside the file lock. A retry can have the same phase and timestamp.
            if current != op {
                return Ok(false);
            }
            change(book, &op.id, now)?;
            Ok(true)
        }) {
            Ok(true) => list.push(op.id.clone()),
            Ok(false) => {}
            Err(Fault::Phase { .. } | Fault::NotClaimed(_)) => {}
            Err(fault) => return Err(fault),
        }
        Ok(())
    }

    /// What a look for the Thread of a try that had no answer found: a Thread that is there is the task's; anything else leaves the task not sure.
    fn settle(&self, op: &Operation, found: Found, done: &mut Restored) -> Result<(), Fault> {
        let child = match found {
            Found::Live { native } | Found::Resting { native, .. } => Some(Child { native, started: self.tasks.now() }),
            _ => None,
        };
        self.settle_child(op, child, done)
    }

    fn settle_child(&self, op: &Operation, child: Option<Child>, done: &mut Restored) -> Result<(), Fault> {
        // The finder may wait on another executor. Verify the checkout
        // after that wait, immediately before the conditional write.
        let gone = child.as_ref().is_some_and(|one| confirmed_gone(&self.finder.find(&self.lookup(op, None, Some(&one.native)))));
        if child.is_some() && !self.can_adopt(op) {
            if op.phase == Phase::Waiting {
                self.change_once(op, &mut done.unsure, |book, id, now| {
                    book.start_unproven(id, "the task branch could not be verified", now)
                })?;
            } else {
                done.unsure.push(op.id.clone());
            }
            return Ok(());
        }
        match child {
            Some(child) => {
                // A receipt proves identity, not liveness. If the executor has
                // already established loss, record both facts in one write.
                // A window with no pane can only say Unknown.
                let adopted = done.adopted.len();
                let result = self.change_once(op, &mut done.adopted, |book, id, now| {
                    book.started(id, child, now)?;
                    if gone {
                        book.lost(id, now)?;
                    }
                    Ok(())
                });
                if gone && done.adopted.len() > adopted {
                    done.gone.push(op.id.clone());
                }
                match result {
                    Err(Fault::OwnThread | Fault::ChildTaken | Fault::Text(_)) if op.phase == Phase::Uncertain => done.unsure.push(op.id.clone()),
                    Err(fault @ (Fault::OwnThread | Fault::ChildTaken | Fault::Text(_))) => {
                        self.change_once(op, &mut done.unsure, |book, id, now| book.start_unproven(id, &fault.to_string(), now))?;
                    }
                    other => other?,
                }
            }
            // A Thread that is not found, or cannot be asked after (a door that never says `Gone` is one that cannot tell it), leaves the task not sure.
            None => {
                if op.phase == Phase::Waiting {
                    let word = "a restart cut the start short and no Thread of it could be found";
                    self.change_once(op, &mut done.unsure, |book, id, now| book.start_unproven(id, word, now))?;
                } else {
                    done.unsure.push(op.id.clone());
                }
            }
        }
        Ok(())
    }

    pub(super) fn can_adopt(&self, op: &Operation) -> bool {
        op.access != super::record::Access::Edit || !op.host.is_empty() || self.verified_return(op).is_some()
    }

    /// Settles a task whose start could not be proven, as a person said what became of it. A Thread that a person says was started is linked like any other.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn reconcile(&self, id: &OperationId, choice: Choice) -> Result<(), Refused> {
        let adopted = matches!(choice, Choice::Adopt { .. });
        let saved = self.task(id)?;
        if adopted && !self.can_adopt(&saved) {
            return Err(Refused::Isolation("the task branch could not be verified".into()));
        }
        self.tasks.change(|book, now| {
            if book.get(id) != Some(&saved) {
                return Err(Fault::NotClaimed(id.clone()));
            }
            book.reconcile(id, choice, now)
        })?;
        if adopted {
            let op = self.task(id)?;
            if let Some(child) = &op.child && self.return_allowed(&op) {
                self.link(&op, &child.native);
            }
        }
        Ok(())
    }
}

// Only the executor can prove the native session is gone. An empty
// window after a restart is not evidence that the session was lost.
fn confirmed_gone(state: &Found) -> bool {
    match state {
        #[cfg(any(test, not(feature = "gui")))]
        Found::Gone => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod restart_tests;

#[cfg(test)]
#[test]
fn only_an_interrupted_row_needs_recovery() {
    let claim = Delivery::Sending { at: 1, run: "initial".into() };
    assert!(!interrupted_row(&claim, "initial"));
    assert!(interrupted_row(&claim, "next"));
    assert!(interrupted_row(&Delivery::Unproven { at: 2, why: String::new() }, "next"));
    for state in [Delivery::Owed, Delivery::Dropped { at: 2 }, Delivery::Delivered { at: 2, receipt: "r".into() }] {
        assert!(!interrupted_row(&state, "next"));
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use super::super::deliver::Ending;
    use super::super::fakes::Rig;
    use super::super::record::Kind;

    #[test]
    fn lost_edit_launch_reuses_its_own_thread_even_with_uncommitted_work() {
        use super::super::dispatch::{Dispatched, awaiting_prompt};
        use super::super::fakes::{Reply, Standing, commit_repo, trees_of};
        use super::super::fixtures::edits;
        use std::{fs, path::Path};

        let rig = Rig::new("recover-checkout");
        if !commit_repo(&rig.world.root) { return }
        let id = rig.waiting_as(&edits(&rig.world, "change"));
        rig.agents.script([Reply::LostAfter("connection closed")]);
        assert!(rig.dispatcher("initial").dispatch(&id, &rig.here()).is_err());
        let interrupted = rig.op(&id);
        let place = interrupted.place.as_ref().unwrap();
        let worker = Path::new(&place.path);
        let pending = worker.join("partial");
        fs::write(&pending, "unfinished").unwrap();
        fs::write(rig.world.root.join("partial"), "personal").unwrap();
        use super::super::ports::{Finder, Lookup};
        struct ExitDuringLookup<'a> {
            provider: &'a dyn Finder,
            worker: &'a Path,
            hidden: &'a Path,
        }
        impl Finder for ExitDuringLookup<'_> {
            fn find(&self, lookup: &Lookup<'_>) -> Found {
                if lookup.native.is_some() {
                    fs::rename(self.worker, self.hidden).unwrap();
                    return Found::Gone;
                }
                self.provider.find(lookup)
            }
        }
        let hidden = worker.with_extension("held");
        let exit = ExitDuringLookup { provider: &rig.agents, worker, hidden: &hidden };
        let interrupted_run = Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &exit, "cut");
        let first = interrupted_run.restore().unwrap();
        assert_eq!(first.unsure, vec![id.clone()]);
        assert!(first.gone.is_empty() && first.adopted.is_empty());
        assert!(rig.op(&id).child.is_none());
        fs::rename(&hidden, worker).unwrap();
        let next = rig.dispatcher("reopen");
        assert_eq!(next.restore().unwrap().adopted, vec![id.clone()]);
        let saved = rig.op(&id);
        let native = saved.child.as_ref().unwrap().native.clone();
        let accepts = || awaiting_prompt(&saved, &saved.digest, &id.key(saved.attempt), "initial", Some(&native));
        assert!(accepts());
        fs::rename(worker, &hidden).unwrap();
        assert!(!accepts());
        fs::rename(hidden, worker).unwrap();
        assert!(accepts());
        assert_eq!(next.dispatch(&id, &rig.here()).unwrap(), Dispatched::Already { native: native.clone() });
        rig.agents.set(&native, Standing::Gone);
        assert_eq!(next.restore().unwrap().gone, vec![id.clone()]);
        assert!(next.restore().unwrap().gone.is_empty());
        assert!(next.dispatch(&id, &rig.here()).is_err());
        assert_eq!(rig.op(&id).place, interrupted.place);
        assert_eq!(rig.agents.seen().len(), 1);
        assert_eq!(trees_of(&rig.world.root), 2);
        assert_eq!(fs::read(pending).unwrap(), b"unfinished");
        assert_eq!(fs::read(rig.world.root.join("partial")).unwrap(), b"personal");
    }

    #[test]
    fn restart_between_claim_and_receipt_reuses_the_saved_report_without_starting_work() {
        let rig = Rig::new("window-cut");
        let (id, _) = rig.running("press");
        rig.world.tasks.change(|book, now| {
            book.finish(&id, Ending::Done, "summary", now, None)?;
            book.claim_delivery(&id, "first", now)?;
            Ok(())
        }).unwrap();
        let before = rig.op(&id);
        let starts = rig.agents.seen().len();
        rig.dispatcher("first").restore_window().unwrap();
        assert_eq!(rig.op(&id).delivery, before.delivery);

        rig.parent.close(&before.caller.thread, true);
        let next = rig.dispatcher("second");
        next.restore_window().unwrap();
        assert_eq!(rig.op(&id).delivery, Delivery::Owed);
        next.deliver_owed().unwrap();
        assert!(rig.parent.heard().is_empty());
        rig.parent.close(&before.caller.thread, false);
        for run in ["third", "fourth"] {
            let reopened = rig.dispatcher(run);
            reopened.restore_window().unwrap();
            reopened.deliver_owed().unwrap();
        }
        let rows = rig.parent.heard();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].to, before.caller.thread);
        assert_eq!(rows[0].key, id.report_key(before.round));
        assert_eq!(rig.op(&id).project, before.project);
        assert_eq!(rig.op(&id).report, before.report);
        assert!(matches!(rig.op(&id).delivery, Delivery::Delivered { .. }));
        assert_eq!(rig.agents.seen().len(), starts);
        assert!(rig.agents.messages().is_empty() && rig.agents.answers().is_empty());
    }

    #[test]
    fn a_clean_exit_while_waiting_for_permission_is_a_blocker() {
        let rig = Rig::new("window-question");
        let (id, native) = rig.running("press");
        rig.asking(&native, "7", super::super::record::AskKind::Access);
        rig.world.tasks.change(|book, now| book.finish(&id, Ending::Done, "progress", now, None)).unwrap();
        assert_eq!(rig.op(&id).report.unwrap().kind, Kind::Blocker);
    }
}
