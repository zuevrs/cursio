//! What became of a run, as the task layer says it: the receipt follows the task, and never decides for it.
//!
//! A run is a task, and the task layer is the one that knows whether its Thread is working, waits for an answer, ended, was stopped or is gone. This module only READS a task (`follow` is a function of
//! a receipt and a task, with no disk in it) and writes the receipt that says the same, in the words that a trigger uses:
//!
//! - a task that ended well is `Finished`. That says its Thread ended and said what it did; it says nothing of whether what it was asked to check (a build, a test, a review) came out well, and nothing
//!   here ever calls it a success of that;
//! - one that waits for a yes, an answer or a person's word is a DECISION, not a failure and not an error;
//! - one whose Thread is gone is `Interrupted`, and one whose start cannot be proven is `Unproven`: neither counts as a failure, and neither is started again;
//! - one that failed is told by what it said (`runs::Blame`): the network is `Offline`, and the rest counts toward the guard as the run's own;
//! - one that is still going after its time, counted in minutes that the computer was awake (`Watched::awake`), is `TimedOut`: the computer that slept through a run is no failure of it.
//!
//! A claim that is younger than `CLAIM_GRACE`, or that this program is starting now, is left to whoever made it. One that never reached the task layer and has no task after that is `Unproven`: the program
//! may have stopped between the claim and the start, and it cannot be told which.

use super::Fault;
use super::book::Book;
use super::claim::Advance;
use super::door::{Barred, Launched};
use super::landing::set_stage;
use super::one_line;
use super::record::{Cause, Receipt, Spent, Stage, State, Trigger, TriggerId};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::phase::{Outcome, Phase, Reason};
use crate::assistant_tasks::record::{AskState, Operation};
use crate::runs::Blame;

/// How long, in seconds, a claim may wait for its start to be written before it is no longer known to have started.
pub const CLAIM_GRACE: i64 = 120;

/// What is known of a run from watching it, which a task does not say.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watched {
    /// Awake seconds in the observed stage. Launch time never counts against running time.
    pub awake: i64,
    /// The minutes the run may take.
    pub minutes: u32,
    /// Whether this program is making the start now: a start that is on its way is not lost.
    pub launching: bool,
}

/// What a receipt is to say now.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub trigger: TriggerId,
    pub n: u64,
    pub stage: Stage,
    pub task: Option<OperationId>,
    pub native: Option<String>,
    pub why: String,
    pub spent: Option<Spent>,
}

/// How a task that ended ended, in the words of a receipt.
fn ended(task: &Operation) -> (Stage, String) {
    let report = || {
        task.report.as_ref().filter(|report| {
            report.link.host == task.host && report.link.agent == task.executor.agent
                && task.child.as_ref().is_some_and(|child| child.native == report.link.thread)
        }).map(|report| report.text.clone()).unwrap_or_default()
    };
    match task.outcome {
        Some(Outcome::Done) => (Stage::Finished, report()),
        Some(Outcome::Blocked) => (Stage::Blocked, report()),
        Some(Outcome::Failed) => {
            let why = task.note.clone().filter(|note| !note.is_empty()).unwrap_or_else(|| {
                let said = report();
                if said.is_empty() { "it ended with an error".to_string() } else { said }
            });
            if Blame::of(&why) == Blame::Network { (Stage::Offline, why) } else { (Stage::Failed, why) }
        }
        Some(Outcome::Stopped) => (Stage::Stopped, "it was stopped".to_string()),
        Some(Outcome::Withdrawn) => (Stage::Stopped, task.note.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "the request was withdrawn before work started".to_string())),
        Some(Outcome::Dropped) => (Stage::Unproven, "it is no longer followed".to_string()),
        None => (Stage::Unproven, "it ended and did not say how".to_string()),
    }
}

