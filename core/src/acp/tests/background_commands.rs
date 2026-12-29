//! A command that an agent put in the background goes on after its call, its turn and a Stop, and nothing in the Thread said so once the call was over (the real runs of 2026-12-06: Droid, Hermes Agent, Grok, Gemini CLI
//! and Devin each still had the process 45 seconds after `session/cancel`). The Thread keeps it as a row of the session's roster, which the tray lists with the command's words and no Stop, and takes it away when the agent
//! says that it ended, when the end that follows a Stop ended it, when the tray lists its program, or when the session ends. The frames are the words that each agent was seen to use for it (typed from the recordings, with
//! the ids and the folders replaced). Grok's notice of the start has the shape of its own recorded wire; its notice of the end has the shape that another client's recording shows (the real run was read while
//! the command still ran). No agent runs.

use super::async_tasks::{begin, end, quiet_thread};
use super::dialect_helpers::{ends_turn, say, thread_of};
use super::*;
use crate::acp::plan::AgentStatus;
use crate::running::Seen;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// The command that each agent was asked to run in the background in the recorded runs.
const SLEEP: &str = "python3 -c \"import time; time.sleep(91)\"";

/// The name that Grok gave the task in its notices (a UUID: the first eight letters of it are in the title of the call).
const TASK: &str = "65910d0c-8f90-4f13-a96d-be0da60c3a31";

/// What one agent said while it put the command in the background: its lines in the order they came, and the id under which the roster keeps the command (what the agent calls it where it names one, else the id of the call).
struct Wire {
    vendor: VendorId,
    lines: Vec<Value>,
    row: &'static str,
}

fn notice(session: &str, update: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}})
}

/// Droid: the call ends `completed` with `Background process started (PID: N)` and a line `Command: ...`, in `rawOutput` and in the content.
fn droid(session: &str) -> Wire {
    let words = format!(
        "Background process started (PID: 56165)\nCommand: {SLEEP}\nOutput: /tmp/droid/bg-56165.out\nStatus: Running in background\n\nNote: The command is stopped when this droid process exits. Use 'ps' or 'kill' commands to manage."
    );
    Wire {
        vendor: VendorId::Droid,
        lines: vec![
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call", "toolCallId": "call_46de463e9af259c8_0", "title": "Execute", "kind": "execute", "status": "pending",
                    "rawInput": {"command": SLEEP, "summary": "Sleep for 91 seconds in the background", "riskLevel": "low", "fireAndForget": true},
                }),
            ),
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "call_46de463e9af259c8_0", "status": "completed", "rawOutput": words,
                    "content": [{"type": "content", "content": {"type": "text", "text": words}}],
                }),
            ),
        ],
        row: "call_46de463e9af259c8_0",
    }
}

/// Hermes Agent: the call is titled `terminal: COMMAND`, and its result says `Background process started` in a bullet, with the id of the process in another.
fn hermes(session: &str) -> Wire {
    let words = "terminal result\n- **output:** Background process started\n- **session_id:** proc_9bbcd6025461\n- **pid:** 67287\n- **exit_code:** 0\n- **approval:** not needed\n- **hint:** background=true without notify_on_complete=true means this process runs SILENTLY: you will not be told when it exits.";
    Wire {
        vendor: VendorId::Hermes,
        lines: vec![
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call", "toolCallId": "call_hermes_1", "title": format!("terminal: {SLEEP}"), "kind": "execute",
                    "content": [{"type": "content", "content": {"type": "text", "text": format!("$ {SLEEP}")}}],
                }),
            ),
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": "call_hermes_1", "status": "completed",
                    "content": [{"type": "content", "content": {"type": "text", "text": words}}],
                }),
            ),
        ],
        row: "proc_9bbcd6025461",
    }
}

