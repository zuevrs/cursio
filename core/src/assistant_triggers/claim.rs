//! Taking a place for a run: the one change that decides whether an event wakes a model, and writes down that it did, whole or not at all.
//!
//! It is made under the turn that changes the file, on the file as it is NOW, so that of two workers that see the same event at one moment only the first takes the place and the second finds the line
//! the first wrote. In this order, the first that says no is the answer, and none of them asks a model for anything:
//!
//! 1. the trigger is on (a run by hand is also allowed while it is switched off or paused, and a trigger that is done is never woken);
//! 2. the event is new: a moment that is at or before the latest one handled is the same moment (a clock that was put back); a content fingerprint that is the one already claimed is no change; news of a
//!    pull request that was heard a moment ago is the same news (`Decision::Duplicate`, and nothing is written for a moment or a fingerprint);
//! 3. nothing of the trigger waits for a yes or goes on beyond what it may, and the day's runs and the runs at once are within the limits (`limits`): else the skip is written down once, with the reason,
//!    and what an event is then depends on its kind: a moment and a pull request are used up (they do not come again), a change of files is left, so that the next look takes it when there is room;
//! 4. otherwise the place is taken: a receipt is written, the cursor moves past the event in the same write, and a one-time trigger is done.
//!
//! What is written here is the CLAIM. What came of the start is written after it (`landing`), and a claim that no start ever answered is not started again by itself (`settle`).

use super::Fault;
use super::book::Book;
use super::limits::{self, Active, Caps, Held};
use super::record::{Cause, Cursor, Missed, Receipt, Skip, Stage, State, TriggerId};
use serde_json::Map;

/// What a wake is told when the trigger is not the one it was made from. Nothing is written for it, and the event is taken at the next look at the trigger as it is.
pub(super) const CHANGED_SINCE: &str = "the trigger was changed since this was seen";

/// What an event uses up of the trigger once it is handled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advance {
    /// A moment of a time: the cursor goes to it, and a one-time trigger is done.
    Time { due: i64, once: bool },
    /// The content of files: what is claimed becomes the baseline that the next look is compared with.
    Baseline(String),
    /// Nothing: news of a pull request is known by its key, a run by hand by the person who asked.
    Nothing,
}

/// What is asked for a wake.
#[derive(Clone, Debug)]
pub struct Want {
    pub trigger: TriggerId,
    pub cause: Cause,
    /// What makes the same event one line (`event::time_key`, `files_key`, `github_key`).
    pub key: String,
    pub advance: Advance,
    /// For how many seconds a second wake with the same key is the same news (0: the key is not asked, the cursor or the baseline says it).
    pub memory: i64,
    /// Whether an event that is held back stays an event, to be taken when there is room: a change of files is, a moment and a pull request are not.
    pub defer: bool,
    /// The tasks that use a place now, from the task layer.
    pub active: Active,
    /// How many earlier moments were passed over just before this one.
    pub passed: u32,
    /// The revision of the trigger that the wake was made from: a trigger that was changed since is not woken by what its earlier self was told.
    pub seen: u64,
    /// What else is to be said of the wake in its line (more pull requests that one run covers), where there is something.
    pub note: String,
}

/// The place that a claim took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    pub trigger: TriggerId,
    /// The number of the receipt, which is also the run that the task is known by in the task layer.
    pub n: u64,
}

/// What the claim came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The place is taken and written down: whatever starts the run has to answer for it.
    Go(Granted),
    /// The event was handled already: nothing is written and nothing wakes.
    Duplicate,
    /// A limit or a run that is not over holds it back: it is written down as a skip, and nothing wakes.
    Held(Held),
    /// The trigger is not in a state to wake (switched off, paused or done): nothing is written.
    Quiet(&'static str),
}

impl Cursor {
    /// Reset the trial period and file watch, keeping the last consumed tick across a clock rollback.
    /// Editing the schedule itself clears that boundary in Book::edit.
    pub(super) fn restart(&mut self, now: i64) {
        let handled = self.handled.map_or(now, |last| last.max(now));
        *self = Self { seq: self.seq, counted_from: self.seq, handled: Some(handled), ..Self::default() };
    }
}

impl Book {
    /// Whether the event that `advance` says was handled already: a moment at or before the latest one handled (whatever the clock says now), or the content that is the baseline already.
    pub(super) fn is_handled(&self, at: usize, advance: &Advance) -> bool {
        let cursor = &self.triggers[at].cursor;
        match advance {
            Advance::Time { due, .. } => cursor.handled.is_some_and(|handled| *due <= handled),
            Advance::Baseline(fingerprint) => cursor.baseline.as_deref() == Some(fingerprint.as_str()),
            Advance::Nothing => false,
        }
    }

