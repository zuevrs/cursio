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

// ---- t4: the five lines of the note are five switches -------------------------------------------------------------------------------

/// The config that says `tell_agents` is on and this line is off, as a person writes it in the file.
fn without(line: crate::hint::Line) -> Config {
    Config::parse(&format!("tell_agents = true\n{} = false\n", line.key())).unwrap()
}

#[test]
fn the_five_lines_of_the_note_are_on_until_the_person_turns_one_off() {
    use crate::hint::Line;
    for line in Line::SWITCHED {
        let key = line.key();
        assert!(Config::default().tells(line), "{key} is on in the default");
        assert!(Config::parse("").unwrap().tells(line), "{key} is on for an empty file");
        assert!(Config::parse(&format!("{key} = true")).unwrap().tells(line));
        assert!(!Config::parse(&format!("{key} = false")).unwrap().tells(line));
        assert!(Config::parse(&format!("{key} = \"no\"")).is_err(), "a word that is not a switch is refused, not read as on");
        // The template's line is the default, as a person uncomments it, and stands among the flat keys.
        assert!(Config::parse(&template_line(key)).unwrap().tells(line), "{key}: the template says what the default is");
        before_the_first_table(key);
        let row = reference_row(key);
        assert!(row.contains("`true`") && row.contains("note"), "the row of {key} does not say what it is: {row}");
    }
    // The line that asks for a name is the sixth, and has the switch it had: it is not one of the five.
    assert!(!Line::SWITCHED.contains(&Line::Name));
    assert_eq!(Line::Name.key(), "agents_name_tabs");
}

#[test]
fn a_switch_of_a_line_is_a_key_at_the_top_that_the_settings_write() {
    use crate::hint::Line;
    a_flat_switch_is_written_at_the_top("tell_where", |on| Pick::TellLine(Line::Where, on), |config| config.tell_where);
    a_flat_switch_is_written_at_the_top("tell_act", |on| Pick::TellLine(Line::Act, on), |config| config.tell_act);
    a_flat_switch_is_written_at_the_top("tell_plugins", |on| Pick::TellLine(Line::Plugins, on), |config| config.tell_plugins);
    a_flat_switch_is_written_at_the_top("tell_pictures", |on| Pick::TellLine(Line::Pictures, on), |config| config.tell_pictures);
    a_flat_switch_is_written_at_the_top("tell_sender", |on| Pick::TellLine(Line::Sender, on), |config| config.tell_sender);
}

#[test]
fn the_note_is_put_together_from_the_switches_and_all_on_is_todays_note_byte_for_byte() {
    use crate::hint::{Kept, Line};
    let on = Config { tell_agents: true, ..Config::default() };
    assert_eq!(on.session_note().as_deref(), Some(crate::hint::TEXT), "all on is the note as it always was");
    assert_eq!(crate::hint::note_of(on.note_kept()), crate::hint::TEXT, "and the one function that puts a note together says it too");
    assert_eq!(on.note_kept(), Kept::TODAY);

    // A switch off takes out its line and only its line; the other four keep their words and their order.
    for line in Line::SWITCHED {
        let note = without(line).session_note().expect("four lines are left");
        let expected: Vec<&str> = crate::hint::LINES.iter().copied().filter(|said| *said != line.text()).collect();
        assert_eq!(note, expected.join("\n"), "{}", line.key());
        assert!(!note.contains(line.text()) && note.lines().count() == 4, "{}: {note}", line.key());
    }
}

#[test]
fn a_note_with_no_line_is_no_note_and_naming_asked_for_is_that_one_line_whatever_the_five_say() {
    let all_off = "tell_where = false\ntell_act = false\ntell_plugins = false\ntell_pictures = false\ntell_sender = false\n";
    let said = |file: &str| Config::parse(file).unwrap().session_note();
    assert_eq!(said(&format!("tell_agents = true\n{all_off}")), None, "the note is on and every line is off: nothing is told");
    assert_eq!(
        said(&format!("tell_agents = true\nagents_name_tabs = true\n{all_off}")).as_deref(),
        Some(crate::hint::NAME_LINE),
        "the line that asks for a name is still said"
    );
    // The note off: the five switches choose lines of a note that is not said, so they change nothing.
    assert_eq!(said(all_off), None);
    assert_eq!(said(&format!("agents_name_tabs = true\n{all_off}")).as_deref(), Some(crate::hint::NAME_LINE));
    assert_eq!(said("agents_name_tabs = true\ntell_act = false\n").as_deref(), Some(crate::hint::NAME_LINE), "off is the naming line alone, as before");
}

#[test]
fn the_naming_line_comes_last_and_the_switches_leave_the_order_of_the_lines_alone() {
    use crate::hint::Line;
    let config = Config::parse("tell_agents = true\nagents_name_tabs = true\ntell_plugins = false\n").unwrap();
    let note = config.session_note().expect("a note");
    let lines: Vec<&str> = note.lines().collect();
    assert_eq!(lines, [Line::Where.text(), Line::Act.text(), Line::Pictures.text(), Line::Sender.text(), Line::Name.text()]);
}

#[test]
fn the_reference_tells_the_five_lines_and_the_switches_that_keep_them() {
    for (key, word) in [("tell_where", "Cursio pane"), ("tell_act", "start or message"), ("tell_plugins", "plugin"), ("tell_pictures", "picture"), ("tell_sender", "another agent")] {
        let row = reference_row(key);
        assert!(row.contains(word), "the row of {key} does not say {word}: {row}");
    }
}
