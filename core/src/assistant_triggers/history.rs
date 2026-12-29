//! What an assistant's background work did, as the rows of the list that a person reads next to the decisions (`assistant_memory::history`).
//!
//! Nothing is stored here. A row is made from a receipt of a trigger or from a task each time it is asked for, so a restart changes nothing, a run and what came of it are ONE row however often the
//! list is made, no second record can disagree with the first, and no model writes a summary of what happened. A row says what the record says and where the Thread of the work is, and nothing of what
//! was said in it.
//!
//! The id of a row is the event itself: `run:TRIGGER:N` for the N-th wake of a trigger (a run, or the line that says one was left), `task:ID` for a task that a person's own Thread handed out. A task that
//! a trigger made is its run's row and no second one.

use super::book::Book;
use super::record::{Receipt, Skip, Stage, Trigger};
use crate::assistant_memory::history::{Outcome, Row, Spend, Why};
use crate::assistant_memory::record::Source;
use crate::assistant_tasks::phase::{Outcome as Ended, Phase};
use crate::assistant_tasks::record::{Operation, Origin};
use crate::assistant_tasks::replaced::superseded;
use crate::assistants::id::AssistantId;
use crate::assistants::snapshot::Snapshot;

/// The most rows that are made at once, the newest first.
pub const MOST_ROWS: usize = 200;

/// What became of a wake, in the words that the history uses.
pub fn outcome_of(stage: Stage, skip: Option<Skip>) -> Outcome {
    match stage {
        Stage::Claimed | Stage::Running => Outcome::Running,
        Stage::Waiting | Stage::NeedsYou | Stage::Blocked => Outcome::Waiting,
        Stage::Finished => Outcome::Finished,
        Stage::Failed => Outcome::Failed,
        Stage::TimedOut => Outcome::TimedOut,
        Stage::Stopped | Stage::Interrupted => Outcome::Stopped,
        Stage::Unproven => Outcome::Unsure,
        Stage::Offline => Outcome::Offline,
        Stage::Skipped => match skip {
            Some(Skip::Missed) => Outcome::Asleep,
            Some(Skip::Busy) => Outcome::Left(Why::Busy),
            Some(Skip::Limit) => Outcome::Left(Why::Limit),
            Some(Skip::Coalesced) => Outcome::Left(Why::Coalesced),
            Some(Skip::Agent) => Outcome::Left(Why::Agent),
            Some(Skip::Budget) => Outcome::Left(Why::Budget),
            Some(Skip::Trouble) => Outcome::Left(Why::Trouble),
            Some(Skip::Scope) => Outcome::Left(Why::Scope),
            Some(Skip::Changed) => Outcome::Left(Why::Changed),
            None => Outcome::Unchanged,
        },
    }
}

/// What became of a task, in the same words.
pub fn outcome_of_task(phase: Phase, outcome: Option<Ended>) -> Outcome {
    match phase {
        Phase::Proposed | Phase::Waiting | Phase::NeedsAnswer => Outcome::Waiting,
        Phase::Running => Outcome::Running,
        Phase::Interrupted => Outcome::Stopped,
        Phase::Uncertain => Outcome::Unsure,
        Phase::Ended => match outcome {
            Some(Ended::Done) => Outcome::Finished,
            Some(Ended::Blocked) => Outcome::Waiting,
            Some(Ended::Failed) => Outcome::Failed,
            Some(Ended::Stopped | Ended::Withdrawn | Ended::Dropped) | None => Outcome::Stopped,
        },
    }
}

/// The Thread that did the work of `task`, as the way back to it: only where the task is the assistant's own, its Thread was started, and the assistant still answers for it by the Project that it was made in
/// (`Snapshot::held_for`, the first questions of the one search of tasks: a Project that was taken back and allowed again gives back nothing of what the first allowance covered). The row itself stays
/// whatever those say, since it is what happened and not a leave to look at it. The agent's own name for the conversation is all that is kept.
fn thread_of(task: &Operation, assistant: &AssistantId, title: &str, people: &Snapshot) -> Option<Source> {
    if &task.owner != assistant {
        return None;
    }
    let child = task.child.as_ref()?;
    people.held_for(&task.owner, &task.project, &task.host, task.made).ok()?;
    Some(Source {
        host: task.host.clone(),
        agent: task.executor.agent.clone(),
        thread: child.native.clone(),
        message: None,
        task: Some(task.id.to_string()),
        title: title.to_string(),
        at: child.started,
    })
}

/// A timer consumes each slot once. Its counter covers earlier slots, even
/// when the latest slot started a run. Other sources count duplicate deliveries.
pub fn earlier_slots(row: &Row) -> Option<u32> {
    match row.wake.as_ref()? {
        (super::record::Cause::Time { .. }, _) if row.repeats > 0 => Some(row.repeats),
        _ => None,
    }
}

