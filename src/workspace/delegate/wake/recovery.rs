//! Decide whether a window with no enabled schedule should wake the driver.
//! This is a read-only check. Only the driver may attach a task or settle a run.
use crate::assistant_tasks::book::Book as Tasks;
use crate::assistant_tasks::record::Operation;
use crate::assistant_triggers::book::Book;
use crate::assistant_triggers::record::{Receipt, Stage, press_of};
use crate::assistant_triggers::settle::{Watched, follow};

pub(super) fn pending(book: &Book, read_tasks: impl FnOnce() -> Tasks) -> bool {
    let tasks = std::cell::LazyCell::new(read_tasks);
    book.receipts().iter().any(|line| match line.stage {
        Stage::Interrupted => line.resumed(tasks.all()),
        Stage::Unproven => {
            // As in Driver::settle_at, only the current claim can recover without a task id.
            if line.task.is_none() && !book.get(&line.trigger).is_some_and(|one| {
                line.n > one.cursor.counted_from && line.n == one.cursor.seq
            }) {
                return false;
            }
            can_settle(line, tasks.all())
        }
        _ => false,
    })
}

/// Match the same identity as Receipt::task_in, which is private to the driver.
pub(super) fn can_settle(line: &Receipt, tasks: &[Operation]) -> bool {
    let press = press_of(&line.trigger, line.n);
    let task = tasks.iter().find(|task| {
        task.owner == line.assistant && task.press == press
            && task.origin.scheduled_key().as_deref() == Some(press.as_str())
            && line.task.as_ref().is_none_or(|id| id == &task.id)
            && line.native.as_ref().is_none_or(|native| task.child.as_ref().is_some_and(|child| &child.native == native))
    });
    // An unchanged uncertain start must not keep an idle window polling.
    task.is_some() && follow(line, task, &Watched::default(), line.at).is_some()
}
