//! `cursio agent list` with an agent of the person's own that runs a card's program (b884, `fix204` t2): the table of cases is the one in
//! `catalogue_roster_own_names_tests.rs` (R1 a card's program under a name of its own, R2 the card's own name, R3 two entries of one program, R4 a card's
//! program that is missing), put to the two ways the verb says the list in: the words, a line for each row, and the JSON, which is what the MCP tool
//! `agent_list` passes on to a Manager. Each row is said once, under the name the person gave it, with the line that starts it.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::config::AgentConfig;
#[cfg(unix)]
use std::time::Duration;

/// The list as the verb says it, in words and in JSON, where the programs in `staged` are on the folders that are looked in and the person's `[[agents]]`
/// are `entries`. No program runs for a version except the nine cards' own, which are stand-ins that print nothing.
#[cfg(unix)]
fn said(tag: &str, entries: &[(&str, &str)], staged: &[&str]) -> (String, Vec<Value>) {
    let root = std::env::temp_dir().join(format!("cursio-roster-own-words-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    for program in staged {
        crate::testkit::stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    let agents = entries.iter().map(|(name, command)| AgentConfig { name: name.to_string(), command: command.to_string() }).collect();
    let config = Config { agents, ..Default::default() };
    let roster = crate::catalogue::agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), Duration::from_secs(60));
    let _ = std::fs::remove_dir_all(&root);
    let rows = format_agent_roster_json(&roster).as_array().cloned().expect("a list");
    (format_agent_roster_words(&roster), rows)
}

/// The rows of the JSON that are named `name`.
#[cfg(unix)]
fn named<'a>(rows: &'a [Value], name: &str) -> Vec<&'a Value> {
    rows.iter().filter(|row| row["name"].as_str() == Some(name)).collect()
}

#[cfg(unix)]
#[test]
fn r1_the_list_says_an_entry_that_runs_a_cards_program_under_its_own_name_once_with_the_line_that_starts_it() {
    let (words, rows) = said("r1", &[("Fast Codex", "codex --profile fast")], &["codex"]);
    // Mended to the new fact (the cards of Droid and Hermes Agent, all four tests below): the cards are eleven now, so each count is two more than it was and the entries begin at row eleven.
    assert_eq!(rows.len(), 12, "the eleven cards and the entry: {words}");
    let fast = named(&rows, "Fast Codex");
    assert_eq!(fast.len(), 1, "once in the JSON: {rows:?}");
    assert_eq!((fast[0]["command"].as_str(), fast[0]["installed"].as_bool(), fast[0]["id"].as_str()), (Some("codex --profile fast"), Some(true), Some("fast-codex")));
    let lines: Vec<&str> = words.lines().filter(|line| line.contains("(Fast Codex)")).collect();
    assert_eq!(lines.len(), 1, "once in the words: {words}");
    assert!(lines[0].starts_with("codex --profile fast (Fast Codex): installed"), "{}", lines[0]);
    assert_eq!(named(&rows, "Codex").len(), 1, "the card's own row is still there, once: {rows:?}");
}

#[cfg(unix)]
#[test]
fn r2_the_list_does_not_say_an_entry_with_a_cards_own_name_again() {
    let (words, rows) = said("r2", &[("Claude Code", "claude --my-flags"), ("codex", "codex --fast")], &["claude", "codex"]);
    assert_eq!(rows.len(), 11, "an entry with a card's name is that card: {words}");
    assert!(!words.contains("--my-flags") && !words.contains("--fast"), "the card's row says the card's program, as it did: {words}");
}

#[cfg(unix)]
#[test]
fn r3_the_list_says_each_of_two_entries_of_one_program_and_one_name_twice_once() {
    let (words, rows) = said("r3", &[("Fast Codex", "codex --fast"), ("Deep Codex", "codex --deep"), ("deep codex", "codex --deeper")], &["codex"]);
    assert_eq!(rows.len(), 13, "{words}");
    let names: Vec<&str> = rows[11..].iter().filter_map(|row| row["name"].as_str()).collect();
    assert_eq!(names, ["Fast Codex", "deep codex"], "in the order of the config, and the later words of a name written twice win: {words}");
    assert_eq!(rows[12]["command"], "codex --deeper");
}

#[cfg(unix)]
#[test]
fn r4_the_list_says_an_entry_of_a_missing_cards_program_as_not_installed_and_still_says_it() {
    let (words, rows) = said("r4", &[("Work Codex", "codex --work")], &[]);
    assert_eq!(rows.len(), 12, "{words}");
    let work = named(&rows, "Work Codex");
    assert_eq!(work.len(), 1, "{rows:?}");
    assert_eq!((work[0]["installed"].as_bool(), work[0]["version"].is_null()), (Some(false), true), "{:?}", work[0]);
    assert!(words.lines().any(|line| line.starts_with("codex --work (Work Codex): not installed")), "{words}");
    assert_eq!(rows[1]["installed"].as_bool(), Some(false), "the card of codex says it is not there either");
}
