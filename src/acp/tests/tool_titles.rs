use super::*;

#[test]
fn a_placeholder_execute_title_upgrades_when_its_command_arrives_and_raw_command_json_is_not_printed() {
    let mut talk = Talk::new(Options { chat: true, ..options(false) });
    talk.up();
    talk.says(chat::Input::Say { text: "check".into(), files: vec![] });
    talk.heard();

    // 1. Initial `tool_call` has bare title `"Run"` and empty `rawInput`, then `tool_call_update` brings `rawInput.command`
    // without a new `"title"` field.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "run-1",
        "title": "Run",
        "kind": "execute",
        "status": "pending",
        "rawInput": {}
    }));
    let first = talk.heard();
    assert!(
        first.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "run-1" && title == "Run")),
        "initial event should be ToolBegan(Run): {first:?}"
    );

    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "run-1",
        "status": "in_progress",
        "rawInput": {"command": "git status -sb"}
    }));
    let mid = talk.heard();
    assert!(
        mid.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, title, .. } if id == "run-1" && title == "git status -sb")),
        "in_progress update with rawInput.command should upgrade title from Run to git status -sb: {mid:?}"
    );

    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "run-1",
        "status": "completed",
        "rawOutput": {"stdout": "## main\n", "exitCode": 0}
    }));
    let end = talk.heard();
    assert!(
        end.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, title, ok: true, .. } if id == "run-1" && title == "git status -sb")),
        "completed ToolEnded should carry upgraded title git status -sb: {end:?}"
    );

    // 2. Placeholder `"Terminal"` whose failed update puts the raw input JSON `{"command": "..."}` into `content`:
    // the title upgrades to the command and the raw JSON is not printed as `Detail::Output`.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "term-1",
        "title": "Terminal",
        "kind": "execute",
        "status": "pending",
        "rawInput": {}
    }));
    talk.heard();

    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "term-1",
        "status": "failed",
        "content": [
            {
                "type": "content",
                "content": {
                    "type": "text",
                    "text": "{\"command\": \"python3 -c 'import sys; sys.exit(1)'\"}"
                }
            }
        ]
    }));
    let term_end = talk.heard();
    assert!(
        term_end.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, title, ok: false, details, .. }
            if id == "term-1"
                && title == "python3 -c 'import sys; sys.exit(1)'"
                && !details.iter().any(|d| matches!(d, Detail::Output(line) if line.contains("\"command\""))))),
        "failed Terminal should upgrade title from echoed JSON and omit raw command JSON from details: {term_end:?}"
    );
}
