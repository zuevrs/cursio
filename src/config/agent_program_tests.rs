//! The program of a built-in agent and its flags (`[agent_program]`): read by the key of the agent's card, tidied as the file is read, written by one pick, and told in the template and the
//! reference. What the line comes to as a command is `catalogue_program_tests`; the line on the page of an agent is `settings_ui::window_tests::agent_program_row`.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn parsed(text: &str) -> Config {
    Config::parse(text).expect("the text is a config")
}

#[test]
fn a_line_is_read_by_the_key_of_the_agent_and_an_agent_with_no_line_has_none() {
    let config = parsed("[agent_program]\ngemini = \"/opt/tools/gemini --experimental-acp\"\nclaude = \"claude-acp\"\n");
    assert_eq!(config.program_of("gemini"), Some("/opt/tools/gemini --experimental-acp"));
    assert_eq!(config.program_of("claude"), Some("claude-acp"));
    assert_eq!(config.program_of("codex"), None);
    // Today's behaviour is the default: a config that says nothing says no program for any agent.
    for config in [Config::default(), parsed(""), parsed(TEMPLATE)] {
        assert!(config.agent_program.is_empty());
        assert_eq!(config.program_of("gemini"), None);
    }
}

#[test]
fn the_line_is_trimmed_and_a_line_that_is_empty_or_has_two_lines_or_is_too_long_is_left_out() {
    let long = "x".repeat(MOST_PROGRAM_CHARS + 1);
    let config = parsed(&format!("[agent_program]\ngemini = \"  gemini --acp  \"\nclaude = \"   \"\ncodex = \"a\\nb\"\ngrok = \"{long}\"\n\"\" = \"x\"\n"));
    assert_eq!(config.program_of("gemini"), Some("gemini --acp"), "trimmed");
    for gone in ["claude", "codex", "grok", ""] {
        assert_eq!(config.program_of(gone), None, "{gone:?} is left out");
    }
    // A line that is no program (a pipe, a quote that is not closed) is kept: the page of the agent says why it is not used, and the file is not rewritten behind the person's back.
    assert_eq!(parsed("[agent_program]\ngemini = \"a | b\"\n").program_of("gemini"), Some("a | b"));
}

#[test]
fn the_template_and_the_reference_tell_the_table() {
    assert!(TEMPLATE.contains("# [agent_program]\n# gemini = \""), "the template shows the table commented out");
    assert!(REFERENCE.contains("| `[agent_program]` |"), "the reference has a row for the table");
}

#[test]
fn a_pick_writes_the_line_under_the_key_of_the_agent_and_none_takes_it_out() {
    for start in [TEMPLATE, "theme = \"dark\"\n"] {
        let written = apply(start, &Pick::AgentProgram("gemini", Some("  /opt/tools/gemini --experimental-acp ".to_string())).changes()).unwrap();
        assert_eq!(parsed(&written).program_of("gemini"), Some("/opt/tools/gemini --experimental-acp"), "trimmed:\n{written}");
        let other = apply(&written, &Pick::AgentProgram("claude", Some("claude-acp".to_string())).changes()).unwrap();
        assert_eq!((parsed(&other).program_of("gemini").is_some(), parsed(&other).program_of("claude")), (true, Some("claude-acp")), "an agent's line is its own");
        let taken = apply(&other, &Pick::AgentProgram("gemini", None).changes()).unwrap();
        assert_eq!((parsed(&taken).program_of("gemini"), parsed(&taken).program_of("claude")), (None, Some("claude-acp")));
        // Nothing but spaces is no line.
        let blank = apply(&other, &Pick::AgentProgram("claude", Some("   ".to_string())).changes()).unwrap();
        assert_eq!(parsed(&blank).program_of("claude"), None);
        let last = apply(&taken, &Pick::AgentProgram("claude", None).changes()).unwrap();
        assert!(!last.contains("\n[agent_program]"), "the last line taken out takes the table with it:\n{last}");
    }
}