    /// Moves the cursor past an event that is handled.
    pub(super) fn advance(&mut self, at: usize, advance: &Advance, now: i64) {
        match advance {
            Advance::Time { due, once } => {
                let one = self.trigger_mut(at);
                one.cursor.handled = Some(one.cursor.handled.map_or(*due, |have| have.max(*due)));
                if *once {
                    one.state = State::Done { at: now };
                }
            }
            Advance::Baseline(fingerprint) => {
                if self.triggers[at].cursor.baseline.as_deref() != Some(fingerprint.as_str()) {
                    self.trigger_mut(at).cursor.baseline = Some(fingerprint.clone());
                }
            }
            Advance::Nothing => {}
        }
    }

    /// A line that says one wake was left, for `skip` and `why`, in the place of the trigger's next receipt.
    pub(super) fn push_skip(&mut self, at: usize, cause: Cause, key: String, skip: Skip, why: &str, now: i64) -> Result<(), Fault> {
        let n = self.take_number(at);
        let (trigger, assistant) = (self.triggers[at].id.clone(), self.triggers[at].assistant.clone());
        self.push_receipt(Receipt {
            trigger,
            assistant,
            n,
            at: now,
            cause,
            key,
            stage: Stage::Skipped,
            skip: Some(skip),
            why: super::one_line(why),
            task: None,
            native: None,
            settled: Some(now),
            spent: None,
            repeats: 0,
            told_decision: false,
            told_result: false,
            other: Map::new(),
        })
    }

    /// Decides what a wake comes to, and writes it down. See the module's words for the order.
    pub fn decide(&mut self, want: &Want, caps: &Caps, now: i64) -> Result<Decision, Fault> {
        self.decide_in(want, caps, now, &crate::assistant_availability::folder())
    }

    pub(super) fn decide_in(&mut self, want: &Want, caps: &Caps, now: i64, switches: &std::path::Path) -> Result<Decision, Fault> {
        let at = self.slot(&want.trigger)?;
        let trigger = self.triggers[at].clone();
        match (&trigger.state, want.cause.by_hand()) {
            (State::Enabled { .. }, _) | (State::Disabled | State::Paused { .. }, true) => {}
            (State::Done { .. }, _) => return Ok(Decision::Quiet("the trigger is done")),
            (State::Paused { .. }, false) => return Ok(Decision::Quiet("the trigger is paused")),
            (State::Disabled, false) => return Ok(Decision::Quiet("the trigger is switched off")),
        }
        if trigger.revision != want.seen {
            return Ok(Decision::Quiet(CHANGED_SINCE));
        }
        // The schedule revision does not change when the assistant is paused.
        // Check before consuming a key, moving the cursor or counting a repeat.
        let Some(period) = crate::assistants::holder::Activation::read_in(switches, trigger.assistant.as_str()) else {
            return Ok(Decision::Quiet(CHANGED_SINCE));
        };
        if let Cause::Time { due } = &want.cause && !period.after_resume(*due) {
            return Ok(Decision::Quiet(CHANGED_SINCE));
        }
        if self.is_handled(at, &want.advance) {
            return Ok(Decision::Duplicate);
        }
        // A held delivery consumes the event too, even if the limit clears before it is delivered again.
        if want.memory > 0
            && let Some(slot) = self.receipts.iter().rposition(|line| {
                line.trigger == trigger.id && line.key == want.key && now.saturating_sub(line.at) < want.memory
            })
        {
            let line = self.receipt_mut(slot);
            line.repeats = line.repeats.saturating_add(1);
            return Ok(Decision::Duplicate);
        }
        if let Err(held) = limits::check(self, &trigger, &want.active, caps, now) {
            if want.cause.by_hand() {
                return Ok(Decision::Held(held));
            }
            let words = super::one_line(&held.words());
            let last = self.receipts.iter().rposition(|line| line.trigger == trigger.id);
            let same = last.filter(|slot| {
                let line = &self.receipts[*slot];
                line.n > trigger.cursor.counted_from && want.memory == 0 && line.stage == Stage::Skipped
                    && line.skip == Some(held.skip()) && line.why == words
            });
            match same {
                // The same hold, still: one line however many moments it covers, which says how many came after the first (and a change of files, which is looked at again and again, writes nothing).
                Some(_) if want.defer => {}
                Some(slot) => {
                    let line = self.receipt_mut(slot);
                    line.repeats = line.repeats.saturating_add(1).saturating_add(want.passed);
                    line.at = now;
                    line.cause = want.cause.clone();
                    line.key = want.key.clone();
                    line.settled = Some(now);
                }
                None => {
                    self.push_skip(at, want.cause.clone(), want.key.clone(), held.skip(), &words, now)?;
                    if want.passed > 0 && let Some(line) = self.receipts.last_mut() {
                        line.repeats = want.passed;
                    }
                }
            }
            if !want.defer {
                self.advance(at, &want.advance, now);
            }
            return Ok(Decision::Held(held));
        }
        // A recovery check answers one offer. Two windows may see it before either
        // writes its claim, even when the automatic quota permits parallel work.
        if want.cause == Cause::Manual {
            if want.active.trigger > 0 || self.open_of(&trigger.id).next().is_some() {
                return Ok(Decision::Quiet("a run is already open"));
            }
            // A later parallel run can finish before the missing launch receipt arrives.
            // Its result says nothing about whether that earlier request was delivered.
            let mut runs = self.receipts.iter().rev().filter(|line| line.trigger == trigger.id && line.is_run());
            if runs.next().is_some_and(|line| line.stage == Stage::Unproven)
                || runs.any(|line| line.n > trigger.cursor.counted_from && line.stage == Stage::Unproven && line.task.is_none())
            {
                return Ok(Decision::Quiet("the previous start is uncertain"));
            }
        }
        let n = if want.key.starts_with("watch:") && let Some(slot) = self.watch_slot(&trigger) {
            self.receipts.remove(slot).n
        } else {
            self.take_number(at)
        };
        let why = if !want.note.is_empty() {
            super::one_line(&want.note)
        } else if want.passed > 0 {
            format!("{} earlier times were passed over", want.passed)
        } else {
            String::new()
        };
        self.push_receipt(Receipt {
            trigger: trigger.id.clone(),
            assistant: trigger.assistant.clone(),
            n,
            at: now,
            cause: want.cause.clone(),
            key: want.key.clone(),
            stage: Stage::Claimed,
            skip: None,
            why,
            task: None,
            native: None,
            settled: None,
            spent: None,
            // Settlement replaces the reason with the outcome. Keep the earlier slots in history.
            repeats: if matches!(want.cause, Cause::Time { .. }) { want.passed } else { 0 },
            told_decision: false,
            told_result: false,
            other: Map::new(),
        })?;
        self.advance(at, &want.advance, now);
        self.trigger_mut(at).cursor.missed = None;
        Ok(Decision::Go(Granted { trigger: trigger.id, n }))
    }

