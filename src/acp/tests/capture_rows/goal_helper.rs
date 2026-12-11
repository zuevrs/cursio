//! What the Thread shows of the calls of Grok's goal helper (`/queue`, `/goal`), which works in a session of its own and puts its questions about a command or an edit to the person from there
//! (`grok-1206-run-search-edit-read`: the Thread is `S3`, the helper `S4`). The Thread shows the question, and so makes a row of the call; what the helper then says of that call is what ends the row.

use super::*;

fn live() -> Rig {
    let mut rig = Rig::new(VendorId::Grok, None);
    rig.run(&steps_of(&read("grok-1206-run-search-edit-read")));
    rig
}

#[test]
fn the_command_and_the_edit_that_the_goal_helper_asked_about_end_when_the_agent_ends_them() {
    let rig = live();
    let rows = rows_of(&rig.log);
    for id in ["T1", "T4"] {
        let row = row_for(&rows, id).unwrap_or_else(|| panic!("the Thread has no row for {id}"));
        assert!(matches!(row.state, chat::ToolState::Done), "{id} stays at work after the agent said it was done: {}", sheet(row));
        assert!(row.parent.is_none(), "{id} is a row of the Thread, under no card of a helper: {}", sheet(row));
    }
    let command = row_for(&rows, "T1").unwrap();
    assert!(!command.details.is_empty() || !command.whole.is_empty(), "what the command printed is in its row: {}", sheet(command));
    let edit = row_for(&rows, "T4").unwrap();
    assert!(has_file(edit), "the change of the edit is in its row: {}", sheet(edit));
}

#[test]
fn a_call_of_the_goal_helper_that_nobody_asked_about_is_left_out() {
    // `T6` is the helper's own list of steps: it asked nothing of the person, and the Thread has no row of it (the helper's plan is not the Thread's).
    let rig = live();
    assert!(row_for(&rows_of(&rig.log), "T6").is_none());
}

#[test]
fn what_the_helper_says_of_a_call_the_thread_does_not_hold_changes_no_row_of_the_thread() {
    // The helper's token count and its turn are its own: the Thread's rows are the ones of its own calls (`T2`, `T3`, `T5`, `T7`) and the two the helper asked about, and no row is made of any other.
    let rig = live();
    let mut ids: Vec<String> = rows_of(&rig.log).iter().map(|row| row.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, ["T1", "T2", "T3", "T4", "T5", "T7"]);
}
