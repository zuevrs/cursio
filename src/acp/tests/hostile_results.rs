//! A tool's result that carries nothing (`build153`, A6): an empty text, an empty list, a fence with nothing in it, an output that is a blank, an exit that is
//! null, a diff of two empty files, a plan of no steps. Each agent words a result in a shape of its own (`dialect`, and the cards of `vendors/*` under
//! `acp_quirks`), the readings of a result look at every shape whoever sent it (`vendors::normalize_shell_output` asks each card in turn), and a result of
//! nothing is where a cut of `lines[1..]`, a `last().unwrap()` or a `len() - 1` of an empty list would show. A test build has overflow checks on, so a
//! subtraction that wraps is a panic here too. What `hostile.rs` holds for the wrong TYPE of a field, this holds for the right type with nothing in it.
//! What is held: no panic; a call that is over is never left a row that still runs; and the turn goes on to its end.
//!
//! The audit found no panic: the sites that cut a list or a text (`dialect::unfenced`, `omp_shell_output` and its notices, the end of a call in
//! `transcript`, `chat_ui/rows.rs`) are all guarded. This test is the pin of that.

use super::hostile::{dones, ends_turn, thread_of, tools_of};
use super::*;
use crate::acp::dialect;

/// The `content` of a call that holds nothing, or less than its shape needs: `None` is no `content` at all.
fn empty_contents() -> Vec<(&'static str, Option<Value>)> {
    let text = |words: &str| json!({"type": "content", "content": {"type": "text", "text": words}});
    vec![
        ("no content", None),
        ("an empty list", Some(json!([]))),
        ("an empty text", Some(json!([text("")]))),
        ("a blank text", Some(json!([text("  \n\t")]))),
        ("text with no words", Some(json!([{"type": "content", "content": {"type": "text"}}]))),
        ("content with nothing in it", Some(json!([{"type": "content", "content": {}}]))),
        ("a block that is only its type", Some(json!([{"type": "content"}]))),
        ("a fence that holds nothing", Some(json!([text("```\n```")]))),
        ("a fence that is never closed", Some(json!([text("```")]))),
        ("a tilde fence of nothing", Some(json!([text("~~~\n~~~")]))),
        ("a console fence of nothing", Some(json!([text("```console\n```\n")]))),
        ("a diff fence of nothing", Some(json!([text("```diff\n```")]))),
        ("a patch fence of a blank", Some(json!([text("```patch\n\n```")]))),
        ("omp's echo of a command and nothing else", Some(json!([text("$ ")]))),
        ("omp's echo and a blank", Some(json!([text("$ true"), text("")]))),
        ("a diff of two empty files", Some(json!([{"type": "diff", "path": "", "oldText": "", "newText": ""}]))),
        ("a diff that is only a path", Some(json!([{"type": "diff", "path": "a.rs"}]))),
        ("a terminal that is only an id", Some(json!([{"type": "terminal", "terminalId": ""}]))),
        ("a list of empty blocks", Some(json!([{}, {}, text("")]))),
    ]
}

/// The `rawOutput` that says nothing, in the shapes of the agents (`stdout` of Codex, `output` and `metadata` of OpenCode, `content` and `details` of omp
/// with the notices that it writes behind a command's output, the counts of omp's search, the diffs of Cursor Agent and Pi): `None` is no `rawOutput`.
fn empty_outputs() -> Vec<(&'static str, Option<Value>)> {
    let omp = |words: &str, details: Value| Some(json!({"content": [{"type": "text", "text": words}], "details": details}));
    vec![
        ("no output", None),
        ("null", Some(Value::Null)),
        ("an empty string", Some(json!(""))),
        ("a blank string", Some(json!("  \n"))),
        ("an empty object", Some(json!({}))),
        ("an empty array", Some(json!([]))),
        ("two empty outputs", Some(json!({"stdout": "", "stderr": ""}))),
        ("a null output", Some(json!({"stdout": null, "stderr": null, "exitCode": null}))),
        ("an exit and nothing else", Some(json!({"exitCode": 0}))),
        ("an exit that is null", Some(json!({"exit_code": null}))),
        ("opencode's output of nothing", Some(json!({"output": "", "metadata": {"exit": null, "output": ""}}))),
        ("opencode's exit and no output", Some(json!({"output": "", "metadata": {"exit": 0}}))),
        ("opencode's metadata of nothing", Some(json!({"metadata": {}}))),
        ("omp's details of nothing", Some(json!({"details": {}}))),
        ("omp's content that is an empty list", Some(json!({"content": []}))),
        ("omp's empty text and its wall time", omp("", json!({"wallTimeMs": 0}))),
        ("omp's only notice of how long it took", omp("\n\nWall time: 0.0 seconds", json!({"wallTimeMs": 0}))),
        ("omp's notice that was cut off", omp("\n\nWall time: ", json!({"wallTimeMs": 0}))),
        ("omp's only notice of how it exited", omp("\n\nCommand exited with code 1", json!({"exitCode": 1, "wallTimeMs": 5}))),
        ("omp's two notices and no output", omp("\n\nCommand exited with code 1\n\nWall time: 1 seconds", json!({"exitCode": 1, "wallTimeMs": 1000}))),
        ("omp's details with no exit and no diff", Some(json!({"details": {"exitCode": null, "diff": "", "progress": []}}))),
        ("a list of content items of nothing", Some(json!({"contentItems": []}))),
        ("a search that found nothing", Some(json!({"totalMatches": 0, "totalFiles": 0, "truncated": false}))),
        ("counts of nothing", Some(json!({"referenceCount": 0, "resultCount": 0, "totalDiagnostics": 0}))),
        ("a diff of nothing", Some(json!({"diff": "", "patch": ""}))),
        ("a filediff of nothing", Some(json!({"filediff": {"before": "", "after": "", "file": ""}}))),
        ("files of nothing", Some(json!({"files": []}))),
        ("a plan of nothing", Some(json!({"todos": [], "phases": []}))),
        ("tokens that are not counted", Some(json!({"preTokens": 0, "postTokens": 0}))),
    ]
}

