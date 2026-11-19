//! An agent of the person's own whose program is one of the cards' (b884, `fix204` t2; the cards were nine then, and are twelve since Antigravity). `rows_after_the_nine` left out every entry of `[[agents]]`
//! whose program was a card's (a wrapper that the person called `claude`, an entry that runs `codex` with flags of its own), so `cursio agent list`, the MCP
//! tool `agent_list` and a Manager that read them never saw the name the person had given it, while the window's own list (`agents::available`) had it.
//! The table of the cases, and what each is now:
//!
//! | case | the entry | the roster says |
//! | R1 | a card's program under a name of its own | a row after the cards under ITS name, with its own command line (which names the card's program), once |
//! | R2 | the card's own name (`Claude Code`, `claude`, `CODEX`) | the card's row and no other: it is the same agent, and the window lists it once too |
//! | R3 | two entries that run one program | a row each, in the order of the config; one name written twice is one row, the later words win (as in the window) |
//! | R4 | the card's program is not on the folders | the card's row says not installed; the entry is listed all the same, installed or not by ITS program (a name that is not found: no; a path that is there: yes) |
//!
//! The program of an entry is never run to ask for a version (`an_agent_of_the_persons_own_comes_after_the_cards_in_the_same_row_and_its_program_is_never_run`
//! pins that for an entry of any program; the same is asked here of an entry that runs a card's).

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::config::AgentConfig;

/// How long a stand-in is given to answer: the cards are asked for their versions, as in `catalogue_roster_tests`.
#[cfg(unix)]
const STAND_IN_WITHIN: Duration = Duration::from_secs(60);

/// The cards, in the order the roster has them. Mended to the new fact: nine when these tests were written (their messages still say "the nine" for them), ten since Droid and eleven since Hermes Agent;
/// the places below count from the list, so the next card is one name here.
/// The cards, in the order of the registry. Mended to the new fact (Antigravity, the twelfth card, goes last): the tests below count from the length of this list, so the next card
/// is a name here and no number in them.
#[cfg(unix)]
const THE_CARDS: [&str; 13] = ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "grok", "dsh", "droid", "hermes", "antigravity", "devin"];

/// A folder of the test's own with a `bin` and a `home` in it.
#[cfg(unix)]
fn place(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("cursio-roster-own-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    (root, bin, home)
}

/// A program that does nothing.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str) {
    crate::testkit::stage::executable(&dir.join(name), "#!/bin/sh\nexit 0\n");
}

/// A program that says in `marker` that it was run, and does nothing else.
#[cfg(unix)]
fn marked(dir: &Path, name: &str, marker: &Path) {
    crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\necho ran >> '{}'\n", marker.display()));
}

#[cfg(unix)]
fn roster_of(bin: &Path, home: &Path, entries: &[(&str, &str)]) -> Vec<RosterEntry> {
    let agents = entries.iter().map(|(name, command)| AgentConfig { name: name.to_string(), command: command.to_string() }).collect();
    let config = Config { agents, ..Default::default() };
    agent_roster_in(&config, &[bin.to_path_buf()], Some(home), STAND_IN_WITHIN)
}

#[cfg(unix)]
fn ids_of(roster: &[RosterEntry]) -> Vec<String> {
    roster.iter().map(|entry| entry.id.to_string()).collect()
}

/// A row as `(id, name, command)`.
#[cfg(unix)]
fn row_of(entry: &RosterEntry) -> (String, String, String) {
    (entry.id.to_string(), entry.name.to_string(), entry.command.to_string())
}

