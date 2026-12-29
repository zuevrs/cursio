//! The word `notify` of the tool `agent_start` (`cursio agent start --notify`): when a helper wakes the Manager that started it. The command and the server hold
//! the rule (`control/notify_start_tests.rs`, `server_wake_mode_tests.rs`); here only what the tool hands on and what its list says.

use super::*;

fn start(given: Value) -> Result<Call, String> {
    comes_to("agent_start", given, &Options::default())
}

#[test]
fn the_tool_hands_the_word_to_the_command_after_the_prompt_and_says_nothing_when_it_is_left_out() {
    assert_eq!(
        start(json!({ "command": "claude", "prompt": "go", "notify": "stuck" })).unwrap().argv,
        words(&["agent", "start", "--prompt", "go", "--notify", "stuck", "--", "claude"])
    );
    assert_eq!(
        start(json!({ "command": "codex", "name": "n", "notify": "off" })).unwrap().argv,
        words(&["agent", "start", "--name", "n", "--notify", "off", "--", "codex"])
    );
    assert_eq!(argv("agent_start", json!({ "command": "claude" })), words(&["agent", "start", "--", "claude"]), "a Manager that says nothing gets what it always got");
    assert_eq!(argv("agent_start", json!({ "command": "claude", "notify": "" })), words(&["agent", "start", "--", "claude"]), "an empty word is no word");
}

#[test]
fn the_list_says_the_three_words_in_the_text_of_the_argument_and_the_tools_own_text_stays_as_it_was() {
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    let schema = tool.listed();
    let words = schema["inputSchema"]["properties"]["notify"]["description"].as_str().unwrap_or_default();
    for word in ["`end`", "`stuck`", "`off`"] {
        assert!(words.contains(word), "the argument does not say {word}: {words}");
    }
    assert!(words.contains("still sees every end"), "it must be told that this is not the person's silence: {words}");
    assert!(tool.about.len() <= MOST_ABOUT, "the tool's own text holds {} bytes", tool.about.len());
}