/// What the receipt `line` is to say, given the task that it started (none where the task layer has none), or none where it says it already. Nothing is read from a disk and nothing is started.
pub fn follow(line: &Receipt, task: Option<&Operation>, watched: &Watched, now: i64) -> Option<Update> {
    // A claim that was only just made is still being started by whoever made it, who writes what came of it: what the task layer shows half way through (a task written down and not yet said yes to)
    // is not the answer, and a second program that looked at that moment must not write it.
    // After approval, Waiting can briefly return to Claimed while the child starts.
    // The receipt already owns that task, so follow it without a second launch grace period.
    let attached = task.is_some_and(|op| line.task.as_ref() == Some(&op.id));
    let age = now.saturating_sub(line.at).max(watched.awake);
    if line.stage == Stage::Claimed && (watched.launching || (!attached && age <= CLAIM_GRACE)) {
        return None;
    }
    let Some(task) = task else {
        let lost = match (line.stage, &line.task) {
            // A fresh or locally launching claim already returned above.
            (Stage::Claimed, None) => true,
            (Stage::Claimed | Stage::Waiting | Stage::Running | Stage::NeedsYou, Some(_)) => true,
            _ => false,
        };
        if !lost {
            return None;
        }
        let why = if line.task.is_some() {
            "the task layer has no record of this run any more"
        } else {
            "Cursio stopped while this run was being started: it is not started again by itself"
        };
        return changed(line, Stage::Unproven, why.to_string(), None, None);
    };
    // What a wake said of itself when it took its place (more news that one run covers) is kept while the run goes on, and no longer.
    let note = if matches!(line.stage, Stage::Claimed | Stage::Running) { line.why.clone() } else { String::new() };
    // What a run that waits for a yes said of why it waits (the grant that was missing) is kept where the task layer says nothing more of it.
    let waiting = || task.note.clone().unwrap_or_else(|| if line.stage == Stage::Waiting { line.why.clone() } else { String::new() });
    let (stage, why) = match task.phase {
        Phase::Proposed => (Stage::Waiting, waiting()),
        Phase::Waiting if task.start.is_some() => (Stage::Claimed, note),
        Phase::Waiting => (Stage::Waiting, waiting()),
        Phase::Running if line.stage == Stage::Running && watched.awake > i64::from(watched.minutes) * 60 => {
            (Stage::TimedOut, format!("still going after {} minutes", watched.minutes))
        }
        Phase::Running => (Stage::Running, note),
        Phase::NeedsAnswer => (Stage::NeedsYou, task.asks.iter().rev().find(|ask| ask.state == AskState::Open).map(|ask| ask.text.clone()).unwrap_or_default()),
        Phase::Interrupted if task.reason == Some(Reason::Stopped) => (Stage::Stopped, "it was stopped".to_string()),
        Phase::Interrupted => (Stage::Interrupted, task.reason.map(|reason| reason.words().to_string()).unwrap_or_default()),
        Phase::Uncertain => (Stage::Unproven, task.note.clone().or_else(|| task.reason.map(|reason| reason.words().to_string())).unwrap_or_default()),
        Phase::Ended => ended(task),
    };
    changed(line, stage, why, Some(task.id.clone()), task.child.as_ref().map(|child| child.native.clone()))
}

/// The update, where it says something that the receipt does not say.
fn changed(line: &Receipt, stage: Stage, why: String, task: Option<OperationId>, native: Option<String>) -> Option<Update> {
    let why = one_line(&why);
    let task = task.or_else(|| line.task.clone());
    let native = native.or_else(|| line.native.clone());
    let same = line.stage == stage && line.task == task && line.native == native && line.why == why;
    (!same).then(|| Update { trigger: line.trigger.clone(), n: line.n, stage, task, native, why, spent: None })
}

impl Book {
    /// Check the owner before consuming a notification slot or marking a
    /// receipt told. A replacement schedule cannot speak for the old owner.
    pub(super) fn may_notify(&self, id: &TriggerId, owner: &crate::assistants::id::AssistantId) -> bool {
        self.get(id).is_some_and(|one| &one.assistant == owner) && !crate::assistant_availability::paused(owner.as_str())
    }

    /// A late task belongs to its original run even when a sleep, a quota skip
    /// or a parallel run has advanced the sequence. Never dispatch to find it.
    pub(crate) fn should_follow(&self, line: &Receipt) -> bool {
        line.stage.is_open() || line.stage == Stage::Interrupted
            || (line.stage == Stage::Unproven && (line.task.is_some()
                || self.get(&line.trigger).is_some_and(|one| line.n > one.cursor.counted_from)))
    }