/// Gemini CLI: the title of the call is the command, and its result is `Command moved to background (PID: N)`.
fn gemini(session: &str) -> Wire {
    let call = "run_shell_command-1796664000123-0";
    Wire {
        vendor: VendorId::Gemini,
        lines: vec![
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call", "toolCallId": call, "title": SLEEP, "kind": "execute", "status": "in_progress",
                    "content": [{"type": "content", "content": {"type": "text", "text": format!("{SLEEP} [background]")}}],
                }),
            ),
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed",
                    "content": [{"type": "content", "content": {"type": "text", "text": "Command moved to background (PID: 79292). Output hidden. Press Ctrl+B to view."}}],
                }),
            ),
        ],
        row: call,
    }
}

/// Grok's notice that a command went to the background, as its own recorded wire words it: the update holds the call, the task and the command.
fn grok_backgrounded(session: &str, task: &str, call: &str, command: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/task_backgrounded", "params": {"sessionId": session, "update": {
        "sessionUpdate": "task_backgrounded", "tool_call_id": call, "task_id": task, "command": command, "cwd": "/work/project",
        "output_file": "/tmp/grok/65910d0c.output", "description": "Sleep for 91 seconds in the background", "background_reason": "requested",
    }}})
}

/// Its notice that the command ended, with the snapshot of the task as another client's recording of Grok has it.
fn grok_completed(session: &str, task: &str, command: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "_x.ai/task_completed", "params": {"sessionId": session, "update": {
        "sessionUpdate": "task_completed",
        "task_snapshot": {"task_id": task, "command": command, "exit_code": 0, "completed": true, "kind": "bash", "is_backgrounded": true},
        "will_wake": true,
    }}})
}

/// Grok: the notice, and the call that ends `completed` with a result of the type `BackgroundTaskStarted` and a title that marks the task with its first eight letters.
fn grok(session: &str) -> Wire {
    let call = "call_grok_1";
    Wire {
        vendor: VendorId::Grok,
        lines: vec![
            notice(session, json!({"sessionUpdate": "tool_call", "toolCallId": call, "title": format!("Execute `{SLEEP}`"), "kind": "execute", "status": "pending"})),
            notice(session, json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": "in_progress", "rawInput": {"variant": "Bash", "command": SLEEP}})),
            grok_backgrounded(session, TASK, call, SLEEP),
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "completed", "title": format!("[bg] {SLEEP} (65910d0c)"),
                    "content": [{"type": "content", "content": {"type": "text", "text": format!("Background task {TASK} started")}}],
                    "rawOutput": {"type": "BackgroundTaskStarted", "task_id": TASK, "task_type": "bash", "output_file": "/tmp/grok/65910d0c.output"},
                }),
            ),
        ],
        row: TASK,
    }
}

/// Devin: the call stays `in_progress`, and the `_meta` of a telling of it says the background, the id of the shell and the command.
fn devin(session: &str) -> Wire {
    let call = "toolu_devin_1";
    Wire {
        vendor: VendorId::Devin,
        lines: vec![
            notice(session, json!({"sessionUpdate": "tool_call", "toolCallId": call, "title": "Run command", "kind": "execute", "status": "pending"})),
            notice(
                session,
                json!({
                    "sessionUpdate": "tool_call_update", "toolCallId": call, "status": "in_progress",
                    "_meta": {
                        "cognition.ai/background": true, "cognition.ai/backgroundRequested": true,
                        "cognition.ai/backgroundShellId": "3e6f97", "cognition.ai/backgroundCommand": SLEEP,
                    },
                }),
            ),
        ],
        row: "3e6f97",
    }
}

fn wires(session: &str) -> [Wire; 5] {
    [droid(session), hermes(session), gemini(session), grok(session), devin(session)]
}

/// What the window was told since it last looked, applied to the log that a window keeps.
fn told_to(log: &mut chat::ChatLog, talk: &mut Talk) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    told
}

/// The rows of the roster in the window's log: the id of each and how it stands.
fn rows(log: &chat::ChatLog) -> Vec<(String, AgentStatus)> {
    log.subagents.iter().map(|sub| (sub.id.clone(), sub.status)).collect()
}

