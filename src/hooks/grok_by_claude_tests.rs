//! Grok runs the hooks of `~/.claude/settings.json` as well as its own, and hands the command `cursio hook claude` its own report: every one carries Grok's
//! camelCase keys (`hookEventName`, `sessionId`) beside the Claude-shaped ones it adds for those commands (the real reports of Grok Build 1.0.89 are
//! `vendors/fixtures/grok_hooks_1_0_89.json`). The rail named that after the command: a row called Claude Code for a chat of Grok. Here the report is told as
//! Grok, under the key of Grok's own hook, so a chat is one row; a Claude Code that is one, and a Cursor that runs the same command, are as they were.

use super::cursor_by_claude_tests::{heard_of, listening};
use super::*;
use serde_json::json;

/// The real reports of Grok Build 1.0.89, by the name the fixture gives each.
fn real_reports() -> serde_json::Map<String, Value> {
    match serde_json::from_str::<Value>(include_str!("../vendors/fixtures/grok_hooks_1_0_89.json")) {
        Ok(Value::Object(reports)) => reports,
        other => panic!("the fixture of Grok's real reports is an object, not {other:?}"),
    }
}

#[test]
fn every_real_report_of_grok_is_told_as_grok_when_the_command_of_claude_code_got_it() {
    let reports = real_reports();
    assert!(reports.len() >= 12, "the fixture holds the reports of both of Grok's ways of running (its own screen and ACP)");
    for (name, report) in &reports {
        assert_eq!(told_by("claude", Some(report)), "grok", "{name}");
        // Grok's own command says the same, and no other agent's command is changed by a report that says it was Grok's.
        assert_eq!(told_by("grok", Some(report)), "grok", "{name}");
        for agent in ["cursor", "codex", "gemini", "warp", "omp"] {
            assert_eq!(told_by(agent, Some(report)), agent, "{name}: the command of {agent} stays its own");
        }
    }
}

#[test]
fn a_report_is_grok_s_only_by_the_two_keys_that_grok_writes_in_camel_case() {
    // Claude Code writes its keys in snake case and no other: a report of its own is never Grok's, whatever else it says.
    let claude_code = json!({"hook_event_name": "Stop", "session_id": "0b1c-22", "cwd": "/w/app", "transcript_path": "/w/t.jsonl", "stop_hook_active": false});
    assert_eq!(told_by("claude", Some(&claude_code)), "claude");
    assert_eq!(told_by("claude", None), "claude");
    // One of the two keys alone, a key that is not text and one that is empty are not the mark: a report that a hook made up, or another program's.
    for report in [
        json!({"hookEventName": "stop", "hook_event_name": "Stop"}),
        json!({"sessionId": "s1", "session_id": "s1", "hook_event_name": "Stop"}),
        json!({"hookEventName": 7, "sessionId": "s1", "hook_event_name": "Stop"}),
        json!({"hookEventName": "stop", "sessionId": null, "hook_event_name": "Stop"}),
        json!({"hookEventName": "", "sessionId": "s1", "hook_event_name": "Stop"}),
        json!({"hookEventName": "stop", "sessionId": ["s1"], "hook_event_name": "Stop"}),
    ] {
        assert_eq!(told_by("claude", Some(&report)), "claude", "{report}");
    }
    // A report that is not an object has neither key.
    for report in [json!([]), json!("hookEventName sessionId"), json!(null), json!(3)] {
        assert_eq!(told_by("claude", Some(&report)), "claude", "{report}");
    }
}

#[test]
fn a_report_of_cursor_is_still_cursor_s_when_it_has_grok_s_keys_too() {
    // Cursor's own mark (`cursor_version`) is looked for first, as before: a report that said both would be a chat of Cursor.
    let both = json!({"cursor_version": "3.31.11", "hookEventName": "stop", "sessionId": "s1", "hook_event_name": "stop", "conversation_id": "s1"});
    assert_eq!(told_by("claude", Some(&both)), "cursor");
}

#[test]
fn a_chat_of_grok_that_the_claude_command_tells_is_the_row_of_grok_and_not_a_second_one_called_claude_code() {
    let Some((path, heard)) = listening("grok-by-claude") else { return };
    let reports = real_reports();
    let report = reports.get("screen_stop_end_turn").expect("the fixture has the end of a turn on Grok's own screen");
    let Request::Outside { agent, key, session, cwd, .. } = heard_of("claude", report, &path, &heard) else { panic!("not the word") };
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!((agent.as_str(), key.as_str()), ("Grok Build", "grok:01a1fd95-f3c1-7792-ac7c-be981ecdf518"));
    assert_eq!((session.as_deref(), cwd.as_deref()), (Some("01a1fd95-f3c1-7792-ac7c-be981ecdf518"), Some("/tmp/work")));
    // Grok's own hook says the same row, so the two commands of one chat are ONE row on the rail.
    let Request::Outside { agent: own_agent, key: own_key, .. } = heard_of("grok", report, &path, &heard) else { panic!("not the word") };
    assert_eq!((own_agent, own_key), (agent, key));
    // The same through ACP, which the fixture keeps beside the screen's.
    let acp = reports.get("acp_stop_end_turn").expect("the fixture has the end of a turn over ACP");
    let Request::Outside { agent, key, .. } = heard_of("claude", acp, &path, &heard) else { panic!("not the word") };
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!((agent.as_str(), key.as_str()), ("Grok Build", "grok:01a1fd93-c43e-7283-a773-2a5935740b40"));
    // A Claude Code that is one is told as it was.
    let claude_code = json!({"hook_event_name": "Stop", "session_id": "0b1c-22", "cwd": "/work/app"});
    let Request::Outside { agent, key, cwd, .. } = heard_of("claude", &claude_code, &path, &heard) else { panic!("not the word") };
    assert_eq!((agent.as_str(), key.as_str(), cwd.as_deref()), ("Claude Code", "claude:0b1c-22", Some("/work/app")));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