/// The row of one wake of a trigger. `trigger` is the trigger where it is still kept (its receipts stay when it is deleted, and the row says nothing of what it was called then), and `task` the task
/// that the wake made, where there is one.
pub fn row_of_receipt(receipt: &Receipt, trigger: Option<&Trigger>, task: Option<&Operation>, people: &Snapshot) -> Row {
    let name = trigger.filter(|one| one.assistant == receipt.assistant && one.id == receipt.trigger).map(|one| one.name.as_str()).unwrap_or_default();
    Row {
        id: format!("run:{}:{}", receipt.trigger, receipt.n),
        at: receipt.at,
        what: name.to_string(),
        outcome: outcome_of(receipt.stage, receipt.skip),
        wake: Some((receipt.cause.clone(), receipt.stage)),
        because: match receipt.other.get("watch_tail").and_then(|v| v.as_str()) {
            Some(tail) if receipt.why.is_empty() => tail.to_owned(),
            Some(tail) if receipt.why != tail => format!("{} · {tail}", receipt.why),
            _ => receipt.why.clone(),
        },
        repeats: receipt.repeats,
        spend: Spend::of(receipt.invoked(), receipt.spent.and_then(|spent| spent.tokens), receipt.spent.and_then(|spent| spent.micro_usd)),
        source: task.and_then(|task| thread_of(task, &receipt.assistant, name, people)),
        trigger: Some(receipt.trigger.to_string()),
    }
}

/// The row of a task that a person's own Thread handed out.
pub fn row_of_task(task: &Operation, people: &Snapshot) -> Row {
    let asked = task.child.is_some() || task.phase == Phase::Uncertain;
    Row {
        id: format!("task:{}", task.id),
        at: i64::try_from(task.made).unwrap_or(i64::MAX),
        what: task.title.clone(),
        outcome: outcome_of_task(task.phase, task.outcome),
        wake: None,
        because: task.note.clone().unwrap_or_default(),
        repeats: 0,
        spend: Spend::of(asked, None, None),
        source: thread_of(task, &task.owner, &task.title, people),
        trigger: None,
    }
}

/// The newest `most` of the rows, newest first. Rows of one moment keep a fixed order, by their ids, so that the same files make the same list however often it is asked for.
pub fn newest(mut rows: Vec<Row>, most: usize) -> Vec<Row> {
    rows.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    rows.truncate(most);
    rows
}

/// The Project page already has a row for each of its tasks. Keep only wakes that did not make a task,
/// and match the Project before applying the history limit. A deleted trigger leaves its receipt in the
/// full journal, but no longer tells us which Project should show it.
pub fn project_runs(book: &Book, tasks: &[Operation], people: &Snapshot, assistant: &AssistantId, project: &crate::assistants::id::ProjectId) -> Vec<Row> {
    let mut runs = Vec::new();
    for receipt in book.receipts().iter().filter(|receipt| &receipt.assistant == assistant) {
        let Some(trigger) = book.get(&receipt.trigger) else { continue };
        if &trigger.assistant != assistant || &trigger.project != project || receipt.task_in(tasks).is_some() {
            continue;
        }
        runs.push(row_of_receipt(receipt, Some(trigger), None, people));
    }
    newest(runs, MOST_ROWS)
}

/// The history of `assistant`: a row for each wake of its triggers that is kept and for each task that its Threads handed out, the newest first and no more than `MOST_ROWS`. `people` is the assistants as
/// the file has them now: it decides which rows still lead to a Thread, and never which rows there are. A preview that a person changed before it began was taken back and made again: the file says
/// what replaced it (`replaced`), so the one that stands is the row of that work and the one that was taken back for it is no second row.
pub fn rows(book: &Book, tasks: &[Operation], people: &Snapshot, assistant: &AssistantId) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for receipt in book.receipts().iter().filter(|receipt| &receipt.assistant == assistant) {
        let trigger = book.get(&receipt.trigger);
        if trigger.is_some_and(|one| &one.assistant != assistant) {
            continue;
        }
        let task = receipt.task_in(tasks);
        rows.push(row_of_receipt(receipt, trigger, task, people));
    }
    let replaced = superseded(tasks);
    rows.extend(
        tasks
            .iter()
            .filter(|task| &task.owner == assistant && matches!(task.origin, Origin::OnDemand) && !replaced.contains(&task.id))
            .map(|task| row_of_task(task, people)),
    );
    newest(rows, MOST_ROWS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::fixtures::{Rig, T0, someone};
    use super::super::record::Cause;

    #[test]
    fn held_time_survives_restart_without_becoming_a_second_delivery() {
        let rig = Rig::new("held-history-slots");
        let id = rig.trigger("every 2h");
        rig.run(|process| rig.arm(process, &id, T0));
        rig.budget.spend_all("folder budget reached");
        let before = rig.agents.asked();
        let period = 7200;
        for tick in [1, 2, 3, 3] {
            rig.run(|process| process.driver.step(T0 + tick * period));
        }
        let mut book = rig.book();
        let tasks = rig.world.tasks.read();
        let people = rig.world.people.read();
        let owner = &rig.world.owner;
        assert!(rows(&book, tasks.all(), &people, &someone()).is_empty());
        let list = rows(&book, tasks.all(), &people, owner);
        let mut row = list.into_iter().find(|row| row.outcome == Outcome::Left(Why::Budget)).unwrap();
        let due = T0 + 3 * period;
        assert_eq!(row.wake, Some((Cause::Time { due }, Stage::Skipped)));
        assert_eq!(earlier_slots(&row), Some(2));
        assert_eq!(row.spend, Spend::NoRequest);
        assert!(row.source.is_none());
        assert_eq!(rig.agents.asked(), before);
        let latest = book.latest_of(&id).unwrap().n;
        let slot = book.receipt_slot(&id, latest).unwrap();
        book.receipt_mut(slot).assistant = someone();
        assert!(rows(&book, tasks.all(), &people, &someone()).is_empty());
        assert!(rows(&book, tasks.all(), &people, owner).iter().all(|other| other.id != row.id));

        row.wake = Some((Cause::Files, Stage::Skipped));
        assert_eq!(earlier_slots(&row), None);
    }
}