/// Whether the window was told a roster with a row in it (a roster with none says that nothing runs, and is no row).
fn rows_told(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Subagents { items } if !items.is_empty()))
}

/// A Thread of `vendor` that is up in its session `s1` with the person's first message sent, and the log of the window that watches it.
fn begun(vendor: VendorId) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(thread_of(vendor));
    up_with(&mut talk, json!({}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    say(&mut talk, "run it in the background");
    let mut log = chat::ChatLog::default();
    told_to(&mut log, &mut talk);
    (talk, log)
}

#[test]
fn a_command_that_each_of_the_five_agents_put_in_the_background_is_a_row_that_the_end_of_the_turn_and_a_stop_leave_standing() {
    for wire in wires("s1") {
        let key = wire.vendor.spec().key;
        let (mut talk, mut log) = begun(wire.vendor);
        for line in wire.lines.iter().cloned() {
            talk.hears(line);
        }
        let told = told_to(&mut log, &mut talk);
        assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)], "{key}: {told:?}");
        let row = &log.subagents[0];
        assert_eq!(
            (row.description.as_str(), row.detached, row.can_stop, row.task_type.as_deref()),
            (SLEEP, true, false, Some("shell")),
            "{key}: the command's own words, apart from its turn, and no Stop of ours to press"
        );
        // The person presses Stop and the agent ends the turn as cancelled: no update says that the command ended, and a long quiet takes nothing away.
        talk.says(chat::Input::Cancel);
        ends_turn(&mut talk, "cancelled");
        talk.later(Duration::from_secs(120));
        talk.ev(Ev::Tick);
        told_to(&mut log, &mut talk);
        assert_eq!(cancels(&talk), 1, "{key}: the Stop was sent, and it is all that was sent");
        assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)], "{key}: a Stop ends the turn and not the command");
    }
}

#[test]
fn grok_says_when_the_command_ended_and_the_row_goes_then_and_a_late_word_of_its_start_does_not_bring_it_back() {
    let wire = grok("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, "cancelled");
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Running)]);
    // Its own word that the command ended, long after the Stop: the row is over, completed as the agent said.
    talk.later(Duration::from_secs(95));
    talk.hears(grok_completed("s1", TASK, SLEEP));
    let told = told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Completed)], "{told:?}");
    // The word of its start said again, and the call's own telling again: what is over stays over.
    talk.hears(grok_backgrounded("s1", TASK, "call_grok_1", SLEEP));
    talk.hears(wire.lines[3].clone());
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Completed)]);
}

#[test]
fn the_end_of_a_command_that_was_never_seen_to_begin_and_a_notice_with_no_task_make_no_row() {
    let (mut talk, mut log) = begun(VendorId::Grok);
    talk.hears(grok_completed("s1", "task-never-seen", "ls"));
    talk.hears(json!({"jsonrpc": "2.0", "method": "_x.ai/task_backgrounded", "params": {"sessionId": "s1"}}));
    talk.hears(json!({"jsonrpc": "2.0", "method": "_x.ai/task_backgrounded", "params": {"sessionId": "s1", "update": {"sessionUpdate": "task_backgrounded"}}}));
    let told = told_to(&mut log, &mut talk);
    assert!(log.subagents.is_empty() && !rows_told(&told), "{told:?}");
}

