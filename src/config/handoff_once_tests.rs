//! The key `handoff_starts_at_once` (`fix176_thread_across_agents`, t7): a switch of agent in a Thread waits for the person's next message unless the file
//! asks for the old way, where the pointer to the hand-off brief is sent at once. What an empty file says, what the file's words give, the line of the
//! template where a person finds the key, and the row of `docs/REFERENCE.md` that tells it.
use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The template's own line for a flat key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

#[test]
fn a_switch_waits_for_the_person_until_the_file_asks_for_the_old_way() {
    assert!(!Config::default().handoff_starts_at_once);
    assert!(!Config::parse("").unwrap().handoff_starts_at_once);
    assert!(Config::parse("handoff_starts_at_once = true").unwrap().handoff_starts_at_once);
    assert!(!Config::parse("handoff_starts_at_once = false").unwrap().handoff_starts_at_once);
    assert!(Config::parse("handoff_starts_at_once = \"yes\"").is_err(), "a word that is not a switch is refused, not read as on");
    // The key is a flat one: it stands before the first table, as a person writes it, and is not the key of a section.
    assert!(Config::parse("handoff_starts_at_once = true\n[terminal]\nscrollback = 500\n").unwrap().handoff_starts_at_once);
}

#[test]
fn the_template_has_the_line_of_the_key_before_the_first_table_and_it_parses_as_off() {
    let line = template_line("handoff_starts_at_once");
    assert!(!Config::parse(&line).unwrap().handoff_starts_at_once, "the line as it stands says the way that it is without it");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with("# handoff_starts_at_once = ")).unwrap();
    assert!(at < first_table, "a flat key stands among the keys before the first table of the template");
}

#[test]
fn the_reference_has_the_row_of_the_key_with_its_default_and_what_the_old_way_is() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `handoff_starts_at_once` |")).expect("REFERENCE.md has the row");
    for word in ["| `false` |", "first part of your next message", "`true` brings back the old way", "a limit, an error, a stop"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}
