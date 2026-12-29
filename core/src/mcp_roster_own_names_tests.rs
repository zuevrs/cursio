#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::config::{AgentConfig, Config};

// `agent_list` with an agent of the person's own that runs a card's program (b884, `fix204` t2). The tool runs `cursio agent list --json` and passes what it
// printed on, so a Manager sees an entry under the name the person gave it exactly when the verb says it: `catalogue_roster_own_names_tests.rs` has the table
// of the cases (R1 a card's program under a name of its own, R2 the card's own name, R3 two entries of one program, R4 a card's program that is missing)
// and `control_roster_own_names_tests.rs` the verb's words. No agent runs: the verb's own output is made from stand-in files.

/// What `cursio agent list --json` prints where the person's `[[agents]]` are `entries` and the programs in `staged` are on the folders that are looked in.
#[cfg(unix)]
fn verb_prints(tag: &str, entries: &[(&str, &str)], staged: &[&str]) -> String {
    let root = std::env::temp_dir().join(format!("cursio-mcp-roster-own-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    for program in staged {
        crate::testkit::stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
    }
    let agents = entries.iter().map(|(name, command)| AgentConfig { name: name.to_string(), command: command.to_string() }).collect();
    let config = Config { agents, ..Default::default() };
    let roster = crate::catalogue::agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), std::time::Duration::from_secs(60));
    let _ = std::fs::remove_dir_all(&root);
    serde_json::to_string_pretty(&crate::control::format_agent_roster_json(&roster)).unwrap()
}

/// What a Manager is given by the tool for `entries`: the names of the rows, in order.
#[cfg(unix)]
fn names_given(tag: &str, entries: &[(&str, &str)], staged: &[&str]) -> Vec<String> {
    let fake = Fake::saying(&verb_prints(tag, entries, staged));
    let answer = call_tool(&server_of(&fake), "agent_list", json!({}));
    let rows: Value = serde_json::from_str(&text_of(&answer)).expect("the verb's JSON, as it was printed");
    rows.as_array().expect("a list").iter().filter_map(|row| row["name"].as_str().map(str::to_string)).collect()
}

#[cfg(unix)]
fn once(names: &[String], name: &str) -> usize {
    names.iter().filter(|listed| listed.as_str() == name).count()
}

#[cfg(unix)]
#[test]
fn the_tool_gives_a_manager_an_entry_that_runs_a_cards_program_under_its_own_name_once_and_never_the_cards_own_name_twice() {
    // Mended to the new fact (the four counts below): Hermes Agent is the eleventh card, so each count is one more than it was after Droid.
    // Mended to the new fact (the card of Devin CLI): the thirteen cards are the rows before the entries.
    // R1: a card's program under a name of its own, with flags, and one that names a card's adapter.
    let r1 = names_given("r1", &[("Fast Codex", "codex --profile fast"), ("My Claude", "claude-agent-acp")], &["codex"]);
    // Mended to the new fact (the card of Droid): the cards are ten, so every length below is one more than it was.
    // Mended to the new fact: the rows are the twelve cards (Antigravity is the twelfth) and the entries that the person made.
    // Mended to the new fact (the card of Devin CLI): the rows are the thirteen cards (Devin is the thirteenth) and the entries that the person made.
    assert_eq!((r1.len(), once(&r1, "Fast Codex"), once(&r1, "My Claude"), once(&r1, "Codex")), (15, 1, 1, 1), "{r1:?}");
    // R2: the card's own name, whatever the case and whatever the flags: the card's row and no other.
    let r2 = names_given("r2", &[("Claude Code", "claude --my-flags"), ("CODEX", "codex --fast")], &["claude", "codex"]);
    assert_eq!((r2.len(), once(&r2, "Claude Code"), once(&r2, "Codex")), (13, 1, 1), "{r2:?}");
    // R3: two entries of one program, a row each; one name twice is one row.
    let r3 = names_given("r3", &[("Fast Codex", "codex --fast"), ("Deep Codex", "codex --deep"), ("deep codex", "codex --deeper")], &["codex"]);
    assert_eq!((r3.len(), once(&r3, "Fast Codex"), once(&r3, "deep codex"), once(&r3, "Deep Codex")), (15, 1, 1, 0), "{r3:?}");
    // R4: the card's program is not on the folders: the entry is listed all the same.
    let r4 = names_given("r4", &[("Work Codex", "codex --work")], &[]);
    assert_eq!((r4.len(), once(&r4, "Work Codex")), (14, 1), "{r4:?}");
}
