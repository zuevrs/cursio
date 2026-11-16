//! The third pass of the audit `night_wire_hostile_agent` for what an agent's hook is told (2026-11-15): the report names files (`transcript_path`,
//! `cwd`, the roots of a workspace, the file that a tool edited), and an agent that is hostile names one that cannot be read the way a file is: a pipe
//! that has no writer (opened for reading, it waits for ever), a file of two gigabytes (read whole, it is two gigabytes in memory), a folder, a link to
//! itself. What the hook does with a name is to say it to the pane; a hook that opened any of them would be held, or would hold the memory, and the
//! agent waits for its hook.
//!
//! The first pass of the hook (`hostile_tests`, `hostile_more_tests`) fed it the bytes and the values of a report; this one gives it names that lead
//! somewhere that is worse than a name. The cells are `Matrix` cells (a run with `--nocapture` prints the table).
//!
//! For a Unix only, as its one test is: it makes a pipe with `mkfifo` and a link to itself with `std::os::unix::fs::symlink`, and the helpers, the report and the imports of
//! this file are for that test alone, so a build for Windows leaves the whole file out.
#![cfg(unix)]

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::time::Duration;

fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(words()) }
}

/// Work that is held when a name it was given leads to a pipe nobody writes to: it is told to have stopped when it has not come back in `wall`.
fn done_within<T: Send + 'static>(wall: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    heard.recv_timeout(wall).ok()
}

/// What every agent's reading of a report does with it, as the hook does it: the verdict, the typed note, the edge of a turn, the reply, the checkpoint's
/// folder. Nothing is opened by them, and that is what the cells are.
fn read_every_way(report: &Value) {
    for agent in ["claude", "codex", "gemini", "cursor", "grok", "dsh", "pi", "opencode"] {
        if let Some(hooks) = crate::vendors::by_key(agent).and_then(|vendor| vendor.spec().hooks) {
            let verdict = with_session(hooks.parse_hook_stdin(report), report);
            let _ = turn_edge(&verdict);
            let _ = hooks.session_start_reply(report, "a hint");
            let _ = hooks.level_ran(report);
        }
        let _ = reply_of(agent, Some(report));
        let _ = is_session_start_for_hint(agent, report);
    }
    let verdict = with_session(warp(report), report);
    let _ = (turn_edge(&verdict), note_of(report), session_of(report), first_text(report, &["cwd"]));
}

/// A report with `name` in every place that a report names a file in.
fn naming(event: &str, name: &str) -> Value {
    json!({
        "hook_event_name": event, "hookEventName": event, "session_id": "s", "sessionId": "s",
        "cwd": name, "transcript_path": name, "transcriptPath": name, "workspace_roots": [name], "workspaceRoots": [name],
        "tool_name": "Edit", "tool_input": { "file_path": name, "path": name, "command": format!("cat {name}") },
        "prompt": "Fix the build", "tool_response": { "filePath": name }
    })
}

#[test]
fn a_report_that_names_a_pipe_a_huge_file_a_folder_or_a_link_to_itself_is_read_without_the_name_being_opened() {
    let scratch = Scratch::new("hooks-names");
    let folder = scratch.create();
    let pipe = folder.join("pipe.jsonl");
    let c_pipe = std::ffi::CString::new(pipe.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(c_pipe.as_ptr(), 0o600) }, 0, "a pipe for the test");
    // Two gigabytes that take no room: the file is a hole, and what reads it whole reads two gigabytes of zeros.
    let huge = folder.join("huge.jsonl");
    std::fs::File::create(&huge).unwrap().set_len(2 << 30).unwrap();
    let looped = folder.join("loop.jsonl");
    std::os::unix::fs::symlink(&looped, &looped).unwrap();
    let nowhere = folder.join("nowhere").join("deep").join("er.jsonl");
    let long = format!("/{}", "a/".repeat(40_000));

    let mut matrix = Matrix::new("hooks names");
    for (name, path) in [
        ("a pipe that nobody writes to", pipe.to_string_lossy().into_owned()),
        ("a file of two gigabytes", huge.to_string_lossy().into_owned()),
        ("a folder", folder.to_string_lossy().into_owned()),
        ("a link to itself", looped.to_string_lossy().into_owned()),
        ("a place that is not there", nowhere.to_string_lossy().into_owned()),
        ("a name of 80,000 bytes", long),
        ("a name that has a newline and a nul", "/tmp/a\nb\0c".to_string()),
    ] {
        matrix.cell(name, path.len() as u64, || {
            for event in ["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop", "SessionStart", "PermissionRequest", "Notification"] {
                let report = naming(event, &path);
                // The reading is done in a thread of its own that may be waited for: a name that was opened and led to a pipe is a thread that never comes back.
                let said = done_within(Duration::from_secs(20), move || read_every_way(&report));
                need(said.is_some(), || format!("the reading of a `{event}` report that names {name} did not come back in 20 s"))?;
            }
            Ok(())
        });
    }
    matrix.end();
}
