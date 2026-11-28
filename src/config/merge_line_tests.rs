//! The key `merge_drop_agent_line`: a merge keeps the message that GitHub makes of the commits until the person turned this on, and leaves the agent's `Co-Authored-By` line out of it after. What an empty
//! file says, what the file's words give, that a word that is not a switch costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells
//! it, and what the settings write for it. What the key does to the merge is in `gitops::gh::merge_line_tests`.
use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};
use crate::testkit::small::{load_config as load, template_line};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_merge_keeps_the_agents_line_until_the_person_turns_the_key_on() {
    assert!(!Config::default().merge_drop_agent_line, "off by default");
    assert!(!Config::parse("").unwrap().merge_drop_agent_line, "an old file that says nothing has the key off, as every new key does");
    assert!(Config::parse("merge_drop_agent_line = true").unwrap().merge_drop_agent_line);
    assert!(!Config::parse("merge_drop_agent_line = false").unwrap().merge_drop_agent_line);
    assert!(Config::parse("merge_drop_agent_line = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(!Config::parse(&template_line("merge_drop_agent_line")).unwrap().merge_drop_agent_line, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_merge_drop_agent_line_costs_that_key_and_not_the_file() {
    let (config, problem) = load("merge-line-bad-word", "tabs = \"vertical\"\nmerge_drop_agent_line = \"always\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("merge_drop_agent_line") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!config.merge_drop_agent_line, "the key that is wrong has its default, which is off");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_merge_drop_agent_line_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::MergeDropAgentLine(true).changes(), [Change::Set { table: "", key: "merge_drop_agent_line", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::MergeDropAgentLine(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.merge_drop_agent_line, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("merge_drop_agent_line = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        // Turned off again it is the same line and not a new one.
        let off = apply(&on, &Pick::MergeDropAgentLine(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().merge_drop_agent_line, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("merge_drop_agent_line")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_tells_merge_drop_agent_line() {
    let start = "| `merge_drop_agent_line` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for merge_drop_agent_line");
    for word in ["`false`", "Co-Authored-By", "squash", "Remove agent Co-Authored-By line"] {
        assert!(row.contains(word), "the row of merge_drop_agent_line does not say {word}: {row}");
    }
}
