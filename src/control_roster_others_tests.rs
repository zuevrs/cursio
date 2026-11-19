//! `cursio agent list` with an agent that is no card (b860): the words and the JSON say the same rows, in the same shape for every row, and the
//! row of a person's own agent has the keys of the cards.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::config::AgentConfig;
#[cfg(unix)]
use std::collections::BTreeSet;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
#[test]
fn the_agent_list_says_the_same_rows_in_words_and_in_json_and_a_row_of_the_persons_own_has_the_keys_of_the_nine() {
    let root = std::env::temp_dir().join(format!("cursio-roster-words-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    crate::testkit::stage::executable(&bin.join("zq-helper"), "#!/bin/sh\nexit 0\n");
    let config = Config { agents: vec![AgentConfig { name: "Zq Helper".to_string(), command: "zq-helper --fast".to_string() }], ..Default::default() };
    let roster = crate::catalogue::agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), Duration::from_secs(60));
    let json = format_agent_roster_json(&roster);
    let words = format_agent_roster_words(&roster);
    let rows = json.as_array().expect("a list");
    let lines: Vec<&str> = words.lines().collect();
    // Mended to the new fact (the card of Droid): the cards are ten, so the row of the person's own agent is the eleventh.
    // Mended to the new fact: Hermes Agent is the eleventh card, so the eleven cards and the one agent that is no card are twelve rows, and the last is the person's.
    // Mended to the new fact: Antigravity is the twelfth card, so the twelve cards and the person's own agent after them are thirteen rows.
    // Mended to the new fact (the card of Devin CLI): the thirteen cards and the person's own agent after them are fourteen rows.
    assert_eq!(rows.len(), 14);
    assert_eq!(lines.len(), rows.len(), "a line for each row: {words}");
    for (row, line) in rows.iter().zip(&lines) {
        let (command, name) = (row["command"].as_str().unwrap(), row["name"].as_str().unwrap());
        assert!(line.starts_with(&format!("{command} ({name}): ")), "{line}");
        assert!(line.contains(&format!("| opens: {} |", row["opens"].as_str().unwrap())), "{line}");
        assert!(line.contains(&format!("| signed in: {} |", row["signed_in"].as_str().unwrap())), "{line}");
    }
    let keys = |row: &Value| row.as_object().unwrap().keys().cloned().collect::<BTreeSet<String>>();
    assert_eq!(keys(&rows[0]), keys(&rows[13]), "the row of an agent that is no card has the keys of the cards");
    let last = &rows[13];
    assert_eq!((last["name"].as_str(), last["command"].as_str(), last["installed"].as_bool()), (Some("Zq Helper"), Some("zq-helper --fast"), Some(true)));
    assert_eq!(last["version"], "unknown", "an installed program whose version was not asked is `unknown`, as for the thirteen that did not answer");
    assert_eq!((last["opens"].as_str(), last["signed_in"].as_str(), last["models"].as_str()), (Some("Terminal"), Some("unknown"), Some("unknown")));
    let _ = std::fs::remove_dir_all(&root);
}
