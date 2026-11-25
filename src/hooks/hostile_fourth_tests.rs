//! The fourth pass of the audit `night_hostile_sessions`: the rows of what a hook is told for the agents that were added last. The grid of the pass before (`hostile_more_tests`) reads
//! every kind of report with every kind of value in every place for eight agents, and Devin, Droid, Antigravity and Hermes were not among them; here they are, each with the
//! reports that it sends (the events and keys that its card reads: Antigravity writes its keys in camel case, Hermes puts what it says of a turn under `extra`). And the cell
//! of a report that grows while it is read: a pipe that never ends, and one that gives it slowly.

use super::*;
use crate::testkit::matrix::Matrix;
use serde_json::json;
use std::io::Read as _;

/// The agents that were added last and send their reports to `cursio hook <agent>`.
const AGENTS: [&str; 4] = ["devin", "droid", "antigravity", "hermes"];

/// The reading of every one of them of a report, as the hook does it.
fn read_by_the_newest(report: &Value) {
    for agent in AGENTS {
        if let Some(hooks) = crate::vendors::by_key(agent).and_then(|vendor| vendor.spec().hooks) {
            let verdict = with_session(hooks.parse_hook_stdin(report), report);
            let _ = turn_edge(&verdict);
            let _ = hooks.session_start_reply(report, "a hint");
            let _ = hooks.screen_mark(report);
        }
        let _ = reply_of(agent, Some(report));
        let _ = is_session_start_for_hint(agent, report);
    }
    let verdict = with_session(warp(report), report);
    let _ = (turn_edge(&verdict), note_of(report), session_of(report), first_text(report, &["cwd"]));
}

/// The kinds of report that these agents send, as each says it.
fn reports() -> Vec<Value> {
    vec![
        // Devin
        json!({"hook_event_name": "UserPromptSubmit", "session_id": "innate-mind", "cwd": "/w/app", "prompt": "Fix the build"}),
        json!({"hook_event_name": "PostToolUse", "session_id": "innate-mind", "tool_name": "exec", "tool_input": {"command": "cargo test"}, "tool_response": {"stdout": "ok"}}),
        json!({"hook_event_name": "PermissionRequest", "session_id": "innate-mind", "tool_name": "exec", "tool_input": {"command": "rm -rf build"}}),
        json!({"hook_event_name": "Stop", "session_id": "innate-mind", "last_assistant_message": "Done: the build passes."}),
        json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": "innate-mind"}),
        // Droid
        json!({"hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Create", "tool_input": {"file_path": "/a/b.rs", "content": "fn a() {}"}}),
        json!({"hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Execute", "tool_input": {"command": "cargo test"}}),
        json!({"hook_event_name": "Notification", "session_id": "s", "notification_type": "permission_prompt", "message": "Droid needs your permission"}),
        json!({"hook_event_name": "Stop", "session_id": "s"}),
        // Antigravity
        json!({"hookEventName": "PreInvocation", "conversationId": "c", "invocationNum": 1, "lastUserInput": "Fix the build"}),
        json!({"hookEventName": "PostToolUse", "conversationId": "c", "toolCall": {"name": "run_command", "args": {"CommandLine": "cargo test"}}}),
        json!({"hookEventName": "PostToolUse", "conversationId": "c", "toolCall": {"name": "read_file", "args": {"Path": "notes.txt"}}, "error": {"message": "no such file"}}),
        json!({"hookEventName": "Stop", "conversationId": "c", "terminationReason": "ERROR", "error": "it broke\nsecond line"}),
        // Hermes
        json!({"hook_event_name": "pre_llm_call", "session_id": "local-09d64e5e5e5e", "extra": {"user_message": "Fix the build", "platform": "cli"}}),
        json!({"hook_event_name": "pre_tool_call", "session_id": "local-09d64e5e5e5e", "tool_name": "terminal", "tool_input": {"command": "cargo test"}}),
        json!({"hook_event_name": "post_llm_call", "session_id": "local-09d64e5e5e5e", "extra": {"assistant_response": "Done"}}),
        json!({"hook_event_name": "on_session_end", "session_id": "local-09d64e5e5e5e", "extra": {"completed": true, "failed": false, "interrupted": false, "turn_exit_reason": "ok"}}),
    ]
}

