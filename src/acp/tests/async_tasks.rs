//! What a Thread does with the async tasks that the Claude Code and Codex bridges report once the card names `asyncTasks` (b2482): a background shell, a workflow, a
//! turn that the agent runs by itself. A task is a row of the roster that goes on when its turn is over, it takes no second card in the Thread, a word of one that
//! was never spawned or a late word of progress makes no row and brings none back, and the agent is not let go of while a task runs. The frames are the shapes that
//! the pinned bridges send (the source of the claude-agent-acp bridge 0.102.0, its `async-tasks.js`: the spawn, the progress that carries only what changed, the
//! state; the Codex bridge sends the spawn and the state of a background command in the same words). No agent runs.

use super::*;
use crate::acp::plan::AgentStatus;

/// A Claude Code Thread: its card says that it comes back from its session (the card that names `asyncTasks`).
fn claude() -> Options {
    Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() }
}

/// A Thread with one turn behind it and nothing at work.
pub(super) fn quiet_thread() -> Talk {
    let mut talk = Talk::new(claude());
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    begin(&mut talk, "hi");
    end(&mut talk);
    talk.heard();
    talk
}

pub(super) fn begin(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

pub(super) fn end(talk: &mut Talk) {
    let id = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.update(said("done"));
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

/// A command of Claude Code that was put in the background: the task has an id of its own, and the Bash call that began it is `call`.
pub(super) fn claude_spawn(task: &str, call: &str, description: &str) -> Value {
    json!({
        "sessionUpdate": "async_task_spawned", "asyncTaskId": task, "name": description, "taskType": "shell", "description": description,
        "showInTranscript": true, "canStop": true, "outputFilePath": format!("/tmp/claude/tasks/{task}.output"), "toolCallId": call,
    })
}

/// A command of Codex that keeps running after its call: the task's id is the id of the command's item, which is the call's id, and its card holds the output.
fn codex_spawn(command: &str, title: &str) -> Value {
    json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": command, "name": title, "taskType": "shell", "showInTranscript": false, "canStop": true, "toolCallId": command})
}

fn progress(task: &str, fields: Value) -> Value {
    let mut update = json!({"sessionUpdate": "async_task_progress", "asyncTaskId": task});
    update.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    update
}

pub(super) fn state(task: &str, state: &str, summary: Option<&str>) -> Value {
    let mut update = json!({"sessionUpdate": "async_task_state_update", "asyncTaskId": task, "state": state});
    if let Some(summary) = summary {
        update["summary"] = json!(summary);
    }
    update
}

/// The last roster that the window was told: each row's id, state and whether it runs apart from its turn.
fn roster(told: &[chat::Event]) -> Vec<(String, AgentStatus, bool)> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Subagents { items } => Some(items.iter().map(|sub| (sub.id.clone(), sub.status, sub.detached)).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The cards that began in the Thread, by id and kind.
fn cards(told: &[chat::Event]) -> Vec<(String, String)> {
    told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, kind, .. } = event { Some((id.clone(), kind.clone())) } else { None }).collect()
}

fn ended_cards(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::ToolEnded { id, .. } = event { Some(id.clone()) } else { None }).collect()
}

fn asks_to_sleep(talk: &mut Talk) -> bool {
    let before = talk.sleeps;
    talk.says(chat::Input::Sleep);
    talk.sleeps > before
}

#[test]
fn a_command_in_the_background_is_a_row_that_goes_on_with_the_turn_over_and_the_agent_is_not_let_go_of_until_it_ends() {
    let mut talk = quiet_thread();
    let mut told = Vec::new();
    begin(&mut talk, "serve it");
    // The command's own call ends at once (it was put in the background), and the bridge says that a task runs: Codex's way, where the task is the call.
    talk.update(call("c1", "Run the server", "execute", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
    talk.update(codex_spawn("c1", "Run the server"));
    end(&mut talk);
    told.extend(talk.heard());
    assert_eq!(cards(&told), [("c1".to_string(), "execute".to_string())], "the command's card is the one card of it: the task takes none of its own: {told:?}");
    assert_eq!(roster(&told), [("c1".to_string(), AgentStatus::Running, true)], "{told:?}");
    // The window's own log, with the turn's end: a row that is told to run apart from its turn is not stopped with it.
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::Footer { .. })), "the turn is over in the log");
    assert_eq!(log.subagents.iter().map(|sub| (sub.id.as_str(), sub.status)).collect::<Vec<_>>(), [("c1", AgentStatus::Running)], "the task runs on");
    assert!(!asks_to_sleep(&mut talk), "a task runs: letting the agent go would end it");
    // Its end: the row says how it went, and nothing is drawn or ended in the Thread for it.
    talk.heard();
    talk.update(state("c1", "completed", None));
    let told = talk.heard();
    assert_eq!(roster(&told), [("c1".to_string(), AgentStatus::Completed, true)], "{told:?}");
    assert!(cards(&told).is_empty() && ended_cards(&told).is_empty(), "the end of a task draws nothing in the Thread: {told:?}");
    assert!(asks_to_sleep(&mut talk), "nothing runs now: the agent may go");
}

