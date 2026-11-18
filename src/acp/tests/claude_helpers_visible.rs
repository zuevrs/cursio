//! A helper of Claude Code (its `Task` tool) is seen while it works (`fix185` t1, b737; the study `research28`).
//!
//! The adapter (`claude-agent-acp` 0.99.0, `acp-subagents.js` lines 4 to 15 of the copy that was read for `fix137`) picks the
//! way that it shows a helper from what the client says in `initialize`: with an object `capabilities.subagents` it takes the form of the RFD (a
//! launch call that is hidden, `subagent_update`, `session_message`), of which only `subagent_update` is read (b1518, `engine::subagent_update`: the card of
//! the helper and its place in the roster; the launch call and the words of the helper are not), so the helper's task and words are not on the screen;
//! without it the adapter streams the older form, where each call that the helper makes is a call of its own, stamped with the id of the `Task`
//! call (`_meta.claudeCode.parentToolUseId`), which `child.rs` has always read. So the card of Claude Code does not say `subagents`
//! (`VendorAcpQuirks::says_subagents`), and every other agent is told what it was told before.

use super::*;

/// The program of Claude Code's adapter as a Thread starts it, and the other spellings of it that a person may have in the config.
fn claude_commands() -> Vec<Vec<String>> {
    let words = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    vec![
        words("npx -y @agentclientprotocol/claude-agent-acp"),
        words("npx -y @agentclientprotocol/claude-agent-acp@0.99.0"),
        words("/opt/fake/claude-agent-acp --acp"),
        words("claude-code-acp"),
    ]
}

/// What a Thread with this program says of the client in `initialize`.
fn said_of_the_client(command: Vec<String>) -> Value {
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.sent[0]["params"]["clientCapabilities"].clone()
}

#[test]
fn a_thread_with_claude_code_does_not_say_that_the_client_takes_subagents() {
    for command in claude_commands() {
        let said = said_of_the_client(command.clone());
        assert!(said.get("subagents").is_none(), "{command:?} is told of subagents: {said}");
        assert!(said["_meta"].get("subagents").is_none(), "{command:?} is told of subagents in `_meta`: {said}");
        // What else is said stays said: the adapter reads each of them, and only this one chooses the form of a helper.
        assert_eq!(said["fs"], json!({"readTextFile": false, "writeTextFile": false}), "{command:?}");
        assert_eq!(said["terminal"], json!(false), "{command:?}");
        assert_eq!(said["session"]["configOptions"]["boolean"], json!({}), "{command:?}");
        assert_eq!(said["_meta"]["parameterizedModelPicker"], json!(true), "{command:?}");
        assert_eq!(said["elicitation"], json!({"form": {}, "url": {}}), "{command:?}: a Thread is asked questions, so it says that it takes them");
    }
}

#[test]
fn every_other_agent_is_told_that_the_client_takes_subagents_as_before() {
    let words = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    for command in [
        words("/opt/fake/agent --acp"),
        words("codex-acp"),
        words("npx -y @zed-industries/codex-acp"),
        words("cursor-agent acp"),
        words("opencode acp"),
        words("pi-acp"),
        words("omp acp"),
        words("dsh --acp"),
        words("gemini --acp"),
    ] {
        let said = said_of_the_client(command.clone());
        assert_eq!(said["subagents"], json!({}), "{command:?}");
        assert_eq!(said["_meta"]["subagents"], json!(true), "{command:?}");
    }
}

#[test]
fn a_helper_of_claude_code_is_on_the_screen_while_it_works_in_the_older_form_that_the_adapter_then_streams() {
    let mut talk = Talk::new(Options { command: claude_commands().remove(0), ..chatty() });
    talk.up();
    talk.says(chat::Input::Say { text: "look at the tests".into(), files: Vec::new() });
    talk.heard();
    // The `Task` call and what its helper does, as 0.99.0 streams them to a client that did not say `subagents`: the helper's calls carry the id of
    // the `Task` call, and the `Task` call is not ended while they come.
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "toolu_task", "title": "Task", "kind": "other", "status": "in_progress",
        "rawInput": {"description": "Read the tests", "prompt": "Read the tests and say what they check", "subagent_type": "general-purpose"},
        "_meta": {"claudeCode": {"toolName": "Task"}},
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "toolu_read", "title": "Read src/lib.rs", "kind": "read", "status": "in_progress",
        "rawInput": {"file_path": "/work/project/src/lib.rs"},
        "_meta": {"claudeCode": {"toolName": "Read", "parentToolUseId": "toolu_task"}},
    }));
    let told = talk.heard();
    let began: Vec<(&str, Option<&str>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { id, parent, .. } => Some((id.as_str(), parent.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(began, [("toolu_task", None), ("toolu_read", Some("toolu_task"))], "the helper's call is a step of the Task call, told while the Task runs: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "toolu_task")), "{told:?}");
}

#[test]
fn the_recorded_handshake_of_claude_code_keeps_what_it_said_and_the_player_refuses_an_engine_that_says_what_its_card_keeps_back() {
    use super::cassette::Cassette;
    let wire = Cassette::load("claude-0.99.0-handshake");
    // The recording is a fact about what was said then, and it was said: the pin is mended, the wire is not touched.
    assert!(wire.lines[0].text.contains(r#""subagents":{}"#), "{}", wire.lines[0].text);
    wire.heard();
    // An engine whose card does say `subagents` plays the same wire with two keys that the card of Claude Code does not say.
    let mut other = Talk::new(Options { command: vec!["/opt/fake/codex-acp".into(), "--acp".into()], cwd: PathBuf::from("/tmp/work"), ..chatty() });
    let why = wire.try_play(&mut other).expect_err("an engine that says subagents to Claude Code's wire");
    assert!(why.contains("the engine says") && why.contains("subagents") && why.contains("that the wire does not have"), "{why}");
}
