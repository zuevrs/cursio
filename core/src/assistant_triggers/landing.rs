//! What a start came to, written on the claim that it answers, and what is done about a run that fails.
//!
//! A claim (`claim`) takes a place and says nothing of whether anything started; the start is made outside the file (`door`), and one of four things is written after it:
//!
//! - the Thread started: the claim becomes a running one, with its task and its Thread;
//! - the task is written down and waits for a person's yes: a decision, and nothing runs;
//! - it cannot be told whether the start happened: it is `Unproven`, and NOTHING IS SENT AGAIN by anything here (a person says what became of it in the task layer);
//! - nothing was started, for certain: the place is given back (a skipped line does not count in any limit), and what the refusal says is done about it: a trigger whose assistant lost its allowance
//!   or whose agent, account or folder changed is PAUSED, never run as something else; one whose agent is signed out or whose budget is spent only skips.
//!
//! A run that fails of its own accord counts toward the guard: three in a row pause the trigger, with the reason and an explicit resume. What the world did (the network, the provider, a limit)
//! neither counts nor ends the count (`runs::Blame`), and a computer that slept is nothing of the sort.

use super::Fault;
use super::book::Book;
use super::claim::Advance;
use super::door::{Barred, Launched};
use super::one_line;
use super::record::{Cause, Pause, Receipt, Skip, Stage, TriggerId};
use crate::runs::{Blame, GUARD_AFTER};

/// Puts a receipt in a place, noting what a person has not been told of it yet: a new thing to decide (a yes, an answer, a blocker) is told once, a finished run's result once.
pub(super) fn set_stage(line: &mut Receipt, stage: Stage, now: i64) {
    if line.stage != stage {
        if matches!(stage, Stage::Waiting | Stage::NeedsYou | Stage::Blocked | Stage::Unproven | Stage::TimedOut) {
            line.told_decision = false;
        }
        if matches!(stage, Stage::Finished | Stage::Failed) {
            line.told_result = false;
        }
        line.stage = stage;
    }
    if !stage.is_open() && line.settled.is_none() {
        line.settled = Some(now);
    }
}

fn skip_of(barred: &Barred) -> Skip {
    match barred {
        Barred::Scope(_) => Skip::Scope,
        Barred::Changed(_) => Skip::Changed,
        Barred::Agent(_) => Skip::Agent,
        Barred::Budget(_) => Skip::Budget,
        Barred::Limit(_) => Skip::Limit,
        Barred::Trouble(_) | Barred::NotStarted(_) => Skip::Trouble,
    }
}

impl Book {
    /// How many runs of the trigger failed of their own accord one after another, counting back from the newest, and the words of the newest of them. A run that finished well ends the count; a run that
    /// the network, the provider or a limit failed, one that was skipped, one that waits, one that was interrupted and one that was stopped leave it as it was.
    pub fn failures_in_a_row(&self, id: &TriggerId) -> (usize, String) {
        let Some(trigger) = self.get(id) else { return (0, String::new()) };
        let mut lines: Vec<&Receipt> = self.receipts_of(id).filter(|line| line.n > trigger.cursor.counted_from).collect();
        lines.sort_by_key(|line| std::cmp::Reverse(line.n));
        let (mut count, mut why) = (0, String::new());
        for line in lines {
            match line.stage {
                Stage::Failed if !Blame::of(&line.why).counts() => {}
                Stage::Failed | Stage::TimedOut => {
                    if count == 0 {
                        why = line.why.clone();
                    }
                    count += 1;
                }
                Stage::Finished => break,
                _ => {}
            }
        }
        (count, why)
    }

    /// Pauses the trigger when it has failed `GUARD_AFTER` times in a row, saying why. A trigger that is not on is left as it is.
    pub(super) fn guard(&mut self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        let (count, why) = self.failures_in_a_row(id);
        if count < GUARD_AFTER {
            return Ok(());
        }
        let why = if why.is_empty() { "it did not say why".to_string() } else { why };
        self.pause(id, Pause::Failures, &format!("the last {GUARD_AFTER} runs failed ({why}): look at their Threads, mend what they say, then resume it"), now)
    }

    /// Writes what the launch of the run `n` came to on its claim. A claim that is not waiting for an answer any more (it was written already, by this or by another worker) is left as it is.
    pub fn landed(&mut self, id: &TriggerId, n: u64, launched: &Launched, now: i64) -> Result<(), Fault> {
        let slot = self.receipt_slot(id, n).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if !matches!(self.receipts[slot].stage, Stage::Claimed | Stage::Unproven) {
            return Ok(());
        }
        let trial = self.receipts[slot].cause == Cause::Trial;
        match launched {
            Launched::Started { task, native } => {
                let line = self.receipt_mut(slot);
                set_stage(line, Stage::Running, now);
                line.task = Some(task.clone());
                line.native = Some(native.clone());
                line.settled = None;
                if trial {
                    self.tried(id, n, now)?;
                }
            }
            Launched::Waiting { task, why } => {
                let line = self.receipt_mut(slot);
                set_stage(line, Stage::Waiting, now);
                line.task = Some(task.clone());
                line.why = one_line(why);
            }
            Launched::Unproven { task, why } => {
                let line = self.receipt_mut(slot);
                set_stage(line, Stage::Unproven, now);
                line.task = task.clone();
                line.why = one_line(why);
            }
            Launched::Refused(barred) => self.refused(id, slot, barred, now)?,
        }
        Ok(())
    }