#[cfg(unix)]
#[test]
fn r1_an_entry_that_runs_a_cards_program_under_a_name_of_its_own_is_listed_once_under_that_name() {
    let (root, bin, home) = place("r1");
    stand_in(&bin, "codex");
    stand_in(&bin, "claude");
    let roster = roster_of(&bin, &home, &[("Fast Codex", "codex --profile fast"), ("My Claude", "claude-agent-acp")]);
    let ids = ids_of(&roster);
    let cards = THE_CARDS.len();
    assert_eq!(&ids[..cards], THE_CARDS, "the cards stay as they were, in their order: {ids:?}");
    assert_eq!(ids.len(), cards + 2, "the two entries come after them, once each: {ids:?}");
    assert_eq!(row_of(&roster[cards]), ("fast-codex".to_string(), "Fast Codex".to_string(), "codex --profile fast".to_string()));
    let fast = &roster[cards];
    assert!(fast.installed, "the card's program is on the folders and the entry's line starts with it");
    assert_eq!((fast.version.clone(), fast.opens, fast.signed_in), (None, "Terminal", "unknown"), "nothing is asked of an entry that is not a card");
    // The card's own row is still the card's: its name, its program, none of the entry's flags.
    assert_eq!(row_of(&roster[1]), ("codex".to_string(), "Codex".to_string(), "codex".to_string()));
    // An entry whose program is not on the folders is listed all the same, as every entry of the person's own is.
    assert_eq!(row_of(&roster[cards + 1]), ("my-claude".to_string(), "My Claude".to_string(), "claude-agent-acp".to_string()));
    assert!(!roster[cards + 1].installed, "its program, `claude-agent-acp`, is not on the folders, whatever the card of `claude` says");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn r1_the_command_of_a_card_exactly_under_another_name_is_a_row_of_its_own_and_the_card_keeps_its_row() {
    let (root, bin, home) = place("r1-exact");
    stand_in(&bin, "codex");
    let roster = roster_of(&bin, &home, &[("Work Codex", "codex")]);
    let ids = ids_of(&roster);
    let cards = THE_CARDS.len();
    assert_eq!(&ids[..cards], THE_CARDS, "{ids:?}");
    assert_eq!(ids.len(), cards + 1, "{ids:?}");
    assert_eq!(row_of(&roster[cards]), ("work-codex".to_string(), "Work Codex".to_string(), "codex".to_string()));
    assert_eq!(roster[1].name, "Codex", "the card is the card's still");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn r2_an_entry_with_a_cards_own_name_is_the_cards_row_and_no_other() {
    let (root, bin, home) = place("r2");
    for program in ["claude", "codex"] {
        stand_in(&bin, program);
    }
    // The display name with flags, the key in another case, and a name that the card knows as its chip's.
    let roster = roster_of(&bin, &home, &[("Claude Code", "claude --my-flags"), ("CODEX", "codex --fast"), ("Claude", "claude-agent-acp")]);
    let ids = ids_of(&roster);
    assert_eq!(ids, THE_CARDS, "an entry that has a card's name is that card: nothing is added: {ids:?}");
    assert_eq!(roster[0].command, "claude", "and the row says the card's program, as it did");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn r3_two_entries_that_run_one_program_are_a_row_each_and_one_name_twice_is_one_row() {
    let (root, bin, home) = place("r3");
    stand_in(&bin, "codex");
    let cards = THE_CARDS.len();
    let both = roster_of(&bin, &home, &[("Fast Codex", "codex --fast"), ("Deep Codex", "codex --deep")]);
    assert_eq!(ids_of(&both)[cards..], ["fast-codex", "deep-codex"], "in the order of the config: {:?}", ids_of(&both));
    assert_eq!(both.len(), cards + 2);

    // The same name written twice, in another case: the later one is the person's word (the window's `candidates` keeps it, so does the list).
    let twice = roster_of(&bin, &home, &[("Fast Codex", "codex --fast"), ("fast codex", "codex --slow")]);
    assert_eq!(twice.len(), cards + 1, "{:?}", ids_of(&twice));
    assert_eq!(row_of(&twice[cards]), ("fast-codex".to_string(), "fast codex".to_string(), "codex --slow".to_string()));

    // Two names that make one id are one row: the first of them.
    let one_id = roster_of(&bin, &home, &[("Fast Codex", "codex --fast"), ("Fast-Codex", "codex --other")]);
    assert_eq!(one_id.len(), cards + 1, "{:?}", ids_of(&one_id));
    assert_eq!(one_id[cards].command, "codex --fast");
    let mut sorted = ids_of(&both);
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), both.len(), "an id is listed twice");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn r4_a_cards_program_that_is_missing_is_not_installed_for_the_card_and_the_entry_is_listed_by_its_own_program() {
    let (root, bin, home) = place("r4");
    // No `codex` on the folders. A program that stands by a path of its own, and says in a marker if it was run.
    let pinned = root.join("pinned");
    std::fs::create_dir_all(&pinned).unwrap();
    let marker = root.join("ran");
    marked(&pinned, "codex", &marker);
    let by_path = format!("{}/codex --pinned", pinned.display());
    let roster = roster_of(&bin, &home, &[("Work Codex", "codex --work"), ("Pinned Codex", by_path.as_str())]);
    let ids = ids_of(&roster);
    let cards = THE_CARDS.len();
    assert_eq!(&ids[..cards], THE_CARDS, "{ids:?}");
    assert_eq!(ids[cards..], ["work-codex", "pinned-codex"], "{ids:?}");
    assert!(!roster[1].installed, "the card says the program is not there");
    assert!(!roster[cards].installed, "an entry that names the missing program by its name is listed, not installed");
    assert!(roster[cards + 1].installed, "an entry that names the program by a path where it is, is installed: the folders of the PATH are not the only place");
    assert!(!marker.exists(), "no program of an entry was run to ask for a version");
    let _ = std::fs::remove_dir_all(&root);
}
