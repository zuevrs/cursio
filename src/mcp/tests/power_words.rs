//! What an agent is told, in the list of tools, of the cap on a helper's power (b193; the owner's `orch_power` A of 2026-10-24: a helper never
//! starts with more power than its Manager, and the server refuses one that asks for more, `Server::check_power`): each tool that can start an
//! agent says that such a start is refused whole, with which exit and which words, that nothing is made, and that the Manager's person can
//! start the wider worker by hand. The text is read here as an agent reads it, from the tool as it is listed.

use super::*;

/// The tools that start an agent for another: `pane_spawn` with a `run`, `agent_start`, `tab_open` with a command, `worktree_new` with an
/// `agent`, and `pane_split` with a `run`.
const START: [&str; 5] = ["pane_spawn", "agent_start", "tab_open", "worktree_new", "pane_split"];

/// The facts, in the words that every place that says them uses (`control::USAGE` too: `control/helper_power_tests.rs`).
const SAID: [&str; 6] = ["more power than its Manager has", "refused whole", "exit 5", "`refused:`", "the Manager's person", "by hand"];

/// Where each says that nothing is made by a refused start: a pane, a tab, or the task's worktree.
fn nothing_made(name: &str) -> &'static str {
    match name {
        "pane_spawn" | "agent_start" | "pane_split" => "no pane made",
        "tab_open" => "nothing opens",
        _ => "before anything is made",
    }
}

#[test]
fn each_tool_that_starts_a_helper_says_what_a_start_with_more_power_than_its_manager_gets() {
    let tools = all_tools(&Options::default());
    for name in START {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool"));
        for said in SAID {
            assert!(tool.about.contains(said), "{name} does not say {said:?}: {}", tool.about);
        }
        assert!(tool.about.contains(nothing_made(name)), "{name} does not say that nothing is made: {}", tool.about);
        // It is said once, and in the words of the window: no sign that is not text, and no word of the machinery for the Manager.
        assert_eq!(tool.about.matches("more power than its Manager has").count(), 1, "{name}: {}", tool.about);
        assert!(tool.about.is_ascii(), "{name}: {}", tool.about);
        // And what a client lists is this text, the whole of it.
        let listed = tool.listed();
        assert_eq!(listed["description"].as_str(), Some(tool.about), "{name}");
    }
}

#[test]
fn a_tool_that_starts_nothing_does_not_say_it() {
    let tools = all_tools(&Options::default());
    for name in ["pane_list", "pane_read", "pane_send", "agent_list", "agent_prompt", "worktree_list", "worktree_archive", "tab_list"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool"));
        assert!(!tool.about.contains("more power than its Manager"), "{name} starts no helper: {}", tool.about);
    }
}

#[test]
fn the_words_that_come_back_begin_as_the_tools_say_and_the_refusal_is_a_failure_of_the_tool_and_not_an_answer() {
    // The tools say the words begin `refused:`; the server's refusal is the one that begins so, and the command ends with 5 on it.
    let manager = ["claude".to_string()];
    let said = crate::vendors::power::verdict(crate::vendors::power::Level::Full, "lead", Some(&manager[..])).unwrap_err();
    assert!(said.starts_with("refused: a worker does not get more power than its Manager"), "{said}");
    assert!(said.ends_with("ask the user to start it"), "{said}");
    // Exit 5 is no answer of these tools (an answer is `fine`), so an agent that gets it gets an error with these words.
    let started = [
        ("agent_start", json!({ "command": "claude --dangerously-skip-permissions" })),
        ("pane_spawn", json!({ "run": "claude --dangerously-skip-permissions" })),
        ("tab_open", json!({ "commands": ["claude --dangerously-skip-permissions"] })),
        ("worktree_new", json!({ "name": "wide", "agent": "claude" })),
        ("pane_split", json!({ "run": "claude --dangerously-skip-permissions" })),
    ];
    for (name, given) in started {
        let call = comes_to(name, given, &Options::default()).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!(!call.fine.contains(&5), "{name}: {:?}", call.fine);
    }
}