    /// Writes down that a time was due and the computer was not there for it, and that is all: the moments were not run, and the latest is handled so that none comes after it. Moments that are missed one
    /// after another are ONE line and one offer of a check now (`Cursor::missed`), never a line for each; a run, by hand or not, answers the offer.
    pub fn missed(&mut self, id: &TriggerId, due: i64, passed: u32, once: bool, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if !self.triggers[at].is_enabled() || self.triggers[at].cursor.handled.is_some_and(|handled| due <= handled) {
            return Ok(());
        }
        let count = passed.saturating_add(1);
        let before = self.triggers[at].cursor.missed.clone();
        let total = before.as_ref().map_or(count, |missed| missed.count.saturating_add(count));
        let from = before.as_ref().map_or(due, |missed| missed.from);
        let words = format!("{total} time{} passed while the computer was off, asleep or Cursio was not running; none was run", if total == 1 { "" } else { "s" });
        // A pause or disable ends the offer. Keep the previous period visible in history.
        let merge = before.as_ref().and_then(|missed| self.latest_of(id).filter(|last| {
            last.stage == Stage::Skipped && last.skip == Some(Skip::Missed) && last.cause == Cause::Time { due: missed.to }
        })).map(|last| last.n);
        match merge.and_then(|n| self.receipt_slot(id, n)) {
            Some(slot) => {
                let line = self.receipt_mut(slot);
                line.at = now;
                line.key = super::event::time_key(due);
                line.cause = Cause::Time { due };
                line.why = words;
                line.settled = Some(now);
            }
            None => self.push_skip(at, Cause::Time { due }, super::event::time_key(due), Skip::Missed, &words, now)?,
        }
        self.advance(at, &Advance::Time { due, once }, now);
        self.trigger_mut(at).cursor.missed = Some(Missed { from, to: due, count: total });
        Ok(())
    }

    /// A one-time trigger whose moment went by while it was paused or being switched on again: it is over, with a line that says why, and nothing is run for it.
    pub fn over(&mut self, id: &TriggerId, due: i64, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if !self.triggers[at].is_enabled() {
            return Ok(());
        }
        self.push_skip(at, Cause::Time { due }, super::event::time_key(due), Skip::Missed, "its moment went by before it was switched on again", now)?;
        self.trigger_mut(at).state = State::Done { at: now };
        Ok(())
    }

    /// Sets what the files were at the last look that was no event: the first look after a trigger is switched on, and what they become while a run of the trigger goes on (what a run does to the
    /// files is not what starts the next one). A look that finds the baseline as it is writes nothing.
    pub fn set_baseline(&mut self, id: &TriggerId, fingerprint: &str) -> Result<(), Fault> {
        let at = self.slot(id)?;
        self.advance(at, &Advance::Baseline(fingerprint.to_string()), 0);
        Ok(())
    }
}
