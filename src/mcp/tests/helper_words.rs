//! The tool that starts an agent says "helper" of what it started, as the window does (b338, fix98 p3). b318 (fix95 p3) mended "child panes" and
//! "orchestration caps" in the list of tools and pinned those two phrases (`old_words.rs`); `agent_start` still said "the child shows in this pane's
//! subagent bar", for the word that was looked for was "child pane". The key `child_panes` of the answer of `pane_whoami` is the machinery and stays.

use super::*;

/// Every piece of text that a client lists for a tool, as an agent reads it: the description, and the description of each argument.
fn texts_of(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| texts_of(item, out)),
        Value::Object(map) => map.values().for_each(|item| texts_of(item, out)),
        _ => {}
    }
}

#[test]
fn agent_start_calls_the_agent_it_starts_a_helper() {
    let tools = all_tools(&Options::default());
    let start = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    // Mended to the new fact (b5039): the text stopped saying where the helper's answer is read (`pane_read` says it), so the sentence ends after `needs input`; the words
    // that name the helper, its subagent bar and its wake are what this holds, as before.
    assert!(
        start.about.contains("Unlike `pane_spawn`, the helper shows in this pane's subagent bar, wakes this pane when it ends or needs input."),
        "{}",
        start.about
    );
}

#[test]
fn no_tool_of_the_list_says_child_of_what_an_agent_started() {
    let every = Options { groups: Group::ALL.to_vec(), ..Options::default() };
    let tools = all_tools(&every);
    assert!(tools.len() > 40, "the list is the whole list: {} tools", tools.len());
    for tool in &tools {
        let mut texts = Vec::new();
        texts_of(&tool.listed(), &mut texts);
        for text in texts {
            let lower = text.to_lowercase().replace("child_panes", "");
            assert!(!lower.contains("child"), "{} still says child: {text}", tool.name);
        }
    }
}
