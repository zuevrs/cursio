use super::*;

#[test]
fn offered_model_is_selected_via_set_config_option_after_session_new_and_before_first_prompt() {
    super::super::options::remember_parsed_model(Some("claude-opus-4-1".into()));
    let mut talk = Talk::new(Options {
        prompt: Some("check the build".into()),
        ..chatty()
    });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": PROTOCOL,
            "agentInfo": { "name": "claude", "title": "Claude Code" }
        }
    }));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": {
            "sessionId": "sess-1",
            "configOptions": [{
                "id": "model",
                "name": "Model",
                "category": "model",
                "type": "select",
                "currentValue": "claude-sonnet-4-5",
                "options": [
                    { "value": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5" },
                    { "value": "claude-opus-4-1", "name": "Claude Opus 4.1" }
                ]
            }]
        }
    }));

    // Must send session/set_config_option (configId: "model") BEFORE session/prompt.
    assert_eq!(talk.sent[2]["method"], "session/set_config_option");
    assert_eq!(
        talk.sent[2]["params"],
        json!({
            "sessionId": "sess-1",
            "configId": "model",
            "value": "claude-opus-4-1"
        })
    );
    assert_eq!(talk.sent[3]["method"], "session/prompt");
}

#[test]
fn unoffered_model_refuses_with_the_agents_offered_list_and_never_starts_a_turn() {
    super::super::options::remember_parsed_model(Some("gpt-99-nonexistent".into()));
    let mut talk = Talk::new(Options {
        prompt: Some("check the build".into()),
        ..chatty()
    });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": PROTOCOL,
            "agentInfo": { "name": "claude", "title": "Claude Code" }
        }
    }));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "result": {
            "sessionId": "sess-1",
            "configOptions": [{
                "id": "model",
                "name": "Model",
                "category": "model",
                "type": "select",
                "currentValue": "claude-sonnet-4-5",
                "options": [
                    { "value": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5" },
                    { "value": "claude-opus-4-1", "name": "Claude Opus 4.1" }
                ]
            }]
        }
    }));

    // Only initialize and session/new were sent; neither session/set_config_option nor session/prompt is sent.
    assert_eq!(talk.sent.len(), 2, "unexpected requests after model refusal: {:?}", talk.sent);
    assert_eq!(talk.exit, Some(1));
    assert!(
        talk.screen.contains("model `gpt-99-nonexistent` is not offered by Claude Code (offered: claude-sonnet-4-5, claude-opus-4-1)"),
        "screen: {}",
        talk.screen
    );
    assert!(
        talk.told.iter().any(|t| t.state == Some(AgentState::Error)
            && t.message.as_deref() == Some("model `gpt-99-nonexistent` is not offered by Claude Code (offered: claude-sonnet-4-5, claude-opus-4-1)")),
        "told: {:?}",
        talk.told
    );
}

#[test]
fn parse_args_reads_model_and_rejects_empty_model() {
    let args: Vec<String> = ["--model", "claude-opus-4-1", "--", "claude"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let _parsed = parse_args(&args, false, false, 80).unwrap();
    assert_eq!(super::super::options::take_parsed_model().as_deref(), Some("claude-opus-4-1"));

    let bad: Vec<String> = ["--model", "   ", "--", "claude"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert!(parse_args(&bad, false, false, 80).is_err());
}
