//! A message that the person steers into a turn that goes on is a part of that turn and does not begin another (b5053): a turn is what lies between two footers (`chat::run_of`). The count of
//! the background tasks that the end of a turn tells (`cursor::finished_children`), the pairing of a permission with the call that it governs (`govern::PermissionPairs`) and the room of the copy
//! line of an answer (`list_slots::row_after_answer`, which asks whether the end of the turn has a line) were cut at the steered message, as at the opening of a turn: the tasks before the message
//! were not counted, a permission that was asked after it lost its call, and the end of a turn that had a task to tell was taken for an end with no height.

use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 7 }
}

fn call(id: &str, title: &str, kind: &str, agent: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Done,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: agent.map(str::to_string),
        args: None,
        purpose: None,
    })
}

/// A background task of the turn that ended well.
fn child(id: &str) -> Item {
    call(id, &format!("Task {id}"), chat_tools::SUBAGENT, Some("explore"))
}

fn allowed(title: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id: 1,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape: Default::default(),
        answer: Some(chat::Answer { label: Some("Allowed".into()), ok: true }),
    }))
}

fn overs(items: &[Item]) -> Vec<bool> {
    slots(items, &[]).iter().map(|slot| slot.over).collect()
}

#[test]
fn the_tasks_that_ended_before_a_steered_message_are_told_at_the_end_of_the_turn() {
    // 0 the question, 1 a task that ended well, 2 a message steered into the turn, 3 a second task, 4 the end of the one turn.
    let items = vec![user("go"), child("a"), user("and the tests too"), child("b"), footer()];
    assert_eq!(cursor::finished_children(&items, 0, 4), 2, "both tasks are of the turn that the footer ends: the message steered into it is no new turn");
    // Two turns are two: the tasks of an earlier one are not this one's, and a steered message in the second leaves it whole.
    let two = vec![user("go"), child("a"), footer(), user("then"), child("b"), user("steered"), child("c"), footer()];
    assert_eq!(cursor::finished_children(&two, 0, 2), 1, "the first turn has its task");
    assert_eq!(cursor::finished_children(&two, 0, 7), 2, "the second turn has the two that stand on each side of the steered message, and not the first turn's");
    // What was told again from a session has no footers: the replay ends a turn where it ends, and what is told after it is a turn of its own.
    let told = vec![user("go"), child("a"), user("again"), child("b"), child("c"), footer()];
    assert_eq!(cursor::finished_children(&told, 4, 5), 1, "the four rows told again are turns that are over, and the one task after them is the turn that the footer ends");
    assert_eq!(cursor::finished_children(&told, 0, 5), 3, "told live, the same rows are one turn with a message steered into it");
}

#[test]
fn a_permission_that_is_asked_after_a_steered_message_is_paired_with_the_call_before_it() {
    // 0 the question, 1 the call, 2 a message steered into the turn, 3 the permission that was asked for the call, 4 the answer, 5 the end.
    let items = vec![user("go"), call("1", "Edit a.rs", "edit", None), user("and the tests too"), allowed("Edit a.rs"), said("Done."), footer()];
    let pairs = govern::PermissionPairs::of_told(&items, 0);
    assert_eq!(pairs.tool_for_ask(3), Some(1), "the permission governs the call of its own turn, whichever side of the steered message it stands");
    assert_eq!(pairs.ask_for_tool(1), Some(3));
    assert_eq!(slots(&items, &[])[3].shown, Shown::Hidden, "an allowed permission that is paired with its call has no row of its own");
    // A conversation that was told again from a session has no footers, and the same two rows are two turns there: a message begins one.
    let told = govern::PermissionPairs::of_told(&items, items.len());
    assert_eq!(told.tool_for_ask(3), None, "in a replay a message of the person begins a turn, and a permission has the calls of its own");
}

#[test]
fn a_permission_of_the_next_turn_is_not_paired_with_a_call_of_the_turn_before_it() {
    // The end of a turn is where the pairing stops: the footer, and not a message of the person.
    let items = vec![user("go"), call("1", "Edit a.rs", "edit", None), footer(), user("again"), allowed("Edit a.rs"), said("Done."), footer()];
    let pairs = govern::PermissionPairs::of_told(&items, 0);
    assert_eq!(pairs.tool_for_ask(4), None, "a call of an earlier turn is not the one that a permission of this turn governs");
    assert_ne!(slots(&items, &[])[4].shown, Shown::Hidden, "so the permission keeps its row");
}

#[test]
fn the_end_of_a_turn_that_has_tasks_to_tell_keeps_the_room_of_the_answer_above_it_whichever_side_of_a_steered_message_they_ended_on() {
    // The task ended after the steered message: the end of the turn tells it, so the end is a line and the answer above it keeps its room.
    // 0 the question, 1 a read, 2 the steered message, 3 the task, 4 the answer, 5 the end, 6 the next question, 7 its answer, 8 its end.
    let after = vec![user("go"), call("0", "Read a.rs", "read", None), user("steer"), child("a"), said("one"), footer(), user("next"), said("two"), footer()];
    assert!(!overs(&after)[4], "the end of the turn has a line to tell the task: the answer does not hang its copy line over the next row");
    // The task ended BEFORE the steered message: the same turn, the same line, and the same room.
    // 0 the question, 1 the task, 2 the steered message, 3 the answer, 4 the end, 5 the next question, 6 its answer, 7 its end.
    let before = vec![user("go"), child("a"), user("steer"), said("one"), footer(), user("next"), said("two"), footer()];
    assert!(!overs(&before)[3], "the task that ended before the steered message is told at the end of the turn, which is a line and not an end of no height");
    // A turn that had no task has an end of no height, and the answer hangs its copy line over the row that follows it.
    let none = vec![user("go"), user("steer"), said("one"), footer(), user("next"), said("two"), footer()];
    assert!(overs(&none)[2], "an end with nothing to tell has no room of its own, and the next row stands under the answer's line");
}

#[test]
fn the_find_lights_the_rows_that_are_drawn_and_not_a_permission_that_the_rows_hide_after_a_steered_message() {
    // 0 the question, 1 the call, 2 a message steered into the turn, 3 the permission that was asked for the call, 4 the answer, 5 the end.
    let items = vec![user("go"), call("1", "Edit a.rs", "edit", None), user("and the tests too"), allowed("Edit a.rs"), said("Done."), footer()];
    assert_eq!(slots(&items, &[])[3].shown, Shown::Hidden, "the rows draw no line for the permission: it is paired with its call");
    assert_eq!(crate::chat_ui::find::matches(&items, "edit a.rs"), vec![1], "so the find has the call and not a place that nothing is drawn at");
    // A Thread that was told again from a session is cut at its messages, as its rows are (`Find::told_again`): the permission has its own line there, and the find lights it.
    let mut told = crate::chat_ui::find::Find::default();
    told.told_again(items.len(), &items);
    told.ask(&items, "edit a.rs");
    assert!(told.hit(1).is_some() && told.hit(3).is_some(), "told again, the permission is a row of its own and is found");
}
