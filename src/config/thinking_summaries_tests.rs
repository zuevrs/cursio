//! The key `thinking_summaries`: a Thread of Claude Code asks for summaries of its thoughts only after the person turned the switch on. What an empty file says, what the file's words give, that a word that is
//! not a switch costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells it, and what the settings write for it. What the key does to a request
//! is in `acp/tests/thinking_summaries.rs`.
use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};
use crate::testkit::small::{load_config as load, template_line};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn summaries_are_not_asked_for_until_the_person_turns_the_switch_on() {
    assert!(!Config::default().thinking_summaries, "off by default");
    assert!(!Config::parse("").unwrap().thinking_summaries, "an old file that says nothing has the key off, as every new key is");
    assert!(Config::parse("thinking_summaries = true").unwrap().thinking_summaries);
    assert!(!Config::parse("thinking_summaries = false").unwrap().thinking_summaries);
    assert!(Config::parse("thinking_summaries = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(!Config::parse(&template_line("thinking_summaries")).unwrap().thinking_summaries, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_thinking_summaries_costs_that_key_and_not_the_file() {
    let (config, problem) = load("thinking-summaries-bad-word", "tabs = \"vertical\"\nthinking_summaries = \"always\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("thinking_summaries") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!config.thinking_summaries, "the key that is wrong has its default, which is off");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_thinking_summaries_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::ThinkingSummaries(true).changes(), [Change::Set { table: "", key: "thinking_summaries", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::ThinkingSummaries(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.thinking_summaries, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("thinking_summaries = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        // Turned off again it is the same line and not a new one.
        let off = apply(&on, &Pick::ThinkingSummaries(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().thinking_summaries, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("thinking_summaries")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_tells_thinking_summaries() {
    let start = "| `thinking_summaries` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for thinking_summaries");
    for word in ["`false`", "Claude Code", "`MAX_THINKING_TOKENS`", "`CLAUDE_CODE_THINKING_DISPLAY`", "next Thread", "Thinking summaries"] {
        assert!(row.contains(word), "the row of thinking_summaries does not say {word}: {row}");
    }
}
