//! What a list of to-dos says of a phase and of a task that waits (b4846): the head of a phase says how many of its tasks are over once, at the right, and not in its name too,
//! and the badge of a blocked task is drawn where the chip and the ring of the head count it, for the status `Blocked` and not for any task that carries the words of what it
//! once waited for.

use super::*;
use crate::acp::plan::TodoStatus;

#[test]
fn the_head_of_a_phase_says_how_many_of_its_tasks_are_over_once() {
    let (name, count) = rich::phase_head_words("Build", 2, 5);
    assert_eq!(count, "2/5");
    assert_eq!(name, "Build", "the name does not carry the count that stands beside it");
    // A name that has a number in it is its own, and a phase with nothing over says 0 of its tasks.
    let (name, count) = rich::phase_head_words("Step 2/3 of the plan", 0, 3);
    assert_eq!((name.as_str(), count.as_str()), ("Step 2/3 of the plan", "0/3"));
}

#[test]
fn a_task_draws_the_blocked_badge_for_the_status_blocked_and_for_no_other() {
    assert_eq!(rich::blocker_words(TodoStatus::Blocked, None).as_deref(), Some("blocked"));
    assert_eq!(rich::blocker_words(TodoStatus::Blocked, Some("  ")).as_deref(), Some("blocked"), "words of nothing are no reason");
    assert_eq!(rich::blocker_words(TodoStatus::Blocked, Some("the review")).as_deref(), Some("blocked: the review"));
    // The chip and the ring of the head count `Blocked` and nothing else (`plan::tally`), and so does the badge: a task that is done and still carries the words of what
    // it once waited for is not blocked.
    for status in [TodoStatus::Pending, TodoStatus::InProgress, TodoStatus::Completed, TodoStatus::Abandoned] {
        assert_eq!(rich::blocker_words(status, Some("the review")), None, "{status:?} with a reason");
        assert_eq!(rich::blocker_words(status, None), None, "{status:?} with none");
    }
}
