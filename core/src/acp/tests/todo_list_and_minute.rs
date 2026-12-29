//! Two small readers of what omp says of its work (b3027). The list of to-dos that an update carries shows the tasks that have words when one has none, as the strict reader of the same list does
//! (`plan::todos_of`: a task with nothing written in it is no task), and not nothing at all. And the time that a subagent has taken never says a unit past its own range: seconds that round up
//! to sixty are the minute.

use crate::acp::dialect;
use crate::acp::plan::{AgentStatus, Glance, Subagent};
use serde_json::{Value, json};

/// The words of the tasks of the first phase that an update says, in their order.
fn tasks_of(update: &Value) -> Option<Vec<String>> {
    let phases = dialect::todo_phases_of(update, "")?;
    Some(phases.iter().flat_map(|phase| phase.tasks.iter().map(|task| task.content.clone())).collect())
}

#[test]
fn a_to_do_with_no_words_is_left_out_of_the_list_and_the_others_are_shown() {
    // `step` is the word that `plan::todos_of` does not read, so the list goes to the reader that takes any of the words a task may have.
    let update = json!({"sessionUpdate": "todo_state", "todos": [
        {"step": "Write the test", "status": "completed"},
        {"status": "pending"},
        {"step": "   ", "status": "pending"},
        {"step": "Mend it", "status": "in_progress"},
    ]});
    assert_eq!(tasks_of(&update), Some(vec!["Write the test".to_string(), "Mend it".to_string()]), "the tasks that have words are shown");
}

#[test]
fn a_list_in_which_no_task_has_words_is_no_list() {
    let update = json!({"sessionUpdate": "todo_state", "todos": [{"status": "pending"}, {"step": " "}]});
    assert_eq!(tasks_of(&update), None);
    // The same of a list that was cleared is a list: nothing in it.
    assert_eq!(tasks_of(&json!({"sessionUpdate": "todo_state", "todos": []})), Some(Vec::new()));
}

/// What the card of a subagent says of the time it has taken: the progress record carries the milliseconds.
fn took(millis: u64) -> String {
    let subagent = Subagent { status: AgentStatus::Running, glance: Some(Glance { millis, ..Glance::default() }), ..Subagent::default() };
    dialect::subagent_args_of(&subagent).expect("a subagent that has taken time says so")
}

#[test]
fn seconds_that_round_up_to_sixty_are_the_minute_and_the_time_below_the_edge_is_not() {
    let minute = took(60_000);
    for millis in [59_950, 59_960, 59_999] {
        let said = took(millis);
        assert_eq!(said, minute, "{millis} ms rounds to a minute, and is not said as {said:?}");
        assert!(!said.contains("60s"), "{said:?} is a unit past its range");
    }
    assert_ne!(took(59_949), minute, "a time that does not round to sixty seconds is not a minute");
    assert_ne!(took(59_000), minute);
}
