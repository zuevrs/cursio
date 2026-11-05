//! The window's list of agents (`available`) and an entry of the person's own `[[agents]]` that runs a card's program (b884, `fix204` t2). The window
//! always offered such an entry under the name the person gave it, which is what the roster of `cursio agent list` and the MCP tool `agent_list` now do
//! too (`catalogue_roster_own_names_tests.rs` has the table: R1 a card's program under a name of its own, R2 the card's own name, R3 two entries of one
//! program, R4 a card's program that is missing). These pin the window's side of each row, so that the three places keep saying the same.

use super::*;
use crate::config::AgentConfig;

fn config_with(entries: &[(&str, &str)]) -> Config {
    Config { agents: entries.iter().map(|(name, command)| AgentConfig { name: name.to_string(), command: command.to_string() }).collect(), ..Default::default() }
}

/// What the window offers where the programs in `here` are found: an entry of the person's own is offered whether or not.
fn offered(entries: &[(&str, &str)], here: &[&str]) -> Vec<Agent> {
    let found: HashSet<String> = here.iter().map(|program| program.to_string()).collect();
    available(&candidates(&config_with(entries)), &found, true)
}

fn named<'a>(list: &'a [Agent], name: &str) -> Vec<&'a Agent> {
    list.iter().filter(|agent| agent.name == name).collect()
}

#[test]
fn r1_an_entry_of_a_cards_program_under_a_name_of_its_own_is_offered_once_under_that_name_beside_the_card() {
    let list = offered(&[("Fast Codex", "codex --profile fast")], &["codex"]);
    let fast = named(&list, "Fast Codex");
    assert_eq!(fast.len(), 1, "{list:?}");
    assert_eq!((fast[0].command.as_str(), fast[0].listed), ("codex --profile fast", true));
    assert_eq!(named(&list, "Codex").len(), 1, "the table's own row for the program stays, for its command is not the entry's: {list:?}");
    // A command that is exactly the card's replaces the table's row (the window has always said so): the entry is the one offered, under its name.
    let exact = offered(&[("Work Codex", "codex")], &["codex"]);
    assert_eq!(named(&exact, "Work Codex").len(), 1, "{exact:?}");
    assert!(named(&exact, "Codex").is_empty(), "{exact:?}");
}

#[test]
fn r2_an_entry_with_a_cards_name_is_the_one_row_of_that_name() {
    let list = offered(&[("Claude Code", "claude --my-flags")], &["claude"]);
    let claude = named(&list, "Claude Code");
    assert_eq!(claude.len(), 1, "once: {list:?}");
    assert_eq!(claude[0].command, "claude --my-flags", "the person's line is the one that starts it");
}

#[test]
fn r3_two_entries_of_one_program_are_offered_each_and_one_name_twice_once() {
    let list = offered(&[("Fast Codex", "codex --fast"), ("Deep Codex", "codex --deep")], &["codex"]);
    assert_eq!((named(&list, "Fast Codex").len(), named(&list, "Deep Codex").len()), (1, 1), "{list:?}");
    let twice = offered(&[("Fast Codex", "codex --fast"), ("fast codex", "codex --slow")], &["codex"]);
    let fast: Vec<&Agent> = twice.iter().filter(|agent| agent.name.eq_ignore_ascii_case("fast codex")).collect();
    assert_eq!(fast.len(), 1, "{twice:?}");
    assert_eq!(fast[0].command, "codex --slow", "the later words are the ones kept");
}

#[test]
fn r4_an_entry_is_offered_where_the_cards_program_is_missing() {
    let list = offered(&[("Work Codex", "codex --work")], &[]);
    assert_eq!(named(&list, "Work Codex").len(), 1, "an entry of the person's own is offered whether or not its program is there: {list:?}");
    assert!(named(&list, "Codex").is_empty(), "the card's own row needs its program: {list:?}");
}
