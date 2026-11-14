//! The paragraph that tells an agent where it runs (b1544): what an agent says in `initialize` that decides whether it is given one, the words
//! for Claude Code and Codex at each level of Cursio's tools, and the four requests that carry it as `systemPrompt` in the mode `append`.
//!
//! The two shapes an agent advertises are the real adapters' own: `claude-agent-acp` 0.102.0 says `{"mode":{"override":{}}}` and `codex-acp`
//! 2.6.0 says `{}`. No test here starts a real agent.

use super::*;
use crate::acp::system_paragraph::advertised;

/// What `claude-agent-acp` 0.102.0 says in `sessionCapabilities`: it takes the field in `append` and in `override`.
fn claude_says() -> Value {
    json!({"mode": {"override": {}}})
}

/// What `codex-acp` 2.6.0 says: the field is there and has no member.
fn codex_says() -> Value {
    json!({})
}

#[test]
fn an_agent_advertises_a_system_prompt_with_an_object_and_with_nothing_else() {
    let said = |capabilities: Value| advertised(&capabilities);
    // The two shapes of the real adapters, and an object that has other members.
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": claude_says()}})), "Claude Code's adapter");
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": codex_says()}})), "Codex's adapter");
    assert!(said(json!({"sessionCapabilities": {"systemPrompt": {"mode": {}, "later": 1}}})), "an object with members of a later version");
    // What is not plainly a yes is a no: a request that carries the field to an agent that cannot apply it fails the session.
    for (what, capabilities) in [
        ("null", json!({"sessionCapabilities": {"systemPrompt": null}})),
        ("a string", json!({"sessionCapabilities": {"systemPrompt": "yes"}})),
        ("an array", json!({"sessionCapabilities": {"systemPrompt": [{}]}})),
        ("a number", json!({"sessionCapabilities": {"systemPrompt": 1}})),
        ("a switch that is on", json!({"sessionCapabilities": {"systemPrompt": true}})),
        ("no field", json!({"sessionCapabilities": {"resume": {}}})),
        ("an empty list of capabilities", json!({"sessionCapabilities": {}})),
        ("sessionCapabilities that is not an object", json!({"sessionCapabilities": "systemPrompt"})),
        ("sessionCapabilities that is null", json!({"sessionCapabilities": null})),
        ("no sessionCapabilities", json!({"loadSession": true})),
        ("nothing at all", json!({})),
        ("capabilities that are null", Value::Null),
        ("capabilities that are a string", json!("systemPrompt")),
        ("capabilities that are an array", json!([{"sessionCapabilities": {"systemPrompt": {}}}])),
    ] {
        assert!(!said(capabilities.clone()), "{what}: {capabilities}");
    }
}