#[test]
fn a_task_of_claude_code_is_a_row_with_the_call_that_began_it_and_what_it_says_of_itself_changes_the_row_and_the_agent_sleeps_when_it_ends() {
    let mut talk = quiet_thread();
    begin(&mut talk, "build it");
    talk.update(claude_spawn("bx1", "toolu_9", "Run the build"));
    let told = talk.heard();
    assert!(cards(&told).is_empty(), "a task that the bridge says may be shown is still no second card next to the Bash call's own: {told:?}");
    assert_eq!(roster(&told), [("bx1".to_string(), AgentStatus::Running, true)], "{told:?}");
    let row = told.iter().rev().find_map(|event| if let chat::Event::Subagents { items } = event { items.first().cloned() } else { None }).unwrap();
    assert_eq!((row.description.as_str(), row.parent_call.as_deref()), ("Run the build", Some("toolu_9")));
    // Progress carries only what changed: it says more of the row and never what state it is in.
    talk.update(progress("bx1", json!({"description": "Run the build (3 of 5)", "summary": "compiling", "lastToolName": "Bash"})));
    let told = talk.heard();
    assert_eq!(roster(&told), [("bx1".to_string(), AgentStatus::Running, true)], "{told:?}");
    let row = told.iter().rev().find_map(|event| if let chat::Event::Subagents { items } = event { items.first().cloned() } else { None }).unwrap();
    assert_eq!(row.description, "Run the build (3 of 5)");
    end(&mut talk);
    assert!(!asks_to_sleep(&mut talk), "the task runs after the turn");
    // The bridge stopped it by the list of the SDK's tasks, and a later terminal word corrects that to how it really ended.
    talk.update(state("bx1", "stopped", None));
    assert_eq!(roster(&talk.heard()), [("bx1".to_string(), AgentStatus::Aborted, true)]);
    talk.update(state("bx1", "failed", Some("exit code 2")));
    assert_eq!(roster(&talk.heard()), [("bx1".to_string(), AgentStatus::Failed, true)]);
    assert!(asks_to_sleep(&mut talk));
}

#[test]
fn a_word_of_a_task_that_was_never_spawned_makes_no_row_and_keeps_nobody_awake() {
    let mut talk = quiet_thread();
    talk.update(progress("ghost", json!({"description": "somewhere else", "summary": "x"})));
    talk.update(state("ghost", "running", None));
    talk.update(state("ghost", "completed", None));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "{told:?}");
    assert!(cards(&told).is_empty() && ended_cards(&told).is_empty(), "{told:?}");
    assert!(asks_to_sleep(&mut talk), "nothing runs");
}

#[test]
fn a_late_word_of_progress_or_of_running_does_not_bring_back_a_task_that_ended() {
    let mut talk = quiet_thread();
    begin(&mut talk, "run it");
    talk.update(claude_spawn("bx2", "toolu_3", "Run the tests"));
    talk.update(state("bx2", "completed", Some("12 passed")));
    talk.heard();
    // A bridge that routes the updates of a task to the session that owns it says them after the task ended, and a word of progress comes out of its order.
    talk.update(progress("bx2", json!({"summary": "still going", "outputFilePath": "/tmp/claude/tasks/bx2.output"})));
    talk.update(state("bx2", "running", None));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "the row is as it was: {told:?}");
    end(&mut talk);
    talk.heard();
    assert!(asks_to_sleep(&mut talk), "the task that ended is not at work");
}

#[test]
fn the_tasks_of_a_thread_are_kept_apart_by_their_ids_and_each_ends_by_its_own_word() {
    let mut talk = quiet_thread();
    begin(&mut talk, "two things");
    talk.update(claude_spawn("bx3", "toolu_a", "Run the server"));
    talk.update(claude_spawn("bx4", "toolu_b", "Run the watcher"));
    talk.update(state("bx3", "completed", None));
    let told = talk.heard();
    assert_eq!(
        roster(&told),
        [("bx3".to_string(), AgentStatus::Completed, true), ("bx4".to_string(), AgentStatus::Running, true)],
        "{told:?}"
    );
    end(&mut talk);
    assert!(!asks_to_sleep(&mut talk), "one of the two still runs");
    talk.update(state("bx4", "completed", None));
    assert!(asks_to_sleep(&mut talk));
}
