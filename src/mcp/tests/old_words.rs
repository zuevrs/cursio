//! The list of tools says "helpers" and "the cap on agents each", never the older "child panes" and "orchestration caps" (b318, fix95 p3): the window
//! calls an agent that another started a helper, and the setting that limits how many one may have at work is called Workers per agent. What does not
//! change is the machinery: the names of the tools and of their arguments, and the key `child_panes` in the answer of `pane_whoami`.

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
fn no_tool_of_the_list_says_child_panes_or_orchestration_caps_in_the_words_an_agent_reads() {
    let every = Options { groups: Group::ALL.to_vec(), ..Options::default() };
    let tools = all_tools(&every);
    assert!(tools.len() > 40, "the list is the whole list: {} tools", tools.len());
    for tool in &tools {
        let mut texts = Vec::new();
        texts_of(&tool.listed(), &mut texts);
        for text in texts {
            let lower = text.to_lowercase();
            assert!(!lower.contains("child pane") && !lower.contains("orchestration cap"), "{} still says an old word: {text}", tool.name);
        }
    }
}

#[test]
fn the_tools_that_name_what_an_agent_started_say_helpers_and_the_cap_on_agents_each() {
    let tools = all_tools(&Options::default());
    let listed = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool")).listed();
    let whoami = listed("pane_whoami")["description"].as_str().unwrap().to_string();
    assert!(whoami.contains("parent pane, workers, worker depth, and what is left of the cap on agents each."), "{whoami}");
    let close = listed("pane_close");
    assert!(close["description"].as_str().unwrap().contains("With `subtree`, also ends any workers started from it."), "{close}");
    assert_eq!(close["inputSchema"]["properties"]["subtree"]["description"].as_str(), Some("Also end any workers started from this pane."));
    let tab = listed("tab_close");
    assert!(tab["description"].as_str().unwrap().contains("With `subtree`, also ends any workers started from them."), "{tab}");
    assert_eq!(tab["inputSchema"]["properties"]["subtree"]["description"].as_str(), Some("Also end any workers started from the tab's panes."));
    // The argument is still called `subtree`: only the words around it changed.
    assert!(close["inputSchema"]["properties"].get("subtree").is_some());
}