    // The claim reserves the fingerprint before dispatch. Only a definite failure
    // to start can release it, in the same transaction that records the refusal.
    pub(super) fn land_claim(&mut self, observed: &Trigger, advance: &Advance, n: u64, launched: &Launched, now: i64) -> Result<(), Fault> {
        let id = &observed.id;
        let release = matches!(launched, Launched::Refused(Barred::NotStarted(_)))
            && matches!(advance, Advance::Baseline(_))
            && self.receipt(id, n).is_some_and(|line| {
                // A second window can time out the claim before the original
                // worker returns. Only its explicit refusal proves non-delivery.
                line.cause == Cause::Files && matches!(line.stage, Stage::Claimed | Stage::Unproven)
                    && line.task.is_none() && line.native.is_none()
            });

        self.landed(id, n, launched, now)?;
        if release {
            // A newer claim, an editor's scan or the failure guard can supersede this start.
            let at = self.slot(id)?;
            let live = &self.triggers[at];
            if live.is_enabled() && live.revision == observed.revision && live.cursor.seq == n && self.is_handled(at, advance) {
                self.trigger_mut(at).cursor.baseline = observed.cursor.baseline.clone();
            }
        }
        Ok(())
    }

    /// Writes what `update` says on its receipt, if the receipt is one that still follows its task (one that holds the trigger's place, or whose start could not be proven). A run that fails or times
    /// out counts toward the guard, in the same write. Says whether anything was written.
    pub fn apply(&mut self, update: &Update, now: i64) -> Result<bool, Fault> {
        let Some(slot) = self.receipt_slot(&update.trigger, update.n) else { return Ok(false) };
        let line = &self.receipts[slot];
        if line.stage == Stage::Interrupted {
            if line.task.is_none() || line.native.is_none() || line.task != update.task || line.native != update.native
                || matches!(update.stage, Stage::Claimed | Stage::Waiting | Stage::Skipped)
            {
                return Ok(false);
            }
        } else if !(line.stage.is_open() || line.stage == Stage::Unproven) {
            return Ok(false);
        }
        let same = line.stage == update.stage
            && line.task == update.task
            && line.native == update.native
            && line.why == update.why
            && (update.spent.is_none() || line.spent == update.spent);
        if same {
            return Ok(false);
        }
        let line = self.receipt_mut(slot);
        set_stage(line, update.stage, now);
        line.task = update.task.clone();
        line.native = update.native.clone();
        line.why = update.why.clone();
        if update.stage.is_open() {
            line.settled = None;
        }
        if update.spent.is_some() {
            line.spent = update.spent;
        }
        // A trial that waited for a person's yes and then started a Thread is a trial like any other: it showed what the trigger does, as it is (a trigger is not changed while a run of it is open).
        let trial = line.cause == Cause::Trial;
        let showed = trial && line.native.is_some() && update.stage.shows_trial();
        // Commit the need for a fresh baseline with the result, even if we exit before the next scan.
        if !update.stage.is_open() && line.native.is_some()
            && let Some(one) = self.get(&update.trigger)
            && one.access == crate::assistant_tasks::record::Access::Edit
            && one.cursor.baseline.is_some()
            && update.n > one.cursor.counted_from
        {
            let at = self.slot(&update.trigger)?;
            self.trigger_mut(at).cursor.baseline = None;
        }
        if showed && self.get(&update.trigger).is_some_and(|one| {
            update.n > one.cursor.counted_from && !one.trial_current()
        }) {
            self.tried(&update.trigger, update.n, now)?;
        }
        // Approval can arrive while a trial is running. Revoke only the approval tied to this receipt.
        if trial && !update.stage.is_open() && update.stage != Stage::Finished {
            let at = self.slot(&update.trigger)?;
            if self.triggers[at].trial.as_ref().is_some_and(|trial| trial.n == update.n) {
                self.trigger_mut(at).trial = None;
                if matches!(self.triggers[at].state, State::Enabled { .. } | State::Paused { .. }) {
                    self.disable(&update.trigger, now)?;
                }
            }
        }
        if matches!(update.stage, Stage::Failed | Stage::TimedOut) {
            self.guard(&update.trigger, now)?;
        }
        Ok(true)
    }

    /// Writes down what a finished run cost, as far as it was reported, on its receipt. A figure that was not reported stays none.
    pub fn spent(&mut self, id: &TriggerId, n: u64, spent: Spent) -> bool {
        let Some(slot) = self.receipt_slot(id, n) else { return false };
        if !spent.is_reported() || self.receipts[slot].spent == Some(spent) {
            return false;
        }
        self.receipt_mut(slot).spent = Some(spent);
        true
    }
}
