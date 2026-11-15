//! The night audit `night_hostile_sessions`, the row of what a hook is told: the agent runs `cursio hook <agent>` and writes its report on
//! standard input, so what comes in is whatever the agent had in its hands (a prompt that a person pasted, the answer of a tool, a name of
//! a file that is not UTF-8). A cell passes when nothing panics, nothing is held beyond what is read of it (1 MiB at the most), and a report
//! that is JSON still, with a stray byte in it, is read and not thrown away whole. What the agent's own report says in a wrong kind of value is
//! told by the grid below (every agent's reading of every place of every kind of report).

use super::*;
use crate::testkit::matrix::Matrix;
use serde_json::json;
use std::io::Cursor;

/// The reading of every agent of a report, as the hook does it (the same calls as `hostile_tests`: this is the grid's body).
fn read_every_way(report: &Value) {
    for agent in ["claude", "codex", "gemini", "cursor", "grok", "dsh", "pi", "opencode"] {
        if let Some(hooks) = crate::vendors::by_key(agent).and_then(|vendor| vendor.spec().hooks) {
            let verdict = with_session(hooks.parse_hook_stdin(report), report);
            let _ = turn_edge(&verdict);
            let _ = hooks.session_start_reply(report, "a hint");
        }
        let _ = reply_of(agent, Some(report));
        let _ = is_session_start_for_hint(agent, report);
    }
    let verdict = with_session(warp(report), report);
    let _ = (turn_edge(&verdict), note_of(report), session_of(report), first_text(report, &["cwd"]));
}

fn prompt_report(prompt: &str) -> Value {
    json!({"hook_event_name": "UserPromptSubmit", "session_id": "s", "cwd": "/w/app", "prompt": prompt})
}

fn verdict_of(report: &Value) -> Verdict {
    let hooks = crate::vendors::by_key("claude").and_then(|vendor| vendor.spec().hooks).expect("Claude Code has hooks");
    with_session(hooks.parse_hook_stdin(report), report)
}

fn utf16(utf8: &[u8]) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(String::from_utf8_lossy(utf8).encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

fn nested(depth: usize, open: &[u8], close: &[u8]) -> Vec<u8> {
    [open.repeat(depth), b"1".to_vec(), close.repeat(depth)].concat()
}

#[test]
fn a_report_that_is_written_on_standard_input_is_read_whatever_bytes_it_has() {
    let clean = prompt_report("Fix the build").to_string().into_bytes();
    let mut matrix = Matrix::new("hooks stdin");
    let mut cells: Vec<(String, Vec<u8>, bool)> = Vec::new();
    // The third is whether the report is still JSON after the damage, and is to be read as the clean one was.
    let mut add = |name: &str, bytes: Vec<u8>, still_json: bool| cells.push((name.to_string(), bytes, still_json));
    add("the clean report", clean.clone(), true);
    add("empty input", Vec::new(), false);
    add("a newline only", b"\n".to_vec(), false);
    add("cut in the middle", clean[..clean.len() / 2].to_vec(), false);
    add("one byte that is not UTF-8 inside a prompt (Latin-1)", b"{\"hook_event_name\":\"UserPromptSubmit\",\"session_id\":\"s\",\"cwd\":\"/w/app\",\"prompt\":\"caf\xe9\"}".to_vec(), true);
    add("a lone continuation byte in a name", b"{\"hook_event_name\":\"PostToolUse\",\"tool_name\":\"Edit\",\"tool_input\":{\"file_path\":\"/a/\x80.rs\"}}".to_vec(), true);
    add("NUL bytes in the prompt", b"{\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"a\0b\"}".to_vec(), false);
    add("NUL bytes only", vec![0; 1 << 20], false);
    // The pass that wrote this line pinned the loss of the whole report. Since b1592 a Windows reader takes the mark off (`os_fs::without_mark`) and the
    // report is JSON there; a Unix keeps every byte and the mark stays a stray one.
    add("UTF-8 BOM before the report", [vec![0xEF, 0xBB, 0xBF], clean.clone()].concat(), cfg!(windows));
    add("UTF-16 with a BOM", utf16(&clean), false);
    add("CRLF round the report", [clean.clone(), b"\r\n".to_vec()].concat(), true);
    add("the report twice, on two lines", [clean.clone(), b"\n".to_vec(), clean.clone()].concat(), false);
    add("one prompt of 20 MiB with no newline", [b"{\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"".to_vec(), vec![b'x'; 20 << 20], b"\"}".to_vec()].concat(), false);
    add("20 MiB of one letter", vec![b'x'; 20 << 20], false);
    // The 1 MiB that is read ends in the middle of a letter of four bytes: what is cut is the replacement letter, not the whole.
    add("a letter of four bytes across the end of the 1 MiB that is read", {
        let head = b"{\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"".to_vec();
        let mut bytes = head.clone();
        bytes.extend(vec![b'a'; (1 << 20) - head.len() - 2]);
        bytes.extend("🦀🦀".as_bytes());
        bytes.extend(b"\"}");
        bytes
    }, false);
    add("100,000 tiny lines", b"{}\n".repeat(100_000), false);
    add("a report nested 10,000 deep", nested(10_000, b"[", b"]"), false);
    add("objects nested 10,000 deep in the prompt", [&b"{\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":"[..], &nested(10_000, b"{\"a\":", b"}"), b"}"].concat(), false);
    add("null", b"null".to_vec(), true);
    add("an empty array", b"[]".to_vec(), true);
    add("a string", b"\"text\"".to_vec(), true);
    add("a number", b"7".to_vec(), true);
    add("an empty object", b"{}".to_vec(), true);
    let clean_verdict = verdict_of(&prompt_report("caf\u{fffd}"));
    for (name, bytes, still_json) in cells {
        let size = bytes.len().min(1 << 20) as u64;
        let clean_verdict = clean_verdict.clone();
        matrix.cell(&name, size, || {
            let text = read_report(Cursor::new(bytes));
            if text.len() > (1 << 20) + 3 {
                return Err(format!("{} bytes of a report are read, no more than 1 MiB are meant to be", text.len()));
            }
            let parsed = serde_json::from_str::<Value>(&text).ok();
            if parsed.is_none() && still_json {
                return Err("a report that is JSON but for a stray byte is thrown away whole".to_string());
            }
            if let Some(report) = parsed {
                read_every_way(&report);
                // A byte that is not text is the replacement letter in the prompt and nothing else: what the hook tells the pane is
                // what it tells of the same report written with that letter.
                if name.starts_with("one byte") && verdict_of(&report) != clean_verdict {
                    return Err(format!("the verdict is {:?}, the report with the replacement letter says {clean_verdict:?}", verdict_of(&report)));
                }
            }
            Ok(())
        });
    }
    matrix.end();
}

/// The kinds of report that the agents send, as each says it.
fn reports() -> Vec<Value> {
    vec![
        prompt_report("Fix the build"),
        json!({"hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash", "tool_input": {"command": "cargo test"}, "tool_response": {"stdout": "ok"}}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "/a/b.rs", "old_string": "a", "new_string": "b"}}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "apply_patch", "tool_input": {"input": "*** Begin Patch\n*** Update File: src/a.rs\n@@\n-a\n+b\n*** End Patch"}}),
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "rm -rf build", "description": "Remove the build"}}),
        json!({"hook_event_name": "Notification", "message": "Claude needs your permission", "notification_type": "permission_prompt"}),
        json!({"hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Done: the build passes."}),
        json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_id": "a1", "agent_type": "Explore"}),
        json!({"hook_event_name": "SubagentStop", "session_id": "s", "agent_id": "a1", "last_assistant_message": "It is in parser.rs"}),
        json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": "s"}),
        json!({"hook_event_name": "beforeSubmitPrompt", "conversation_id": "c", "prompt": "go"}),
        json!({"hook_event_name": "afterFileEdit", "conversation_id": "c", "file_path": "/a/b.rs", "edits": [{"old_string": "a", "new_string": "b"}]}),
        json!({"hook_event_name": "stop", "conversation_id": "c", "status": "completed"}),
        json!({"hook_event_name": "AfterAgent", "prompt": "hi", "prompt_response": "hello"}),
        json!({"type": "agent-turn-complete", "turn-id": "t", "cwd": "/w", "input-messages": ["fix"], "last-assistant-message": "done"}),
        json!({"v": 1, "agent": "omp", "event": "prompt_submit", "session_id": "s", "cwd": "/w", "project": "w", "query": "fix the build"}),
        json!({"v": 1, "agent": "omp", "event": "stop", "session_id": "s", "query": "fix", "response": "Done: ok"}),
        json!({"v": 1, "agent": "omp", "event": "permission_request", "tool_name": "bash", "summary": "omp wants to run bash"}),
        json!({"event": "subagent_step", "session_id": "ses_child", "tool_name": "read"}),
    ]
}

