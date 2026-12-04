//! The word `tab` of the tool `agent_start` (`cursio agent start --tab`): the person asked for this agent as a tab of its own, not as a helper of the agent that starts it. The
//! command and the server hold the rule (`control/tab_start_tests.rs`, `server_tab_start_tests.rs`); here only what the tool hands on, what it refuses, and what its list says.

use super::*;

fn start(given: Value) -> Result<Call, String> {
    comes_to("agent_start", given, &Options::default())
}

#[test]
fn the_tool_hands_the_word_to_the_command_and_says_nothing_when_it_is_left_out_or_false() {
    assert_eq!(
        start(json!({ "command": "claude", "prompt": "go", "tab": true })).unwrap().argv,
        words(&["agent", "start", "--tab", "--prompt", "go", "--", "claude"])
    );
    assert_eq!(argv("agent_start", json!({ "command": "claude" })), words(&["agent", "start", "--", "claude"]), "a Manager that says nothing gets what it always got");
    assert_eq!(argv("agent_start", json!({ "command": "claude", "tab": false })), words(&["agent", "start", "--", "claude"]), "false is no word");
}

#[test]
fn several_helpers_are_helpers_and_a_tab_is_not_asked_beside_their_list() {
    let fake = Fake::saying("11");
    let answer = call_tool(&server(&Options::default(), &fake), "agent_start", json!({ "tab": true, "helpers": [{ "command": "claude", "prompt": "go" }] }));
    assert!(answer["result"]["isError"].as_bool().expect("a result says whether it is an error"), "{answer}");
    let text = text_of(&answer);
    assert!(text.contains("`tab`") && text.contains("`helpers`"), "{text}");
    assert!(fake.calls().is_empty(), "no start was made");
}

#[test]
fn the_list_says_what_the_argument_is_for_and_the_tools_own_text_stays_as_it_was() {
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    let schema = tool.listed();
    let words = schema["inputSchema"]["properties"]["tab"]["description"].as_str().unwrap_or_default();
    assert!(words.contains("asked for this agent as a tab") && words.contains("not as your helper"), "{words}");
    assert!(words.contains("your limits hold"), "it must be told that the limits still count: {words}");
    assert!(tool.about.len() <= MOST_ABOUT, "the tool's own text holds {} bytes", tool.about.len());
}
