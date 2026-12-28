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
use super::evidence::{Reach, WorktreeId, saved::Proof};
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

/// A completed turn and a verified set of checks are separate facts.
/// A current pass cannot cover a different check that never finished.
pub(crate) fn checks_complete(checks: super::evidence::Tally) -> bool {
    checks.passed > 0 && checks.stale == 0 && checks.counted() == checks.passed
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
        self.finish_captured(from, key, end, |_| Ok(None), committed)
    }

    /// Bind the captured checks to the exact report before publishing it.
    /// The watcher supplies a snapshot, never a later look at the same path.
    pub(crate) fn finish_captured(
        &self, from: &Link, key: &str, end: &End<'_>,
        capture: impl FnOnce(&Operation) -> Result<Option<Proof>, String>,
        committed: impl FnOnce(&OperationId, u32, super::phase::Outcome),
    ) -> Result<Finished, Refused> {
        let mut preview = self.tasks.read();
        let task = preview.child_of_thread(&from.host, &from.agent, &from.thread)
            .ok_or(Refused::NotATasksThread)?.clone();
        let id = task.id.clone();
        preview.check_report(&id, key)?;
        // Use the real transition to bind the proof to the bounded report,
        // including its timestamp. Keep assessment outside the file lock.
        let tree = self.verified_return(&task);
        let at = self.tasks.now();
        let saved = if preview.finish(&id, end.how, end.words, at, tree)? {
            let ended = preview.get(&id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if ended.outcome == Some(super::phase::Outcome::Done) {
                capture(ended)
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        };
        let reason;
        let (how, words, proof) = match saved {
            Ok(proof) => (end.how, end.words, proof),
            Err(why) => {
                reason = why;
                (Ending::Blocked, reason.as_str(), None)
            }
        };
        let (fresh, outcome) = self.tasks.change(|book, _| {
            book.check_report(&id, key)?;
            let slot = book.slot(&id)?;
            let current = &book.operations[slot];
            // A second watcher may already have published this round. It
            // can only retry the saved notice, never replace its evidence.
            if current != &task {
                if current.phase == Phase::Ended && current.report.is_some()
                    && current.caller == task.caller && current.child == task.child && current.executor == task.executor
                    && current.owner == task.owner && current.host == from.host && current.digest == task.digest
                    && current.place == task.place && current.tree == task.tree
                {
                    return Ok((false, current.outcome));
                }
                return Err(Fault::NotClaimed(id.clone()));
            }
            let fresh = book.finish(&id, how, words, at, tree)?;
            if fresh && let Some(proof) = proof {
                let ended = book.op_mut(slot);
                proof.put(ended);
                if Proof::read(ended).is_none() {
                    return Err(Fault::NotClaimed(id.clone()));
                }
            }
            Ok((fresh, book.operations[slot].outcome))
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
        if key.is_some_and(|expected| expected != id.report_key(saved.round)) {
            return Err(Fault::NotClaimed(id.clone()).into());
        }
        // A restart may outlive either the original conversation or its
        // folder allowance. Refuse before marking a send or exposing text.
        if saved.delivery == Delivery::Owed && !self.return_allowed(&saved) {
            return Ok(Told::Waiting { why: "the original conversation cannot receive this result".into() });
        }
        let told = self.deliver_saved(&saved)?;
        if saved.queued() && matches!(told, Told::Delivered { .. } | Told::Already { .. })
            && let Some(here) = self.wake
        {
            // Delivery already succeeded. A refusal of the next message
            // has its own receipt and cannot undo the previous one.
            let _ = self.wake_queued(id, &here, false);
        }
        Ok(told)
    }

    /// The caller has checked access for this snapshot. The claim below
    /// compares it with the locked record before sending any words.
    fn deliver_saved(&self, saved: &Operation) -> Result<Told, Refused> {
        let id = &saved.id;
        let round = id.report_key(saved.round);
        if saved.delivery == Delivery::Owed && saved.access == Access::Edit
            && saved.host.is_empty() && saved.outcome == Some(super::phase::Outcome::Done)
            && (self.verified_return(saved).is_none() || !super::evidence::saved::unchanged(saved))
        {
            return Err(Refused::Isolation("the task result could not be verified".into()));
        }
        let (claim, mark) = match self.tasks.change(|book, now| {
            book.check_report(id, &round)?;
            let current = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
            if current.delivery == Delivery::Owed && current != saved {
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
            // A missing folder or a stale worker link affects only this
            // result. Only a refusal from the parent closes the address.
            if closed.contains(&address) || !self.return_allowed(task) || super::deliver::worker_report(task).is_none() {
                sweep.waiting.push(id);
                continue;
            }
            match self.deliver_saved(task) {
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

#[cfg(test)]
mod capture_tests {
    use super::*;
    use crate::assistant_tasks::evidence::{Facts, NoWitness, Tally, assess};
    use crate::assistant_tasks::fakes::Rig;
    use crate::assistant_tasks::fixtures::{Case, case, child, parent};

    #[test]
    fn one_current_pass_does_not_cover_an_incomplete_set() {
        let clean = Tally { passed: 3, ..Tally::default() };
        assert!(checks_complete(clean));
        assert!(!checks_complete(Tally::default()));
        for incomplete in [
            Tally { failed: 1, ..clean }, Tally { unknown: 2, ..clean },
            Tally { skipped: 3, ..clean }, Tally { not_run: 1, ..clean }, Tally { stale: 4, ..clean },
        ] {
            assert!(!checks_complete(incomplete));
        }
    }

    #[test]
    fn evidence_is_durable_before_the_first_notice_and_duplicates_cannot_recapture() {
        let rig = Rig::new("notice-with-evidence");
        let (id, native) = rig.running("capture");
        let task = rig.op(&id);
        assert_ne!(task.executor.agent, task.caller.agent);
        rig.parent.close(&task.caller.thread, true);
        let key = id.report_key(task.round);
        let link = child(&native);
        let end = End { how: Ending::Done, words: "investigation complete" };
        let first = rig.dispatcher("initial").finish_captured(&link, &key, &end, |ended| {
            let facts = Facts { thread: Some((&native, &[])), ..Facts::default() };
            let observed = assess(ended, rig.world.tasks.now(), &rig.world.people, &NoWitness, &facts);
            Ok(Some(Proof::collect(ended, &observed).unwrap()))
        }, |id, _, _| {
            let saved = Proof::read(&rig.op(id)).unwrap();
            assert!(!checks_complete(saved.checks));
            assert!(rig.parent.heard().is_empty());
        }).unwrap();
        assert!(first.fresh && matches!(first.told, Told::Waiting { .. }));
        let unrelated = rig.waiting_as(&Case {
            caller: parent("sibling"),
            ..case(&rig.world, "elsewhere")
        });
        let before = rig.op(&unrelated);
        rig.parent.close(&task.caller.thread, false);
        let next = rig.dispatcher("reopen");
        let copy = next.finish_captured(&link, &key, &end, |_| panic!("duplicate capture"), |_, _, _| panic!("duplicate commit")).unwrap();
        assert!(!copy.fresh);
        assert!(next.deliver_owed().unwrap().delivered.is_empty());
        assert!(Proof::read(&rig.op(&id)).is_some());
        let rows = rig.parent.heard();
        assert_eq!(rows.len(), 1);
        assert_eq!((&rows[0].to, &rows[0].key, &rows[0].link), (&task.caller.thread, &key, &link));
        assert_eq!(rig.op(&unrelated), before);
        assert_eq!(rig.agents.seen().len(), 1);
        assert!(rig.agents.messages().is_empty());
    }

    #[test]
    fn an_unbound_observation_returns_a_blocker_even_if_the_worker_claimed_success() {
        let rig = Rig::new("evidence-refusal");
        let (id, native) = rig.running("refusal");
        let end = End { how: Ending::Done, words: "completed" };
        let link = child(&native);
        let key = id.report_key(rig.op(&id).round);
        let dispatch = rig.dispatcher("worker");
        dispatch.finish_captured(&link, &key, &end, |_| Err("observation expired".into()),
            |_, _, outcome| assert_eq!(outcome, super::super::phase::Outcome::Blocked)).unwrap();
        let task = rig.op(&id);
        assert!(Proof::read(&task).is_none());
        assert_eq!(task.outcome, Some(super::super::phase::Outcome::Blocked));
        assert_eq!(rig.parent.heard()[0].kind, super::super::record::Kind::Blocker);
        assert!(!dispatch.finished_for(&link, &key, &end).unwrap().fresh);
        assert_eq!(rig.parent.heard().len(), 1);
    }

    #[test]
    fn closed_edit_keeps_its_original_patch_even_if_files_change_before_the_notice() {
        use crate::assistant_tasks::dispatch::Dispatched;
        use crate::assistant_tasks::evidence::saved::ProjectTree;
        use crate::assistant_tasks::fakes::commit_repo;
        use crate::assistant_tasks::fixtures::edits;

        let rig = Rig::new("edit-capture-reopen");
        if !commit_repo(&rig.world.root) {
            eprintln!("SKIPPED: git unavailable");
            return;
        }
        let request = Case { caller: parent("branch-discussion"), ..edits(&rig.world, "change") };
        let id = rig.waiting_as(&request);
        let run = rig.dispatcher("worker");
        let Dispatched::Started { native, .. } = run.dispatch(&id, &rig.here()).unwrap() else { panic!("no worker") };
        let task = rig.op(&id);
        let folder = std::path::Path::new(&task.place.as_ref().unwrap().path);
        assert_ne!(folder, rig.world.root.as_path());
        assert_eq!(rig.agents.seen()[0].folder.as_path(), folder);
        let file = folder.join("README.md");
        let change = |body: &str| {
            std::fs::write(&file, body).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(rig.world.tasks.now());
            std::fs::File::options().write(true).open(&file).unwrap().set_modified(at).unwrap();
        };
        let original = std::fs::read(rig.world.root.join("README.md")).unwrap();
        let proposed = "more precise instructions\n";
        change(proposed);
        rig.parent.close(&task.caller.thread, true);
        let key = id.report_key(task.round);
        let end = End { how: Ending::Done, words: "documented the change" };
        run.finish_captured(&child(&native), &key, &end, |ended| {
            let facts = Facts { folder: ended.tree, ..Default::default() };
            let result = assess(ended, rig.world.tasks.now(), &rig.world.people, &ProjectTree(ended), &facts);
            let proof = Proof::collect(ended, &result).unwrap();
            assert!(proof.has_snapshot() && !checks_complete(proof.checks));
            Ok(Some(proof))
        }, |id, _, _| {
            assert!(Proof::read(&rig.op(id)).is_some());
            change("another edit after handoff\n");
        }).unwrap_err();
        assert!(rig.parent.heard().is_empty());
        rig.parent.close(&task.caller.thread, false);
        let reopened = rig.dispatcher("reopen");
        reopened.restore_window().unwrap();
        assert_eq!(reopened.deliver_owed().unwrap().waiting, vec![id.clone()]);
        assert!(rig.parent.heard().is_empty());
        change(proposed);
        assert_eq!(reopened.deliver_owed().unwrap().delivered, vec![id.clone()]);
        assert!(reopened.deliver_owed().unwrap().delivered.is_empty());
        assert_eq!(rig.parent.heard()[0].to, task.caller.thread);
        assert_eq!(rig.parent.heard().len(), 1);
        assert_eq!(rig.agents.seen().len(), 1);
        assert_eq!(std::fs::read(rig.world.root.join("README.md")).unwrap(), original);
    }

}

#[cfg(test)]
mod replay_tests {
    use super::*;
    use crate::assistant_tasks::dispatch::Dispatched;
    use crate::assistant_tasks::fakes::Rig;
    use crate::assistant_tasks::fixtures::{Case, case, inside, parent};

    #[test]
    fn a_missing_folder_defers_only_its_own_result_across_restart() {
        let rig = Rig::new("independent-replay");
        let folder = inside(&rig.world, "temporary");
        let start = |thread, path, press| {
            let id = rig.waiting_as(&Case { caller: parent(thread), folder: path, ..case(&rig.world, press) });
            let Dispatched::Started { .. } = rig.dispatcher("before").dispatch(&id, &rig.here()).unwrap() else {
                panic!("worker did not start");
            };
            id
        };
        let held = start("side", folder.clone(), "inspect");
        let ready = start("side", rig.world.root.clone(), "review");
        let other = start("main", rig.world.root.clone(), "check");
        rig.world.tasks.change(|book, now| {
            book.finish(&held, Ending::Done, "private", now, None)?;
            book.finish(&ready, Ending::Failed, "interrupted", now, None)?;
            book.finish(&other, Ending::Done, "complete", now, None)?;
            book.claim_delivery(&ready, "before", now)?;
            Ok(())
        }).unwrap();
        std::fs::remove_dir(&folder).unwrap();
        rig.parent.close("main", true);
        let next = rig.dispatcher("after");
        next.restore_window().unwrap();
        let pass = next.deliver_owed().unwrap();
        assert_eq!(pass.delivered, vec![ready.clone()]);
        assert_eq!(rig.op(&held).delivery, Delivery::Owed);
        assert_eq!(rig.op(&other).delivery, Delivery::Owed);
        let heard = rig.parent.heard();
        assert_eq!(heard.len(), 1);
        assert_eq!((&heard[0].task, heard[0].to.as_str(), heard[0].kind), (&ready, "side", super::super::record::Kind::Blocker));

        rig.parent.close("main", false);
        assert_eq!(next.deliver_owed().unwrap().delivered, vec![other.clone()]);
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(next.deliver_owed().unwrap().delivered, vec![held.clone()]);
        assert_eq!(next.deliver_owed().unwrap(), Sweep::default());
        let rows = rig.parent.heard();
        assert_eq!(rows.len(), 3);
        assert_eq!((&rows[1].task, rows[1].to.as_str()), (&other, "main"));
        assert_eq!((&rows[2].task, rows[2].to.as_str()), (&held, "side"));
    }
}