fn places(value: &Value, here: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    out.push(here.clone());
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                here.push(key.clone());
                places(inner, here, out);
                here.pop();
            }
        }
        Value::Array(items) => {
            for (index, inner) in items.iter().enumerate() {
                here.push(index.to_string());
                places(inner, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

fn put_at(value: &mut Value, way: &[String], new: Value) {
    let Some((first, rest)) = way.split_first() else {
        *value = new;
        return;
    };
    let inner = match value {
        Value::Object(map) => map.get_mut(first),
        Value::Array(items) => first.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
        _ => None,
    };
    if let Some(inner) = inner {
        put_at(inner, rest, new);
    }
}

#[test]
fn every_agents_reading_of_a_report_with_every_kind_of_value_in_every_place() {
    let wrong: Vec<(&str, Value)> = vec![
        ("a string", Value::String("wrong".into())),
        ("a number", json!(7)),
        ("a number that does not fit", serde_json::from_str("18446744073709551616").unwrap()),
        ("a negative number", json!(-5)),
        ("a fraction", json!(1.5e300)),
        ("null", Value::Null),
        ("true", Value::Bool(true)),
        ("an empty array", json!([])),
        ("an array of mixed things", json!([1, "a", null, {}, []])),
        ("an empty object", json!({})),
        ("an object of the keys of other reports", json!({"hook_event_name": "Stop", "tool_name": 1, "tool_input": [], "event": {}, "session_id": []})),
        ("a string of 256 KiB", Value::String("é".repeat(128 << 10))),
        ("a string with every control character", Value::String((0..32u8).map(char::from).collect())),
    ];
    let reports = reports();
    let mut matrix = Matrix::new("hooks shapes");
    for (kind, value) in wrong {
        matrix.cell(&format!("{kind} in the place of each value"), value.to_string().len() as u64 * 4, || {
            let mut ran = 0;
            for clean in &reports {
                let mut ways = Vec::new();
                places(clean, &mut Vec::new(), &mut ways);
                for way in ways {
                    let mut report = clean.clone();
                    put_at(&mut report, &way, value.clone());
                    read_every_way(&report);
                    ran += 1;
                }
            }
            assert!(ran > 100, "the places of the reports were not found");
            Ok(())
        });
    }
    matrix.end();
}
