//! What a person is told, and when: a decision that is theirs, or a result that is real, once each.
//!
//! A trigger that runs by itself must not talk by itself. What it says is only:
//!
//! - a DECISION that waits for the person: a run that waits for a yes (no grant covers it), a question its Thread asked, a blocker it reported, a run that went on past its time, a run that cannot be
//!   told to have started, and a trigger that paused itself (its guard, a lost allowance, a change of what it runs as). Each is said once, when it comes, and is not said again by the events that come
//!   after it and are held back behind it;
//! - a RESULT that is real: a run that ended and said what it did, and a run that failed of its own accord.
//!
//! Nothing else is said: a skipped event, an event that changed nothing, a computer that was asleep, a lost network, a Thread that was interrupted, a run the person stopped, and the pause the person
//! asked for are all in the history and on the trigger's line, and nowhere in a notification. Where the person's own Thread is to hear that a task ended, the task layer already owes it that, once, with
//! a receipt (`assistant_tasks`): this module says nothing to a Thread, so that the Thread that made a trigger is never told the same thing twice.
//!
//! A notice is taken (`Book::take_notices`) in the same change that marks it told, so that two screens that ask at once cannot both say it.

use super::book::Book;
use super::record::{Pause, Stage, State, TriggerId};
use crate::assistants::id::AssistantId;

/// What kind of thing is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// Something that waits for the person.
    Decision,
    /// Something that came to an end.
    Result,
}

/// One thing to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub trigger: TriggerId,
    pub assistant: AssistantId,
    /// The run it is about, where it is about one.
    pub n: Option<u64>,
    pub kind: NoticeKind,
    /// What the trigger is called.
    pub title: String,
    /// What there is to say, in a line.
    pub words: String,
}

/// The head of what is said of a stage, and what kind of thing it is; none for a stage that nothing is said of.
fn said(stage: Stage) -> Option<(NoticeKind, &'static str)> {
    match stage {
        Stage::Waiting => Some((NoticeKind::Decision, "waits for your yes")),
        Stage::NeedsYou => Some((NoticeKind::Decision, "needs your answer")),
        Stage::Blocked => Some((NoticeKind::Decision, "could not go on")),
        Stage::Unproven => Some((NoticeKind::Decision, "may not have started")),
        Stage::TimedOut => Some((NoticeKind::Decision, "is taking longer than it may")),
        Stage::Finished => Some((NoticeKind::Result, "finished")),
        Stage::Failed => Some((NoticeKind::Result, "failed")),
        Stage::Claimed | Stage::Running | Stage::Stopped | Stage::Interrupted | Stage::Offline | Stage::Skipped => None,
    }
}

impl Book {
    /// The window can point to an existing preview, never approve it. A
    /// receipt left by a previous owner, a manual trial or a later round
    /// cannot speak for the current schedule. Results use the task receipt.
    pub(crate) fn awaits_review(&self, task: &crate::assistant_tasks::record::Operation) -> bool {
        use crate::assistant_tasks::phase::Phase;
        if !crate::assistant_availability::current(task.owner.as_str(), task.made)
            || task.phase != Phase::Proposed || task.round != 0 || task.child.is_some()
            || task.caller.binding.is_none() || task.caller.thread.is_empty() || !task.caller.host.is_empty()
            || !task.host.is_empty() || task.origin.scheduled_key().is_none()
        {
            return false;
        }
        self.receipts().iter().any(|line| {
            line.stage == Stage::Waiting && !line.cause.by_hand() && !line.told_decision && !line.told_result
                && line.native.is_none() && line.settled.is_none()
                && line.task.as_ref() == Some(&task.id) && line.task_in(std::slice::from_ref(task)).is_some()
                && self.get(&line.trigger).is_some_and(|rule| {
                    rule.assistant == task.owner && rule.project == task.project && rule.source == task.caller
                        && rule.folder == task.folder && rule.access == task.access
                })
        })
    }

