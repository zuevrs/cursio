//! A fork that was made and could not be gone back to keeps the settings that the agent told in the answer to `session/fork` (`build229_switch_random_walks`: the
//! random walks forked a Thread from a message and the new Thread's model chip opened nothing). The refused `session/load` brought the chat up in the fork with
//! a bare session id, `learn_settings` took that for the agent saying it has no settings, and the window was told `Settings` with no items.

use super::*;

#[test]
fn a_fork_that_cannot_be_gone_back_to_keeps_the_settings_that_the_agent_told_with_the_fork() {
    let mut talk = Talk::new(Options { fork: Some("sess-9".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"fork": {}}}));
    let model = json!({"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "sol",
        "options": [{"value": "sol", "name": "Sol"}, {"value": "sol-ultra", "name": "Sol Ultra"}]});
    let asked = talk.sent[1]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "sess-10", "configOptions": [model]}}));
    let load = talk.sent[2]["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": load, "error": {"code": -32603, "message": "ACP session not found: sess-10"}}));
    let told = talk.heard();
    let last = told.iter().rev().find_map(|event| match event {
        chat::Event::Settings { items } => Some(items),
        _ => None,
    });
    assert!(last.is_some_and(|items| items.iter().any(|item| item.id == "model" && item.current == "sol")), "the model is still told: {told:?}");
}