    /// A claim whose start was refused for certain: the place goes back, and what the refusal says is done.
    fn refused(&mut self, id: &TriggerId, slot: usize, barred: &Barred, now: i64) -> Result<(), Fault> {
        if let Barred::NotStarted(words) = barred {
            let stage = if Blame::of(words) == Blame::Network { Stage::Offline } else { Stage::Failed };
            let line = self.receipt_mut(slot);
            set_stage(line, stage, now);
            line.why = one_line(words);
            return self.guard(id, now);
        }
        // A worker may return after its claim expired and a person resumed
        // the trigger. Its refusal concerns the previous approval only.
        let current = self.get(id).is_some_and(|one| self.receipts[slot].n > one.cursor.counted_from);
        let line = self.receipt_mut(slot);
        set_stage(line, Stage::Skipped, now);
        line.skip = Some(skip_of(barred));
        line.why = one_line(barred.words());
        if current {
            self.pause_for(id, barred, now)?;
        }
        Ok(())
    }

    /// A refusal that says the trigger cannot go on as it is pauses it; the others leave it on.
    fn pause_for(&mut self, id: &TriggerId, barred: &Barred, now: i64) -> Result<(), Fault> {
        match barred {
            Barred::Scope(words) => self.pause(id, Pause::Scope, &format!("{words}: allow the assistant in this folder again, then resume it"), now),
            Barred::Changed(words) => self.pause(id, Pause::Changed, &format!("{words}: resume it to go on with what it is now, or change it"), now),
            _ => Ok(()),
        }
    }

    /// An event that could not be made a run before anything was claimed (the assistant, the agent, the account or the budget said no): written as a skipped line, and the event is used up. The same event
    /// again is nothing more, and a later event refused for the same reason is the same line, which counts it. A refusal that says the trigger cannot go on pauses it.
    pub fn barred(&mut self, id: &TriggerId, cause: Cause, key: String, advance: &Advance, barred: &Barred, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if self.is_handled(at, advance) {
            return Ok(());
        }
        let skip = skip_of(barred);
        let words = one_line(barred.words());
        let last = self.receipts.iter().rposition(|line| line.trigger == *id).filter(|slot| {
            let line = &self.receipts[*slot];
            let one = &self.triggers[at];
            line.assistant == one.assistant && line.n > one.cursor.counted_from
                && line.stage == Stage::Skipped && line.skip == Some(skip)
        });
        match last {
            Some(slot) if self.receipts[slot].key == key => {}
            Some(slot) if self.receipts[slot].why == words => {
                let line = self.receipt_mut(slot);
                // Status and history read the latest consumed slot from the receipt.
                // Keep its identity together, without extending a file or PR dedup window.
                if matches!(line.cause, Cause::Time { .. }) && matches!(cause, Cause::Time { .. }) {
                    line.cause = cause;
                    line.key = key;
                    line.at = now;
                }
                line.repeats = line.repeats.saturating_add(1);
                line.settled = Some(now);
            }
            _ => self.push_skip(at, cause, key, skip, &words, now)?,
        }
        self.advance(at, advance, now);
        self.pause_for(id, barred, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::fixtures::{T0, bare, bare_trigger, someone, time_want};
    use super::super::record::Quota;

    #[test]
    fn held_slots_follow_the_latest_due_only_within_one_activation() {
        let mut book = bare();
        let owner = someone();
        let id = bare_trigger(&mut book, &owner, "every 23m", Quota::default());
        let other = bare_trigger(&mut book, &owner, "every 41m", Quota::default());
        let hold = Barred::Budget("project budget exhausted".into());
        let refuse = |book: &mut Book, due| {
            let want = time_want(book, &id, due);
            book.barred(&id, want.cause, want.key, &want.advance, &hold, due + 4).unwrap();
        };
        let period = 23 * 60;
        for slot in [1, 2, 1, 2] {
            refuse(&mut book, T0 + slot * period);
        }
        let due = T0 + 2 * period;
        let line = book.latest_of(&id).unwrap();
        assert_eq!((&line.cause, line.at, line.repeats), (&Cause::Time { due }, due + 4, 1));
        assert_eq!(line.key, time_want(&book, &id, due).key);
        assert!(book.latest_of(&other).is_none());
        let at = book.slot(&id).unwrap();
        book.trigger_mut(at).cursor.restart(due + 9);
        refuse(&mut book, due + period);
        assert_eq!(book.receipts_of(&id).count(), 2);
        assert_eq!(book.latest_of(&id).unwrap().repeats, 0);
    }
}
