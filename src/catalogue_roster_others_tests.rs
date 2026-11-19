//! The agents that are no card, after the cards in `agent list` (b860; the cards were nine then, and are twelve since Antigravity). The window offers more agents than
//! the cards (the person's own `[[agents]]`, and a row of the table when its program is found), and a Manager that read `agent_list` saw only the cards, so it could
//! not know that an agent the person added was there to be started. The rows come after the cards, which stay in the order they had, in the same shape; a program
//! that Cursio does not know is never run to ask it for a version (it may be anything the person wrote, and `--version` is a promise only a known program keeps).

use super::*;
use crate::config::AgentConfig;

/// How long a stand-in is given to answer: the cards are asked for their versions, as in `catalogue_roster_tests`.
const STAND_IN_WITHIN: Duration = Duration::from_secs(60);

/// A folder of the test's own with a `bin` and a `home` in it.
fn place(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("cursio-roster-others-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    (root, bin, home)
}

/// A program that says in `marker` that it was run, and does nothing else.
#[cfg(unix)]
fn stand_in(bin: &Path, name: &str, marker: &Path) {
    crate::testkit::stage::executable(&bin.join(name), format!("#!/bin/sh\necho ran >> '{}'\n", marker.display()));
}

fn own(name: &str, command: &str) -> AgentConfig {
    AgentConfig { name: name.to_string(), command: command.to_string() }
}

fn ids_of(roster: &[RosterEntry]) -> Vec<String> {
    roster.iter().map(|entry| entry.id.to_string()).collect()
}

// Mended to the new fact (the card of Droid): the cards are ten now, Droid is the last, and the constant keeps the name it had.
/// The cards, in the order the roster has them. Mended to the new fact: nine when these tests were written (their messages still say "the nine" for them), ten since Droid and eleven since Hermes Agent;
/// the places below count from the list, so the next card is one name here.
/// The cards, in the order of the registry. Mended to the new fact (Antigravity, the twelfth card, goes last): the tests below count from the length of this list, so the next card
/// is a name here and no number in them.
#[cfg(unix)]
const THE_CARDS: [&str; 13] = ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh", "droid", "hermes", "antigravity", "devin"];

#[cfg(unix)]
#[test]
fn an_agent_of_the_persons_own_comes_after_the_cards_in_the_same_row_and_its_program_is_never_run() {
    let (root, bin, home) = place("own");
    let marker = root.join("ran");
    stand_in(&bin, "zq-helper", &marker);
    let config = Config { agents: vec![own("Zq Helper", "zq-helper --fast")], ..Default::default() };
    let roster = agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    let ids = ids_of(&roster);
    let cards = THE_CARDS.len();
    assert_eq!(&ids[..cards], THE_CARDS, "the cards stay in the order they had: {ids:?}");
    assert_eq!(roster.len(), cards + 1, "{ids:?}");
    let row = &roster[cards];
    assert_eq!((row.name.to_string(), row.command.to_string()), ("Zq Helper".to_string(), "zq-helper --fast".to_string()), "the name it was given and the line that starts it, as the person wrote it");
    assert!(row.installed, "its program is on the folders that were looked in");
    assert_eq!(row.version, None, "no version is asked of a program that Cursio does not know");
    assert_eq!((row.opens, row.signed_in), ("Terminal", "unknown"));
    assert_eq!(row.models, None);
    assert!(!marker.exists(), "the program of an agent that is no card was run to ask it something");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_of_the_persons_own_whose_program_is_not_there_is_listed_as_not_installed() {
    let (root, bin, home) = place("missing");
    let config = Config { agents: vec![own("Gone Helper", "gone-helper")], ..Default::default() };
    let roster = agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    let cards = crate::vendors::all().len();
    assert_eq!(roster.len(), cards + 1, "{:?}", ids_of(&roster));
    let row = &roster[cards];
    assert_eq!(row.name.to_string(), "Gone Helper");
    assert!(!row.installed, "the person named it, so it is listed, and it is not there");
    assert_eq!(row.version, None);
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_row_of_the_table_is_listed_when_its_program_is_found_and_not_when_it_is_not() {
    let (root, bin, home) = place("plain");
    let marker = root.join("ran");
    let none = agent_roster_in(&Config::default(), std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    assert_eq!(ids_of(&none), THE_CARDS, "no program of the table is there: the cards, and nothing of the forty more that the table knows");
    stand_in(&bin, "aider", &marker);
    let found = agent_roster_in(&Config::default(), std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    assert_eq!(found.len(), THE_CARDS.len() + 1, "{:?}", ids_of(&found));
    let row = &found[THE_CARDS.len()];
    assert_eq!((row.name.to_string(), row.command.to_string()), ("Aider".to_string(), "aider".to_string()));
    assert!(row.installed);
    assert!(!marker.exists(), "a row of the table is not run for its version either");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn no_agent_is_listed_twice_and_a_card_is_not_listed_again_under_its_own_name_with_flags() {
    let (root, bin, home) = place("twice");
    let marker = root.join("ran");
    for program in ["claude", "claude-agent-acp", "zq-helper"] {
        stand_in(&bin, program, &marker);
    }
    let config = Config {
        agents: vec![
            // The name of a card, with flags of the person's own: it is the card's row, which already is the first.
            own("Claude Code", "claude --my-flags"),
            // Another name for a program that a card names: MENDED for b884 (`fix204` t2). This line said the entry was the card's and left it out; an entry with a
            // name of its own is its own agent, listed under that name as the window lists it (`catalogue_roster_own_names_tests` has the table).
            own("My Claude", "claude-agent-acp"),
            // Two names that are one id.
            own("Zq Helper", "zq-helper"),
            own("zq-helper", "zq-helper --other"),
        ],
        ..Default::default()
    };
    let roster = agent_roster_in(&config, std::slice::from_ref(&bin), Some(&home), STAND_IN_WITHIN);
    let ids = ids_of(&roster);
    let cards = THE_CARDS.len();
    assert_eq!(&ids[..cards], THE_CARDS, "{ids:?}");
    assert_eq!(roster.len(), cards + 2, "My Claude and Zq Helper are new, once each (this said one fewer before b884): {ids:?}");
    assert_eq!((roster[cards].id.to_string(), roster[cards + 1].id.to_string()), ("my-claude".to_string(), "zq-helper".to_string()));
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "an id is listed twice: {ids:?}");
    let _ = std::fs::remove_dir_all(&root);
}
