//! The name that a Thread calls its agent by (`fix176_thread_across_agents`, t6): the card's own wherever a card knows the agent, however the adapter
//! words itself in `initialize` (`codex-acp` with a version, `Claude Agent 0.99.0`). What the Thread is called by is every label that the window shows for
//! it: the head over its rows, the side card's line, the notes that say which agent went on. Before this the name that an adapter gave itself, with its
//! version, was what a Thread that was started with no `--name` said (the side card's engine is such a Thread), so `Ask on the side` said `Codex 0.121.0`
//! where the Thread said `Codex`.
//!
//! Each adapter says what its recorded wire says (`vendors/traces/*`): a name, a title and a version, or a name only.

use super::*;

/// The program that starts each agent, and what its adapter says of itself in `initialize`.
fn adapters() -> Vec<(Vec<&'static str>, Value)> {
    vec![
        (vec!["claude-agent-acp"], json!({"name": "@agentclientprotocol/claude-agent-acp", "title": "Claude Agent", "version": "0.99.0"})),
        (vec!["claude-agent-acp"], json!({"name": "claude-agent-acp"})),
        (vec!["codex-acp"], json!({"name": "codex-acp", "title": "Codex", "version": "0.121.0"})),
        (vec!["pi-acp"], json!({"name": "pi-acp", "title": "Pi", "version": "0.73.1"})),
        (vec!["opencode", "acp"], json!({"name": "opencode", "title": "OpenCode", "version": "1.2.15"})),
        (vec!["cursor-agent", "acp"], json!({"name": "cursor-agent", "title": "Cursor Agent", "version": "0.50.0"})),
        (vec!["omp", "acp"], json!({"name": "omp", "title": "omp", "version": "18.6.1"})),
        (vec!["gemini", "--experimental-acp"], json!({"name": "gemini", "title": "Gemini CLI", "version": "0.4.1"})),
        (vec!["dsh", "acp"], json!({"name": "@deepseek-ai/dsh-acp", "title": "DSH ACP Agent", "version": "0.0.1"})),
    ]
}

/// What the Thread is told its agent is called, once the agent is up, for a line that began with `command` and `name` (the `--name` of the line).
fn who_of(command: &[&str], name: Option<&str>, info: &Value) -> String {
    let options = Options { command: command.iter().map(|word| word.to_string()).collect(), name: name.map(str::to_string), ..chatty() };
    let mut talk = Talk::new(options);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": info, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard()
        .into_iter()
        .find_map(|event| match event {
            chat::Event::Hello { who, ready: true, .. } => Some(who),
            _ => None,
        })
        .expect("the Thread is told who the agent is, once it is ready")
}

#[test]
fn a_thread_with_no_name_on_its_line_calls_each_agent_by_its_card_not_by_its_adapter() {
    for (command, info) in adapters() {
        let words: Vec<String> = command.iter().map(|word| word.to_string()).collect();
        let card = crate::vendors::acp_vendor(&words, "", false).unwrap_or_else(|| panic!("a card knows {command:?}"));
        let who = who_of(&command, None, &info);
        assert_eq!(who, card.display_name, "{command:?} said {info}: the Thread is with {who}, and the card's name is {}", card.display_name);
        assert_eq!(crate::vendors::by_name(&who), Some(card.id), "and the name is still one that finds the card");
    }
}

#[test]
fn the_name_on_the_line_is_the_name_whatever_the_adapter_says() {
    // A Thread that was begun with `--name` (every one that the window starts) is called what the person or the catalogue named it.
    for (command, info) in adapters() {
        assert_eq!(who_of(&command, Some("My own name"), &info), "My own name", "{command:?}");
    }
}

#[test]
fn an_agent_no_card_knows_is_called_what_it_says_with_its_version() {
    // A stand-in or an adapter of one's own: nothing to take its name from but its own words.
    let who = who_of(&["/opt/fake/agent"], None, &json!({"name": "fake", "title": "Fake Agent", "version": "1.2"}));
    assert_eq!(who, "Fake Agent 1.2");
}