    /// What is to be told now, at most `most` things, marked told so that it is not told again. A pause that the person asked for is not told to them.
    pub fn take_notices(&mut self, most: usize) -> Vec<Notice> {
        let mut out = Vec::new();
        for at in 0..self.triggers.len() {
            if out.len() >= most {
                return out;
            }
            let one = &self.triggers[at];
            let State::Paused { why, note, .. } = &one.state else { continue };
            if one.cursor.pause_told || *why == Pause::Manual || !self.may_notify(&one.id, &one.assistant) {
                continue;
            }
            out.push(Notice {
                trigger: one.id.clone(),
                assistant: one.assistant.clone(),
                n: None,
                kind: NoticeKind::Decision,
                title: one.name.clone(),
                words: format!("{}: {note}", why.words()),
            });
            self.trigger_mut(at).cursor.pause_told = true;
        }
        for slot in 0..self.receipts.len() {
            if out.len() >= most {
                break;
            }
            let line = &self.receipts[slot];
            let Some((kind, head)) = said(line.stage) else { continue };
            let told = if kind == NoticeKind::Decision { line.told_decision } else { line.told_result };
            if told || !self.may_notify(&line.trigger, &line.assistant) {
                continue;
            }
            // An offer from before the pause no longer has a startable grant.
            if line.stage == Stage::Waiting && !crate::assistant_availability::current(line.assistant.as_str(), line.at.max(0) as u64) {
                continue;
            }
            let title = self.get(&line.trigger)
                .filter(|one| one.assistant == line.assistant)
                .map(|one| one.name.clone());
            let notice = title.map(|title| Notice {
                trigger: line.trigger.clone(),
                assistant: line.assistant.clone(),
                n: Some(line.n),
                kind,
                title,
                words: if line.why.is_empty() { head.to_string() } else { format!("{head}: {}", line.why) },
            });
            let line = self.receipt_mut(slot);
            if kind == NoticeKind::Decision {
                line.told_decision = true;
            } else {
                line.told_result = true;
            }
            out.extend(notice);
        }
        out
    }
}

#[cfg(all(test, feature = "gui"))]
mod tests {
    use super::*;
    use crate::assistant_triggers::fixtures::{Rig, T0};

    #[test]
    fn a_mismatched_receipt_cannot_borrow_a_rules_title_or_block_the_next_notice() {
        let rig = Rig::new("notice-receipt-owner");
        let id = rig.trigger("every 1h");
        rig.run(|process| rig.arm(process, &id, T0));
        rig.grants.refuse("review required");
        rig.run(|process| process.driver.step(T0 + 3600));
        let mut book = rig.book();
        let slot = book.receipt_slot(&id, 1).unwrap();
        let first = book.receipt_mut(slot);
        first.assistant = super::super::fixtures::someone();
        first.told_result = false;
        let notices = book.take_notices(1);
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].assistant, rig.world.owner);
        assert_eq!(notices[0].n, Some(2));
        assert!(book.take_notices(1).is_empty());
    }

    #[test]
    fn only_a_bound_pending_scheduled_offer_can_reopen_its_preview() {
        let rig = Rig::new("notice-pending-preview");
        let id = rig.trigger("every 1h");
        rig.run(|process| rig.arm(process, &id, T0));
        rig.grants.refuse("review required");
        rig.run(|process| process.driver.step(T0 + 3600));
        let line = rig.last(&id);
        assert_eq!(line.stage, Stage::Waiting);
        let mut task = rig.task(line.task.as_ref().unwrap());
        let mut book = rig.book();
        assert!(!book.awaits_review(&task));
        task.caller.binding = crate::assistants::id::BindingId::fresh(|_| false);
        assert!(!book.awaits_review(&task));
        let at = book.all().iter().position(|one| one.id == id).unwrap();
        book.trigger_mut(at).source = task.caller.clone();
        assert!(book.awaits_review(&task));
        let mut changed = task.clone();
        changed.press = String::new();
        assert!(!book.awaits_review(&changed));
        changed = task.clone();
        changed.owner = crate::assistants::id::AssistantId::fresh(|one| one == &task.owner).unwrap();
        assert!(!book.awaits_review(&changed));
        task.caller.thread.push_str("-reused");
        assert!(!book.awaits_review(&task));
    }
}
