//! Which tasks are only an earlier preview of another one.
//!
//! A person who changes a preview before it is said yes to (leaves a part out, adds a decision) does not make a second piece of work: the preview that stood is taken back, it ends as `Withdrawn`,
//! and a fresh one is made in its place, with the old one saying which (`Operation::replaced_by`, written by `Book::link_preview`). Both stay in the file as they happened, and what a program is
//! told of the old one is what the file says: it was taken back, and what replaced it. A list that shows or counts WORK shows the preview that stands, so that one request is one line and a count
//! of tasks is a count of work.
//!
//! This only reads. It leaves a task out of a list and never out of the file, and only where the file itself proves that it was replaced: it was taken back, what replaced it is among the tasks that
//! the list is about, and that was made for the same assistant, conversation, Project, Computer and account (what `Book::link_preview` asks before it writes the link). A task that a person took
//! back without making another, one whose replacement is not among them, and one that stopped some other way, are rows like any other and say what they are. A list that may not show every task of
//! the file (`assistant_find`) gives only the ones it may show: what it may not show takes nothing out of it, and nothing in what it shows tells that such a task is there.

use super::id::OperationId;
use super::phase::{Outcome, Phase};
use super::record::Operation;
use std::collections::{HashMap, HashSet};

/// The task that stands in the place of `task`, where `task` is a preview that was taken back and made again, and the file keeps the one that replaced it.
fn successor<'a>(task: &Operation, kept: &HashMap<&OperationId, &'a Operation>) -> Option<&'a Operation> {
    if task.phase != Phase::Ended || task.outcome != Some(Outcome::Withdrawn) {
        return None;
    }
    let next = *kept.get(task.replaced_by.as_ref()?)?;
    // What a link is written for (`Book::link_preview`), none of which changes after a task is made: a task of another assistant, conversation, Project, Computer or account is no replacement.
    let of_the_same_work = next.owner == task.owner && next.caller == task.caller && next.project == task.project && next.host == task.host && next.account == task.account;
    (next.id != task.id && of_the_same_work).then_some(next)
}

