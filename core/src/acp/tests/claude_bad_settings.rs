//! The start that Claude Code's adapter refuses because a settings file of its own is invalid, as 0.115.1 said it on a real run (a `settings.json` with `permissions.deny` written as a string):
//! `initialize` was answered with its capabilities and no way to sign in, and nine seconds later `session/new` was answered with an error (`-32603`, `data.settingsErrors`) whose message names the
//! file, the key in it and the fix. A person can act on those three, so the Thread says the agent's own sentence, and it does not ask for the session again with fewer tool servers: the same words
//! would come back after the same wait. The home folder of the run is `/Users/user` here, as the recorded wires have it.

use super::*;

const FILE: &str = "/Users/user/.claude/settings.json";

/// What the real adapter answered to `initialize`: the capabilities that a Thread reads, and no way to sign in.
fn initialize_answer() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentCapabilities": {
            "_meta": {"claudeCode": {"promptQueueing": true}, "authStatus": {}},
            "promptCapabilities": {"image": true, "embeddedContext": true},
            "mcpCapabilities": {"http": true, "sse": true, "acp": true},
            "auth": {"logout": {}, "status": {}},
            "providers": {},
            "loadSession": true,
            "sessionCapabilities": {
                "additionalDirectories": {}, "close": {}, "delete": {}, "fork": {}, "list": {}, "options": {}, "resume": {}, "status": {},
                "systemPrompt": {"mode": {"override": {}}}, "title": {}
            }
        },
        "agentInfo": {"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.115.1"},
        "authMethods": [],
        "_meta": {"sessionRead": {"supported": true}, "steering": {"supported": true}}
    }})
}

/// What it answered to the request that begins the session, as it came: the message and, in `data`, the list of what is wrong and where. `listed` leaves the list out, for the same words with no list.
fn refusal(id: u64, listed: bool) -> Value {
    let message = format!(
        "Internal error: Claude Code skipped the invalid settings file {FILE} (permissions.deny: Expected array, but received string), so its permission rules, sandbox settings and hooks would not apply. Fix the file and start the session again."
    );
    let mut error = json!({"code": -32603, "message": message});
    if listed {
        error["data"] = json!({"settingsErrors": [{"file": FILE, "path": "permissions.deny", "message": "Expected array, but received string"}]});
    }
    json!({"jsonrpc": "2.0", "id": id, "error": error})
}

/// A Thread of Claude Code with the tools of the window and one tool server of the person's own, as the window starts it.
fn claude(resume: Option<&str>) -> Options {
    Options {
        command: vec!["/opt/fake/claude-agent-acp".to_string(), "--acp".to_string()],
        tools: crate::config::ChatTools::Panes,
        mcp_servers: vec![cursio_server(&["mcp"]), McpServerSpec { name: "docs".into(), command: "/opt/docs/docs-mcp".into(), args: Vec::new(), env: Vec::new() }],
        resume: resume.map(str::to_string),
        ..chatty()
    }
}

/// The names of the tool servers in the request that was sent at `place`.
fn servers_named(talk: &Talk, place: usize) -> Vec<String> {
    talk.sent[place]["params"]["mcpServers"].as_array().expect("a list of tool servers").iter().filter_map(|server| server["name"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_refusal_for_an_invalid_settings_file_ends_the_start_with_the_agents_own_sentence_naming_the_file_the_key_and_the_fix() {
    let mut talk = Talk::new(claude(None));
    talk.ev(Ev::Start);
    talk.hears(initialize_answer());
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    talk.hears(refusal(2, true));
    let told = talk.heard();
    let failures: Vec<String> = notes(&told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
    assert_eq!(failures.len(), 1, "one failure is told: {told:?}");
    let said = &failures[0];
    for part in [FILE, "permissions.deny", "Expected array, but received string", "Fix the file and start the session again"] {
        assert!(said.contains(part), "the Thread says {part:?}: {said}");
    }
    assert!(said.starts_with("Claude Code skipped the invalid settings file"), "the agent's sentence leads, and not the name of the code that it came with: {said}");
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert!(talk.plain().contains("Claude Code skipped the invalid settings file"), "a Terminal form says it too: {}", talk.plain());
    assert!(talk.told.iter().any(|told| told.message.as_deref() == Some(said.as_str())), "and so does the state of the Thread: {:?}", talk.told.iter().map(|told| told.message.clone()).collect::<Vec<_>>());
}

#[test]
fn the_start_is_not_asked_for_again_with_fewer_tool_servers_for_a_settings_file_that_is_invalid() {
    let mut talk = Talk::new(claude(None));
    talk.ev(Ev::Start);
    talk.hears(initialize_answer());
    assert_eq!(servers_named(&talk, 1), ["cursio", "docs"], "the request carried the tools of the window and the person's own");
    talk.hears(refusal(2, true));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"], "the same words would come back after the same wait, with the person's server given up for nothing");
}

#[test]
fn the_same_words_with_no_list_of_files_are_still_taken_for_a_tool_server_that_failed() {
    let mut talk = Talk::new(claude(None));
    talk.ev(Ev::Start);
    talk.hears(initialize_answer());
    talk.hears(refusal(2, false));
    // What the agent does not mark as a file of its own is asked for again without the person's servers, as it always was: it is the list in `data` that decides, and not the words.
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/new"]);
    assert_eq!(servers_named(&talk, 2), ["cursio"]);
}

#[test]
fn a_saved_thread_that_the_agent_refuses_for_the_same_file_is_not_gone_back_to_again_either() {
    let mut talk = Talk::new(claude(Some("s0")));
    talk.ev(Ev::Start);
    talk.hears(initialize_answer());
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    talk.hears(refusal(2, true));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "no second request for a session that is refused for a file that nobody has mended");
    let told = talk.heard();
    assert!(notes(&told).iter().any(|(text, bad)| *bad && text.contains(FILE) && text.contains("permissions.deny")), "{told:?}");
}
