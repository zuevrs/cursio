//! What a background task's frames say and what the Thread makes of them where they say little (`asyncTasks`): the file that holds what a task prints is kept for the tray's `Log`, a task that the
//! agent gave no name is left with none (it is no subagent, and the tray says it has no name), and a frame with no id of the agent's own has nothing to stop it by. The frames are the shapes of the
//! pinned bridges (`async_tasks.rs`). No agent runs.

use super::async_tasks::{begin, claude_spawn, quiet_thread};
use super::*;
use crate::acp::plan::Subagent;

/// The row of the roster with this id, in the last roster that the window was told.
fn row(told: &[chat::Event], id: &str) -> Option<Subagent> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => items.iter().find(|sub| sub.id == id).cloned(),
        _ => None,
    })
}

#[test]
fn the_file_that_a_task_says_keeps_its_output_is_kept_on_its_row_and_the_words_of_progress_leave_it_alone() {
    let mut talk = quiet_thread();
    begin(&mut talk, "build it");
    talk.update(claude_spawn("bx1", "toolu_9", "Run the build"));
    assert_eq!(row(&talk.heard(), "bx1").unwrap().output_file.as_deref(), Some("/tmp/claude/tasks/bx1.output"));
    talk.update(json!({"sessionUpdate": "async_task_progress", "asyncTaskId": "bx1", "description": "Run the build (3 of 5)"}));
    let progressed = row(&talk.heard(), "bx1").unwrap();
    assert_eq!((progressed.output_file.as_deref(), progressed.description.as_str()), (Some("/tmp/claude/tasks/bx1.output"), "Run the build (3 of 5)"));
    // A frame that names no file, or a blank one, is a row with no log.
    for (id, said) in [("w1", None), ("w2", Some(json!("   ")))] {
        let mut frame = json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": id, "name": "Review", "taskType": "workflow", "canStop": false});
        if let Some(said) = said {
            frame["outputFilePath"] = said;
        }
        talk.update(frame);
        assert_eq!(row(&talk.heard(), id).unwrap().output_file, None, "{id}");
    }
}

#[test]
fn a_task_with_no_name_in_its_frames_has_none_and_what_the_agent_says_of_it_later_names_it() {
    let mut talk = quiet_thread();
    begin(&mut talk, "watch it");
    talk.update(json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": "m1", "taskType": "monitor", "canStop": false}));
    let spawned = row(&talk.heard(), "m1").unwrap();
    assert_eq!((spawned.description.as_str(), spawned.task.as_str(), spawned.task_type.as_deref()), ("", "", Some("monitor")), "nothing was said of a name: {spawned:?}");
    // A state with no words of its own is no name either.
    talk.update(json!({"sessionUpdate": "async_task_state_update", "asyncTaskId": "m1", "state": "running"}));
    assert!(row(&talk.heard(), "m1").is_none_or(|row| row.description.is_empty()), "a state with no words changes nothing, or at the most tells the row again with no name");
    // What the agent says next names it.
    talk.update(json!({"sessionUpdate": "async_task_progress", "asyncTaskId": "m1", "description": "Watching the deploy"}));
    assert_eq!(row(&talk.heard(), "m1").unwrap().description, "Watching the deploy");
    // A helper that is no task keeps the word it always had for one that was not named.
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentId": "h1"}));
    assert_eq!(row(&talk.heard(), "h1").unwrap().description, "Subagent");
}

#[test]
fn a_task_that_came_with_no_id_of_the_agents_own_has_no_stop_to_press_whatever_its_frame_says() {
    let mut talk = quiet_thread();
    begin(&mut talk, "build it");
    talk.update(json!({"sessionUpdate": "async_task_spawned", "name": "Run the build", "taskType": "shell", "canStop": true}));
    let told = talk.heard();
    let nameless_id = row(&told, "subagent").expect("it is a row, named by what the window had to call it");
    assert!(!nameless_id.can_stop, "a press would name a task that the agent never heard of: {nameless_id:?}");
    talk.update(claude_spawn("bx1", "toolu_9", "Run the build"));
    assert!(row(&talk.heard(), "bx1").unwrap().can_stop, "a task with an id of its own keeps its Stop");
}
