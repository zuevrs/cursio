//! Text that is not ASCII, put through what keeps what a step says to a line of the rail (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;
use crate::testkit::mutate::{INPUTS, run};
use serde_json::json;

#[test]
fn what_a_step_says_is_kept_to_what_a_line_of_the_rail_has_room_for() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), text.repeat(30), format!("Running: {text}")] {
            if let Some(out) = shorten(&said) {
                assert!(out.chars().count() <= 48, "{} letters in {out:?}", out.chars().count());
                // What the step says is cut between whole clusters of what it said once it was tidied.
                hostile::assert_cut_whole(&tidy_message(&said).expect("a message that was shortened was one"), 48, &out);
            }
        }
    });
}

/// What the hooks of the agents say when they are asked, in the words each of them has for it.
fn reports() -> Vec<Vec<u8>> {
    [
        json!({"hook_event_name": "UserPromptSubmit", "session_id": "s", "cwd": "/Users/me/проект", "prompt": "Почини сборку"}),
        json!({"hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash", "tool_input": {"command": "cargo test --release"}, "tool_response": {"stdout": "ok"}}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "Edit", "tool_input": {"file_path": "/a/b.rs", "old_string": "a\nb", "new_string": "a\nc\nd"}}),
        json!({"hook_event_name": "PostToolUse", "tool_name": "apply_patch", "tool_input": {"input": "*** Begin Patch\n*** Update File: src/a.rs\n@@\n-a\n+b\n*** End Patch"}}),
        json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "rm -rf build", "description": "Remove the build"}}),
        json!({"hook_event_name": "Notification", "message": "Claude needs your permission to use Bash", "notification_type": "permission_prompt"}),
        json!({"hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Done: the build passes."}),
        json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_id": "a1", "agent_type": "Explore"}),
        json!({"hook_event_name": "SubagentStop", "session_id": "s", "agent_id": "a1", "last_assistant_message": "It is in parser.rs"}),
        json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": "s"}),
        json!({"hook_event_name": "SessionEnd", "session_id": "s"}),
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
    .iter()
    .map(|report| report.to_string().into_bytes())
    .collect()
}

/// A hook is run by the agent with whatever it has to say on standard input, so the report is read by every agent's reading of it, cut
/// anywhere, with a word that is not ASCII in it, and with the fields moved, doubled or of another kind.
#[test]
fn what_a_hook_is_told_is_a_verdict_or_nothing_whatever_it_is_cut_to_and_written_in() {
    run("hook reports", &reports(), INPUTS, 0x600c, |input| {
        let Ok(report) = serde_json::from_slice::<Value>(input) else { return };
        for agent in ["claude", "codex", "gemini", "cursor", "grok", "dsh", "pi", "opencode"] {
            if let Some(hooks) = crate::vendors::by_key(agent).and_then(|vendor| vendor.spec().hooks) {
                let verdict = with_session(hooks.parse_hook_stdin(&report), &report);
                let _ = turn_edge(&verdict);
                let _ = hooks.session_start_reply(&report, "a hint");
            }
            let _ = reply_of(agent, Some(&report));
            let _ = is_session_start_for_hint(agent, &report);
        }
        let verdict = with_session(warp(&report), &report);
        let _ = (turn_edge(&verdict), note_of(&report), session_of(&report), first_text(&report, &["cwd"]));
    });
}