/// Every place in a value, as the way to it.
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
fn the_newest_agents_read_a_report_with_every_kind_of_value_in_every_place() {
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
        ("an object of the keys of other reports", json!({"hook_event_name": "Stop", "hookEventName": "Stop", "tool_name": 1, "toolCall": [], "extra": {}, "error": [], "session_id": []})),
        ("a string of 256 KiB", Value::String("é".repeat(128 << 10))),
        ("a string with every control character", Value::String((0..32u8).map(char::from).collect())),
        ("a session id that is no id", Value::String("local-../../x".into())),
    ];
    let reports = reports();
    let mut matrix = Matrix::new("hooks shapes of the newest");
    for (kind, value) in wrong {
        matrix.cell(&format!("{kind} in the place of each value"), value.to_string().len() as u64 * 4, || {
            let mut ran = 0;
            for clean in &reports {
                let mut ways = Vec::new();
                places(clean, &mut Vec::new(), &mut ways);
                for way in ways {
                    let mut report = clean.clone();
                    put_at(&mut report, &way, value.clone());
                    read_by_the_newest(&report);
                    ran += 1;
                }
            }
            assert!(ran > 50, "the places of the reports were not found");
            Ok(())
        });
    }
    matrix.end();
}

#[test]
fn every_one_of_the_newest_agents_has_its_own_hook_and_says_nothing_of_a_report_of_no_event() {
    for agent in AGENTS {
        let hooks = crate::vendors::by_key(agent).and_then(|vendor| vendor.spec().hooks).unwrap_or_else(|| panic!("{agent} has hooks"));
        for report in [json!({}), json!(null), json!([]), json!("text"), json!(7), json!({"hook_event_name": 7, "hookEventName": []})] {
            let verdict = hooks.parse_hook_stdin(&report);
            assert!(matches!(verdict, Verdict::Nothing), "{agent} says {verdict:?} of {report}");
        }
    }
}

// ---- a report that grows while it is read --------------------------------------------------------------------------------------------

/// A pipe that gives a report that has no end: a letter after a letter, as fast as it is asked.
struct Endless;

impl std::io::Read for Endless {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        into.fill(b'{');
        Ok(into.len())
    }
}

/// A pipe that gives a report a piece at a time, each a little after the one before, and whose end is a long way off.
struct Slowly {
    pieces: usize,
}

impl std::io::Read for Slowly {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.pieces == 0 {
            return Ok(0);
        }
        self.pieces -= 1;
        std::thread::sleep(std::time::Duration::from_millis(2));
        into.fill(b'x');
        Ok(into.len())
    }
}

#[test]
fn a_report_that_has_no_end_is_cut_at_one_mebibyte_and_does_not_go_on_for_ever() {
    let began = std::time::Instant::now();
    let text = read_report(Endless);
    assert!(text.len() <= (1 << 20) + 3, "{} bytes of a report that has no end", text.len());
    assert!(text.len() >= 1 << 20, "the whole of the 1 MiB that may be read is read");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?} to read what has no end", began.elapsed());
}

#[test]
fn a_report_that_grows_while_it_is_read_is_read_as_far_as_the_one_mebibyte_and_no_further() {
    let began = std::time::Instant::now();
    let text = read_report(Slowly { pieces: 400 });
    assert_eq!(text.len(), 1 << 20, "what was said before the cut is all of it");
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", began.elapsed());
    // A first byte that does not come ends the wait that the first byte has, whatever the pipe gives later.
    let nothing = report_when_it_comes(std::io::empty(), std::time::Duration::from_millis(20));
    assert_eq!(nothing, None);
    let mut buffer = Vec::new();
    std::io::Cursor::new(b"{}".to_vec()).read_to_end(&mut buffer).unwrap();
    assert_eq!(report_when_it_comes(std::io::Cursor::new(buffer), std::time::Duration::from_secs(2)).as_deref(), Some("{}"));
}
