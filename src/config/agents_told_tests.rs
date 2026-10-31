//! The keys of the pack "agents you can name and hear" (`build105`): what an empty file says, what the file's words give, the line of the
//! template where a person finds the key, and the row of `docs/REFERENCE.md` that tells it. A key of this pack is added here with its tests.
use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The template's own line for a flat key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

/// A flat key stands among the keys before the first table of the template, where a line that is uncommented is a key of the file and
/// not one of a table.
fn before_the_first_table(key: &str) {
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with(&format!("# {key} = "))).unwrap();
    assert!(at < first_table, "{key} stands before the first table of the template");
}

/// The row of the top table of the reference that is the key's own.
fn reference_row(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for {key}"))
}

/// A pick of a flat switch writes one key at the top of the file, on the template, on a file with tables above, on one that has the
/// person's own agents and on an empty one; turned off again it is the same line and not a new one.
fn a_flat_switch_is_written_at_the_top(key: &'static str, pick: fn(bool) -> Pick, read: fn(&Config) -> bool) {
    assert_eq!(pick(true).changes(), [Change::Set { table: "", key, value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &pick(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(read(&config), "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with(&format!("{key} = true"))), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &pick(false).changes()).unwrap();
        assert!(!read(&Config::parse(&off).unwrap()), "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with(key)).count(), 1, "{off}");
    }
}

#[test]
fn agents_name_tabs_is_off_until_the_person_turns_it_on() {
    assert!(!Config::default().agents_name_tabs);
    assert!(!Config::parse("").unwrap().agents_name_tabs);
    assert!(Config::parse("agents_name_tabs = true").unwrap().agents_name_tabs);
    assert!(!Config::parse("agents_name_tabs = false").unwrap().agents_name_tabs);
    assert!(Config::parse("agents_name_tabs = \"yes\"").is_err(), "a word that is not a switch is refused, not read as on");
    // The key is a flat one, beside `[[agents]]`, the person's own agents, which stay what they were.
    let both = Config::parse("agents_name_tabs = true\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n").unwrap();
    assert!(both.agents_name_tabs);
    assert_eq!(both.agents.len(), 1);
    assert!(!Config::parse(&template_line("agents_name_tabs")).unwrap().agents_name_tabs);
    before_the_first_table("agents_name_tabs");
}

#[test]
fn the_switch_for_naming_tabs_is_a_key_at_the_top_that_the_settings_write() {
    a_flat_switch_is_written_at_the_top("agents_name_tabs", Pick::AgentsNameTabs, |config| config.agents_name_tabs);
}

#[test]
fn what_an_agent_is_told_at_the_start_of_a_session_follows_the_two_switches() {
    let said = |tell_agents, agents_name_tabs| Config { tell_agents, agents_name_tabs, ..Config::default() }.session_note();
    assert_eq!(said(false, false), None, "the default says nothing");
    assert_eq!(said(true, false).as_deref(), Some(crate::hint::TEXT), "the note on is today's note, byte for byte");
    assert_eq!(said(true, true), Some(crate::hint::note(true)), "the note and the line that asks for a name");
    assert_eq!(said(false, true).as_deref(), Some(crate::hint::NAME_LINE), "naming asked for with the note off is that one line, not the five");
}

#[test]
fn the_reference_tells_agents_name_tabs() {
    let row = reference_row("agents_name_tabs");
    for word in ["`false`", "`cursio name`", "two to four lowercase words", "typed", "never replaced"] {
        assert!(row.contains(word), "the row of agents_name_tabs does not say {word}: {row}");
    }
}
