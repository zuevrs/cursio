//! How the row of a command that Grok put in the background ends, by what its notice of the end says of the task (`_x.ai/task_completed`): a command that left with an error or that a signal ended failed, one that was
//! killed on purpose is stopped, and an end that says none of it completed, as every end did before. The notice of the start has the shape of Grok's own recorded wire; the notice of the end has the shape that another
//! client's recording shows (`exit_code: 0`), and `exit_code`, `signal` and `explicitly_killed` are the names that the installed program 1.0.106 has for a task in its strings. An end that failed was not seen on a
//! wire, so a real run of one is owed. No agent runs.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::acp::plan::AgentStatus;
use crate::vendors::VendorId;

const TASK: &str = "3c1a5e92-7d0b-4c43-9a55-0e8f6d1b2c77";
const BUILD: &str = "npm run build";

/// What the window was told since it last looked, applied to the log that a window keeps.
fn told_to(log: &mut chat::ChatLog, talk: &mut Talk) {
    for event in talk.heard() {
        log.apply(event);
    }
}

/// The rows of the roster in the window's log: the id of each and how it stands.
fn rows(log: &chat::ChatLog) -> Vec<(String, AgentStatus)> {
    log.subagents.iter().map(|sub| (sub.id.clone(), sub.status)).collect()
}

/// A Thread of Grok that is up in its session with the person's first message sent, and the log of the window that watches it.
fn begun() -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "build it in the background");
    let mut log = chat::ChatLog::default();
    told_to(&mut log, &mut talk);
    (talk, log)
}

/// Grok's notice that a command went to the background, as its own recorded wire words it.
fn backgrounded() -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/task_backgrounded", "params": {"sessionId": "s1", "update": {
        "sessionUpdate": "task_backgrounded", "tool_call_id": "call_grok_1", "task_id": TASK, "command": BUILD, "cwd": "/work/project",
        "output_file": "/tmp/grok/3c1a5e92.output", "description": "Build in the background", "background_reason": "requested",
    }}})
}

/// Its notice that the command ended, with `fields` added to the snapshot of the task.
fn ended(fields: Value) -> Value {
    let mut task = json!({"task_id": TASK, "command": BUILD, "completed": true, "kind": "bash", "is_backgrounded": true});
    task.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
    json!({"jsonrpc": "2.0", "method": "_x.ai/task_completed", "params": {"sessionId": "s1", "update": {
        "sessionUpdate": "task_completed", "task_snapshot": task, "will_wake": false,
    }}})
}

/// How the row of the command stands once the notice `end` was told after the start.
fn how_it_ended(end: Value) -> AgentStatus {
    let (mut talk, mut log) = begun();
    talk.hears(backgrounded());
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Running)]);
    talk.hears(end);
    told_to(&mut log, &mut talk);
    assert_eq!(log.subagents.len(), 1, "the one command is the one row: {:?}", rows(&log));
    log.subagents[0].status
}

#[test]
fn a_command_that_left_with_an_error_or_that_a_signal_ended_is_a_failed_row_and_one_that_left_with_0_completed() {
    for (fields, want) in [
        (json!({"exit_code": 0}), AgentStatus::Completed),
        (json!({"exit_code": 0, "signal": null, "explicitly_killed": false}), AgentStatus::Completed),
        (json!({"exit_code": 0, "signal": 0}), AgentStatus::Completed),
        (json!({"exit_code": 1}), AgentStatus::Failed),
        (json!({"exit_code": 127}), AgentStatus::Failed),
        (json!({"exit_code": -1}), AgentStatus::Failed),
        (json!({"exit_code": null, "signal": "SIGSEGV"}), AgentStatus::Failed),
        (json!({"exit_code": 139, "signal": 11}), AgentStatus::Failed),
    ] {
        assert_eq!(how_it_ended(ended(fields.clone())), want, "{fields}");
    }
}

#[test]
fn a_command_that_was_killed_on_purpose_is_a_stopped_row_whatever_code_it_left_with() {
    for fields in [
        json!({"explicitly_killed": true}),
        json!({"explicitly_killed": true, "exit_code": 143, "signal": "SIGTERM"}),
        json!({"explicitly_killed": true, "exit_code": 0}),
    ] {
        assert_eq!(how_it_ended(ended(fields.clone())), AgentStatus::Aborted, "{fields}");
    }
}

#[test]
fn an_end_that_says_nothing_of_how_it_ended_completed_as_every_end_did_before_and_the_words_may_stand_apart_from_the_snapshot() {
    let bare = json!({"jsonrpc": "2.0", "method": "_x.ai/task_completed", "params": {"sessionId": "s1", "update": {"sessionUpdate": "task_completed", "task_id": TASK}}});
    assert_eq!(how_it_ended(bare), AgentStatus::Completed);
    assert_eq!(how_it_ended(ended(json!({}))), AgentStatus::Completed);
    // The same words on the update itself, where the notice has no snapshot of the task.
    let flat = |fields: Value| {
        let mut update = json!({"sessionUpdate": "task_completed", "task_id": TASK});
        update.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        json!({"jsonrpc": "2.0", "method": "_x.ai/task_completed", "params": {"sessionId": "s1", "update": update}})
    };
    assert_eq!(how_it_ended(flat(json!({"exit_code": 2}))), AgentStatus::Failed);
    assert_eq!(how_it_ended(flat(json!({"explicitly_killed": true}))), AgentStatus::Aborted);
}

#[test]
fn a_row_that_is_over_stays_as_its_end_said_when_the_notices_come_again() {
    let (mut talk, mut log) = begun();
    talk.hears(backgrounded());
    talk.hears(ended(json!({"exit_code": 2})));
    talk.hears(ended(json!({"exit_code": 0})));
    talk.hears(backgrounded());
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Failed)], "a second word of the end, or of the start, does not change how it ended");
}