/// The `rawInput` that says nothing.
fn empty_inputs() -> Vec<(&'static str, Option<Value>)> {
    vec![
        ("no input", None),
        ("an empty object", Some(json!({}))),
        ("an empty command", Some(json!({"command": ""}))),
        ("an empty path", Some(json!({"path": "", "file_path": ""}))),
        ("an edit of nothing", Some(json!({"file_path": "", "old_string": "", "new_string": ""}))),
        ("a patch of nothing", Some(json!({"patch": ""}))),
        ("a plan of nothing", Some(json!({"todos": []}))),
    ]
}

/// The agents whose cards are asked: each is started as its own program would be, so the engine takes the card of its name.
const DIALECTS: [&str; 9] = ["claude-agent-acp", "codex-acp", "cursor-agent", "opencode", "omp", "pi-acp", "gemini", "grok", "dsh"];

fn blocks_of(content: &Option<Value>) -> Vec<Value> {
    content.as_ref().and_then(Value::as_array).cloned().unwrap_or_default()
}

#[test]
fn empty_tool_results_never_panic_in_any_dialect() {
    // The readings of a result, which ask every card in turn: all that can be said of a result of nothing, with a status of every kind.
    let mut asked = 0;
    for (what, content) in empty_contents() {
        let blocks = blocks_of(&content);
        for (how, raw) in empty_outputs() {
            for (with, input) in empty_inputs() {
                for status in ["completed", "failed", "in_progress", "pending", ""] {
                    let shown = dialect::shown_of(&blocks, raw.as_ref(), input.as_ref(), status);
                    assert!(shown.content.iter().all(Value::is_object), "{what} / {how} / {with} / {status}: {:?}", shown.content);
                    asked += 1;
                }
                // What is read as a change from a result of nothing is a block of a change or it is none.
                let diffs = dialect::diffs_of(raw.as_ref(), input.as_ref(), "completed");
                assert!(diffs.iter().all(|diff| diff.get("type").and_then(Value::as_str) == Some("diff")), "{what} / {how} / {with}: {diffs:?}");
            }
        }
    }
    assert!(asked > 10_000, "the matrix is the whole of it: {asked}");
    // A plan, a list of helpers and the steps of a call that say nothing.
    for (_, raw) in empty_outputs() {
        for title in ["Todo", "Task", "Run", ""] {
            let mut update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "p", "title": title, "rawInput": {"todos": []}});
            if let Some(raw) = &raw {
                update["rawOutput"] = raw.clone();
            }
            let _ = (dialect::phases_of(&update), dialect::subagents_of(&update), dialect::steps_of(&update));
            let _ = (dialect::todo_phases_of(&update, title), dialect::task_agents_of(&update, None), dialect::tool_name_of(&update));
            let _ = (dialect::is_todo_call(title, &update), dialect::canonical_kind(None, None, title, None));
        }
    }
}

#[test]
fn a_call_that_ends_with_nothing_to_show_is_never_a_row_that_still_runs_whichever_agent_it_is_of() {
    for command in DIALECTS {
        for (kind, title, input) in [
            ("execute", "Run", json!({"command": ""})),
            ("edit", "Edit", json!({"file_path": "", "old_string": "", "new_string": ""})),
            ("read", "Read", json!({"path": ""})),
            ("search", "Grep", json!({})),
            ("other", "", Value::Null),
            ("think", "Reason", json!({})),
        ] {
            let mut talk = Talk::new(Options { prompt: Some("go".into()), command: vec![command.to_string(), "acp".into()], ..chatty() });
            talk.up();
            talk.heard();
            let mut log = chat::ChatLog::default();
            let mut ids = Vec::new();
            for (what, content) in empty_contents() {
                for (how, raw) in empty_outputs() {
                    let id = format!("t{}", ids.len());
                    let status = if ids.len() % 2 == 0 { "completed" } else { "failed" };
                    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": "in_progress", "rawInput": input}));
                    let mut ended = json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status});
                    if let Some(content) = &content {
                        ended["content"] = content.clone();
                    }
                    if let Some(raw) = &raw {
                        ended["rawOutput"] = raw.clone();
                    }
                    talk.update(ended);
                    assert_eq!(talk.exit, None, "{command} {kind}: {what} / {how}");
                    ids.push((id, status));
                }
            }
            thread_of(&mut talk, &mut log);
            let mut rows = 0;
            for (id, status) in &ids {
                let states = tools_of(&log, id);
                assert!(states.len() <= 1, "{command} {kind}: the call {id} is one row at most: {states:?}");
                let ended = if *status == "completed" { chat::ToolState::Done } else { chat::ToolState::Failed };
                assert!(states.iter().all(|state| *state == ended), "{command} {kind}: the call {id} ended {status} and is shown {states:?}");
                rows += states.len();
            }
            // A call that became a plan has no row of its own; the others do, so the matrix is not empty of what it asks.
            assert!(rows * 2 > ids.len(), "{command} {kind}: {rows} rows of {} calls", ids.len());
            ends_turn(&mut talk, 3);
            let told = talk.heard();
            assert_eq!(dones(&told), 1, "{command} {kind}: the turn ends");
            talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
            assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{command} {kind}: the next prompt goes");
        }
    }
}