/// The tasks among `tasks` that a later preview of the same work replaced, and that are no work of their own: a list of tasks leaves them out and a count of tasks does not count them. `tasks` is
/// the set that the list is about, so that a replacement that is not in it (it is gone from the file, or the list may not show it) takes nothing out of the list. One that was replaced by a
/// preview that was itself replaced is among them, and the last preview of the chain is not, whatever became of it: where a person said no to it, it is a task that was taken back, and says so. A
/// chain that comes back to where it began, or is longer than `tasks` is, cannot be believed, and none of it is left out.
pub fn superseded<'a>(tasks: impl IntoIterator<Item = &'a Operation>) -> HashSet<OperationId> {
    let tasks: Vec<&Operation> = tasks.into_iter().collect();
    let kept: HashMap<&OperationId, &Operation> = tasks.iter().map(|task| (&task.id, *task)).collect();
    let mut replaced = HashSet::new();
    for task in &tasks {
        let (mut at, mut hops) = (*task, 0);
        let ends_in_one_that_stands = loop {
            match successor(at, &kept) {
                Some(next) if next.id == task.id || hops >= tasks.len() => break false,
                Some(next) => {
                    at = next;
                    hops += 1;
                }
                None => break hops > 0,
            }
        };
        if ends_in_one_that_stands {
            replaced.insert(task.id.clone());
        }
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_tasks::book::Book;
    use crate::assistant_tasks::fixtures::{draft, empty_book};
    use crate::assistant_tasks::limits::Limits;
    use crate::assistants::id::{AssistantId, ProjectId};
    use std::path::Path;

    /// The preview that the press `press` wrote down.
    fn written(book: &mut Book, press: &str) -> OperationId {
        book.propose(draft(press), &Limits::default(), 5).unwrap().id
    }

    /// `old` taken back and `fresh` standing in its place, as the window does it when a person changes a preview.
    fn made_again(book: &mut Book, old: &OperationId, fresh: &OperationId) {
        book.withdraw(old, 6).unwrap();
        book.link_preview(old, fresh).unwrap();
    }

    /// Two previews, the first taken back and made again as the second.
    fn edited_once() -> (Book, OperationId, OperationId) {
        let mut book = empty_book();
        let (first, second) = (written(&mut book, "press-1"), written(&mut book, "press-2"));
        made_again(&mut book, &first, &second);
        (book, first, second)
    }

    fn only(id: &OperationId) -> HashSet<OperationId> {
        HashSet::from([id.clone()])
    }

    #[test]
    fn a_preview_that_was_taken_back_and_made_again_is_no_task_of_its_own() {
        let (book, first, second) = edited_once();
        assert_eq!(superseded(book.all()), only(&first), "the one that was replaced is left out, and the one that stands is not");
        let kept = book.get(&first).unwrap();
        assert_eq!((kept.phase, kept.outcome, kept.replaced_by.clone()), (Phase::Ended, Some(Outcome::Withdrawn), Some(second)), "the file still says what became of it");
        assert_eq!(book.all().len(), 2, "and nothing is taken out of the file");
    }

    #[test]
    fn what_stands_in_the_place_of_a_preview_is_a_task_however_it_ends() {
        let (mut book, first, second) = edited_once();
        book.withdraw(&second, 7).unwrap();
        assert_eq!(superseded(book.all()), only(&first), "a person said no to what stands: it is a task that was taken back, and says so");
    }

    #[test]
    fn a_preview_made_again_more_than_once_leaves_only_the_last_one() {
        let (mut book, first, second) = edited_once();
        let third = written(&mut book, "press-3");
        made_again(&mut book, &second, &third);
        assert_eq!(superseded(book.all()), HashSet::from([first, second]), "each preview that was replaced is left out, and the one that stands is not");
    }

    #[test]
    fn a_task_that_was_taken_back_with_nothing_made_in_its_place_is_a_task() {
        let mut book = empty_book();
        let (alone, _later) = (written(&mut book, "press-1"), written(&mut book, "press-2"));
        book.withdraw(&alone, 6).unwrap();
        assert!(superseded(book.all()).is_empty(), "a person said no and made nothing in its place: another task of the same words is not a replacement");
    }

    #[test]
    fn a_replacement_that_is_no_longer_in_the_file_hides_nothing() {
        let (book, _first, second) = edited_once();
        let without: Vec<Operation> = book.all().iter().filter(|task| task.id != second).cloned().collect();
        assert!(superseded(&without).is_empty(), "the file proves nothing about what replaced it, so it is shown as what it is");
    }

    #[test]
    fn only_a_task_that_was_taken_back_can_have_been_replaced() {
        let (book, _first, _second) = edited_once();
        let mut tasks: Vec<Operation> = book.all().to_vec();
        for phase in Phase::ALL {
            let ways: Vec<Option<Outcome>> = if phase == Phase::Ended {
                vec![Some(Outcome::Done), Some(Outcome::Blocked), Some(Outcome::Failed), Some(Outcome::Stopped), Some(Outcome::Dropped)]
            } else {
                vec![None]
            };
            for outcome in ways {
                tasks[0].phase = phase;
                tasks[0].outcome = outcome;
                assert!(superseded(&tasks).is_empty(), "{phase:?} {outcome:?} is something else than a preview that was taken back");
            }
        }
    }

    #[test]
    fn what_stands_in_the_place_of_a_task_was_made_for_the_same_assistant_conversation_project_computer_and_account() {
        let (book, _first, _second) = edited_once();
        let believed = |change: &dyn Fn(&mut Operation)| {
            let mut tasks: Vec<Operation> = book.all().to_vec();
            change(&mut tasks[1]);
            !superseded(&tasks).is_empty()
        };
        assert!(believed(&|_| {}), "as the book wrote it, it is believed");
        assert!(!believed(&|task| task.owner = AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap()), "the task of another assistant does not stand in its place");
        assert!(!believed(&|task| task.caller.thread = "another-conversation".into()), "nor does one that another conversation handed out");
        assert!(!believed(&|task| task.project = ProjectId::of("", Path::new("/elsewhere"))), "nor a task of another Project");
        assert!(!believed(&|task| task.host = "laptop".into()), "nor one of another Computer");
        assert!(!believed(&|task| task.account = "private".into()), "nor one of another account");
    }

    #[test]
    fn a_replacement_that_a_list_may_not_show_takes_nothing_out_of_it() {
        let (book, first, second) = edited_once();
        assert_eq!(superseded(book.all().iter()), only(&first), "among every task of the file the earlier preview is left out");
        let shown = book.all().iter().filter(|task| task.id != second);
        assert!(superseded(shown).is_empty(), "among the tasks that a list may show the one that stands in its place is not, so the earlier preview is the task that there is");
    }

    #[test]
    fn replacements_that_come_back_to_where_they_began_leave_every_task_shown() {
        let (book, first, _second) = edited_once();
        let mut tasks: Vec<Operation> = book.all().to_vec();
        tasks[1].phase = Phase::Ended;
        tasks[1].outcome = Some(Outcome::Withdrawn);
        tasks[1].replaced_by = Some(first);
        assert!(superseded(&tasks).is_empty(), "a file that says each was replaced by the other cannot be believed");
    }

    #[test]
    fn a_task_that_says_it_replaced_itself_is_not_left_out() {
        let (book, first, _second) = edited_once();
        let mut tasks: Vec<Operation> = book.all().to_vec();
        tasks[0].replaced_by = Some(first);
        assert!(superseded(&tasks).is_empty());
    }
}
