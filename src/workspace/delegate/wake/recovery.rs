//! Decide whether a window with no enabled schedule should wake the driver.
//! This is a read-only check. Only the driver may attach a task or settle a run.
use crate::assistant_tasks::book::Book as Tasks;
use crate::assistant_tasks::record::Operation;
use crate::assistant_triggers::book::Book;
use crate::assistant_triggers::record::{Receipt, Stage};
use crate::assistant_triggers::settle::{Watched, follow};

pub(super) fn pending(book: &Book, read_tasks: impl FnOnce() -> Tasks) -> bool {
    let tasks = std::cell::LazyCell::new(read_tasks);
    book.receipts().iter().any(|line| match line.stage {
        Stage::Interrupted => line.resumed(tasks.all()),
        Stage::Unproven => book.should_follow(line) && can_settle(line, tasks.all()),
        _ => false,
    })
}

pub(super) fn can_settle(line: &Receipt, tasks: &[Operation]) -> bool {
    // An unchanged uncertain start must not keep an idle window polling.
    line.task_in(tasks).is_some_and(|task| follow(line, Some(task), &Watched::default(), line.at).is_some())
}
