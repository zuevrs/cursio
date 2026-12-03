//! How the Thread of Claude Code says that its program is given the MCP servers and the settings of a session: where Cursio handed the adapter the person's own
//! `claude` (`cli::own_program_env`), every request that begins a session or goes back to one says `mcpServersDelivery` and `settingsDelivery` are `"argv"`, so that a move of
//! the adapter to a version that sends both over stdin to every program (0.114.0, #1741) changes nothing for a `claude` that refuses stdin. A program that the person named
//! themselves, and every other agent, is told nothing. The adapter and the program are stand-ins: no test here starts a real agent.

use super::*;

/// What a Thread of the agent `name` sends to begin a session, in each of the four ways: `session/new`, `session/fork`, `session/load` and `session/resume`. `argv` says
/// whether the engine was told that the adapter runs the program that Cursio found for it (`Engine::delivers_by_argv`, which `cli::run` does).
fn the_four_requests(name: &str, argv: bool) -> Vec<(&'static str, Value)> {
    let thread = || Options { name: Some(name.into()), ..chatty() };
    let mut sent = Vec::new();
    for (method, options, capabilities) in [
        ("session/new", thread(), json!({"loadSession": true})),
        ("session/fork", Options { fork: Some("source".into()), ..thread() }, json!({"sessionCapabilities": {"fork": {}}})),
        ("session/load", Options { resume: Some("old".into()), ..thread() }, json!({"loadSession": true})),
        ("session/resume", Options { resume: Some("old".into()), ..thread() }, json!({"sessionCapabilities": {"resume": {}}})),
    ] {
        let mut talk = Talk::new(options);
        if argv {
            talk.engine.delivers_by_argv();
        }
        up_with(&mut talk, capabilities);
        let request = talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods())).clone();
        sent.push((method, request));
    }
    sent
}

#[test]
fn a_claude_thread_that_runs_the_program_cursio_found_asks_for_flags_in_all_four_requests() {
    let requests = the_four_requests("claude", true);
    assert_eq!(requests.iter().map(|(method, _)| *method).collect::<Vec<_>>(), ["session/new", "session/fork", "session/load", "session/resume"]);
    for (method, request) in &requests {
        // Both keys, as the words the adapter reads, and nothing else under `_meta`: the one-off session's `tools` is not the Thread's.
        assert_eq!(
            request["params"]["_meta"],
            json!({"claudeCode": {"options": {"mcpServersDelivery": "argv", "settingsDelivery": "argv"}}}),
            "{method}: {request}"
        );
    }
}

#[test]
fn what_a_session_request_said_before_stays_where_the_keys_are_added() {
    // The keys are put beside what is there (`cwd`, the servers, the paragraph that tells where the agent runs), never in its place.
    let (_, new) = the_four_requests("claude", true).remove(0);
    assert!(new["params"]["cwd"].is_string() && new["params"]["mcpServers"].is_array(), "{new}");
    let (_, plain) = the_four_requests("claude", false).remove(0);
    let mut without = new["params"].clone();
    without.as_object_mut().expect("params").remove("_meta");
    assert_eq!(without, plain["params"], "the request is the same with the keys taken out");
}

#[test]
fn a_claude_thread_that_runs_a_program_the_person_named_says_nothing_of_how_it_is_given_things() {
    // The person set `CLAUDE_CODE_EXECUTABLE` (or no `claude` was found): `cli::run` does not tell the engine, and the adapter's own rule stands.
    for (method, request) in the_four_requests("claude", false) {
        assert!(request["params"].get("_meta").is_none(), "{method}: {request}");
    }
}

#[test]
fn no_other_agents_requests_name_claude_code_whatever_the_engine_was_told() {
    // Only the start of the adapter of Claude Code tells the engine; the engine does not take that alone for the word of every agent.
    for name in ["codex", "omp", "opencode", "cursor", "gemini", "pi"] {
        for (method, request) in the_four_requests(name, true) {
            assert!(request["params"].get("_meta").is_none(), "{name}, {method}: {request}");
            assert!(!request.to_string().contains("claudeCode"), "{name}, {method}: {request}");
        }
    }
}

#[test]
fn the_hidden_one_off_session_asks_for_its_tools_alone() {
    // `Scribe` (`write.rs`) makes its own session with `options.tools` only: this change is the Thread's, not its.
    assert_eq!(crate::vendors::VendorId::Claude.spec().acp_quirks.one_off_session_meta(), Some(json!({"claudeCode": {"options": {"tools": []}}})));
}
