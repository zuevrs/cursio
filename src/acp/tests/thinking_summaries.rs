//! The switch `Thinking summaries` as the Thread of Claude Code carries it (`thinking_summaries`, `Engine::asks_thinking_summaries_by`): while it is on, every request that begins a session or goes back to one
//! says `thinking: {type: adaptive, display: summarized}` in `_meta.claudeCode.options`, so that the adapter streams the text of each thought, and off, or where nobody told the engine, the request is as it was.
//! The key is put beside the delivery keys that the request may carry already (`claude_delivery`), never in their place, and no other agent is told. The adapter is a stand-in: no test here starts a real agent.

use super::*;

/// What a Thread of the agent `name` sends to begin a session, in each of the four ways, as `claude_delivery` reads them. `summaries` is what the engine was told about the switch (`None`: nothing, as an
/// engine that `cursio acp` made no hook for) and `argv` whether it was told that the adapter runs the program that Cursio found for it.
fn the_four_requests(name: &str, summaries: Option<bool>, argv: bool) -> Vec<(&'static str, Value)> {
    let thread = || Options { name: Some(name.into()), ..chatty() };
    let mut sent = Vec::new();
    for (method, options, capabilities) in [
        ("session/new", thread(), json!({"loadSession": true})),
        ("session/fork", Options { fork: Some("source".into()), ..thread() }, json!({"sessionCapabilities": {"fork": {}}})),
        ("session/load", Options { resume: Some("old".into()), ..thread() }, json!({"loadSession": true})),
        ("session/resume", Options { resume: Some("old".into()), ..thread() }, json!({"sessionCapabilities": {"resume": {}}})),
    ] {
        let mut talk = Talk::new(options);
        match summaries {
            Some(true) => talk.engine.asks_thinking_summaries_by(|| true),
            Some(false) => talk.engine.asks_thinking_summaries_by(|| false),
            None => {}
        }
        if argv {
            talk.engine.delivers_by_argv();
        }
        up_with(&mut talk, capabilities);
        let request = talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods())).clone();
        sent.push((method, request));
    }
    sent
}

/// The option as the adapter reads it, written out here and not taken from the code, so that a change of a word of it fails.
fn summarized() -> Value {
    json!({"type": "adaptive", "display": "summarized"})
}

#[test]
fn a_claude_thread_asks_for_summaries_in_all_four_requests_while_the_switch_is_on() {
    let requests = the_four_requests("claude", Some(true), false);
    assert_eq!(requests.iter().map(|(method, _)| *method).collect::<Vec<_>>(), ["session/new", "session/fork", "session/load", "session/resume"]);
    for (method, request) in &requests {
        // The one key under `_meta`: nothing else of the Thread's is added to it by the switch.
        assert_eq!(request["params"]["_meta"], json!({"claudeCode": {"options": {"thinking": summarized()}}}), "{method}: {request}");
    }
}

#[test]
fn the_request_carries_no_key_for_it_when_the_switch_is_off_or_nobody_told_the_engine() {
    for summaries in [Some(false), None] {
        for (method, request) in the_four_requests("claude", summaries, false) {
            assert!(request["params"].get("_meta").is_none(), "{summaries:?}, {method}: {request}");
            assert!(!request.to_string().contains("thinking"), "{summaries:?}, {method}: {request}");
        }
    }
}

#[test]
fn the_key_is_put_beside_the_delivery_keys_and_never_in_their_place() {
    for (method, request) in the_four_requests("claude", Some(true), true) {
        assert_eq!(
            request["params"]["_meta"],
            json!({"claudeCode": {"options": {"mcpServersDelivery": "argv", "settingsDelivery": "argv", "thinking": summarized()}}}),
            "{method}: {request}"
        );
    }
    // And the delivery keys are what they were where the switch is off: the new key is the only thing that the switch adds.
    for (method, request) in the_four_requests("claude", Some(false), true) {
        assert_eq!(request["params"]["_meta"], json!({"claudeCode": {"options": {"mcpServersDelivery": "argv", "settingsDelivery": "argv"}}}), "{method}: {request}");
    }
}

#[test]
fn what_a_session_request_said_before_stays_where_the_key_is_added() {
    let (_, new) = the_four_requests("claude", Some(true), false).remove(0);
    assert!(new["params"]["cwd"].is_string() && new["params"]["mcpServers"].is_array(), "{new}");
    let (_, plain) = the_four_requests("claude", Some(false), false).remove(0);
    let mut without = new["params"].clone();
    without.as_object_mut().expect("params").remove("_meta");
    assert_eq!(without, plain["params"], "the request is the same with the key taken out");
}

#[test]
fn no_other_agent_is_asked_for_summaries_whatever_the_switch_says() {
    // The switch is Claude Code's: the engine does not take it for the word of every agent.
    for name in ["codex", "omp", "opencode", "cursor", "gemini", "pi"] {
        for (method, request) in the_four_requests(name, Some(true), true) {
            assert!(request["params"].get("_meta").is_none(), "{name}, {method}: {request}");
            assert!(!request.to_string().contains("thinking"), "{name}, {method}: {request}");
        }
    }
}