/// A Thread of Droid that put the command in the background, was stopped, and had the end that follows a Stop answered: `found` is how many commands the program said it ended.
fn droid_whose_stop_has_ended(found: usize) -> chat::ChatLog {
    let wire = droid("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    talk.says(chat::Input::Cancel);
    ends_turn(&mut talk, "cancelled");
    talk.later(Duration::from_millis(1600));
    talk.ev(Ev::Tick);
    talk.ev(Ev::CommandsEnded { found });
    told_to(&mut log, &mut talk);
    log
}

#[test]
fn the_end_that_follows_a_stop_takes_the_row_where_it_ended_commands_and_leaves_it_where_it_found_none() {
    let row = "call_46de463e9af259c8_0".to_string();
    assert_eq!(rows(&droid_whose_stop_has_ended(0)), [(row.clone(), AgentStatus::Running)], "nothing was ended: the command goes on, as the note under the Stop says");
    assert_eq!(rows(&droid_whose_stop_has_ended(1)), [(row, AgentStatus::Aborted)], "the Thread says that the command was ended: the row is stopped, not completed");
}

#[test]
fn a_session_that_is_loaded_tells_its_old_commands_as_history_and_none_is_a_row() {
    let builds: [fn(&str) -> Wire; 2] = [droid, grok];
    for build in builds {
        let wire = build("sess-9");
        let key = wire.vendor.spec().key;
        let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..thread_of(wire.vendor) });
        up_with(&mut talk, json!({"loadSession": true}));
        for line in wire.lines.iter().cloned() {
            talk.hears(line);
        }
        talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
        let told = talk.heard();
        assert!(!rows_told(&told), "{key}: what a session says again is history, and no command of it runs: {told:?}");
    }
}

#[test]
fn a_file_that_holds_the_words_of_a_command_in_the_background_is_not_one() {
    let (mut talk, mut log) = begun(VendorId::Droid);
    talk.update(call("r1", "Read notes.txt", "read", "pending"));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "r1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "Background process started (PID: 56165)\nCommand: sleep 91"}}],
    }));
    let told = told_to(&mut log, &mut talk);
    assert!(log.subagents.is_empty() && !rows_told(&told), "{told:?}");
}

#[test]
fn the_row_goes_when_the_session_does() {
    let wire = grok("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Running)]);
    log.apply(chat::Event::Over);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Aborted)], "the program is gone and nothing can say that the command ended: it is stopped");
}

#[test]
fn a_turn_that_ends_with_such_a_command_running_is_finished_and_not_done_for_now() {
    // Any Thread tells the notice of Grok: the cards of every agent are asked for the words that none of the others says.
    let mut talk = quiet_thread();
    begin(&mut talk, "serve it");
    talk.hears(grok_backgrounded("s1", TASK, "c1", SLEEP));
    end(&mut talk);
    let mut log = chat::ChatLog::default();
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(TASK.to_string(), AgentStatus::Running)], "the command is in the roster");
    let done = talk.told.iter().rev().find(|told| told.state == Some(AgentState::Done)).cloned().expect("the turn ended with a Done");
    assert_eq!(done.background, None, "nothing of ours says that its end will wake the agent: the Done is the plain one {done:?}");
}

const EPOCH: u64 = 2_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn server(pid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid: 1, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: vec!["ready".to_string()] }
}

/// A look at `seen` made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

#[test]
fn a_command_whose_program_a_look_at_the_processes_lists_is_listed_there_and_its_own_row_steps_aside() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("start the server".into()), ..options(true) });
    talk.up();
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.hears(grok_backgrounded("s1", "task-1", "c1", "npm run dev"));
    talk.later(secs(2));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
    let mut log = chat::ChatLog::default();
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [("task-1".to_string(), AgentStatus::Running)]);
    // Seen once, a program may be the last child of the command going out: nothing is listed, and the row stands.
    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [("task-1".to_string(), AgentStatus::Running)]);
    // Seen again it stays: the tray lists the program with its own time and Stop, and the row of the same command does not list it twice.
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    let told = told_to(&mut log, &mut talk);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Running { items } if items.len() == 1)), "{told:?}");
    assert_eq!(rows(&log), [("task-1".to_string(), AgentStatus::Completed)]);
}

// The end of a command whose process the agent named (Droid), which no frame says: a look at the processes that no longer has it.
mod gone;
// The end of a command that Hermes Agent put in the background, which nothing says: given up when the next turn begins.
mod next_turn;
