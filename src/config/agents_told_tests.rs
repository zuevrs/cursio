//! The keys of the pack "agents you can name and hear" (`build105`): what an empty file says, what the file's words give, the line of the
//! template where a person finds the key, and the row of `docs/REFERENCE.md` that tells it. A key of this pack is added here with its tests.
use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The words of the line that asks for a name, as the briefing says them on an agent's own screen (they were `hint::NAME_LINE`).
fn name_words() -> String {
    crate::briefing::fact_words(crate::briefing::Fact::Name, crate::briefing::Surface::Terminal)
}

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
    // Mended to the new fact (`pack_agents_one_briefing_1128`): the note is built by `briefing` and says six facts where it said five lines (the line for acting says the manual and when to act); "today's note" is
    // the note with the naming line off, and it is the same for every place that tells it.
    assert_eq!(said(true, false), Some(crate::hint::note(false)), "the note on is today's note, byte for byte");
    assert_eq!(said(true, true), Some(crate::hint::note(true)), "the note and the line that asks for a name");
    assert_eq!(said(false, true), Some(name_words()), "naming asked for with the note off is that one line, not the five");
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
    assert_eq!(on.session_note(), Some(crate::hint::note(false)), "all on is the note of today");
    assert_eq!(crate::hint::note_of(on.note_kept()), crate::hint::note(false), "and the one function that puts a note together says it too");
    assert_eq!(on.note_kept(), Kept::TODAY);

    // A switch off takes out its line and only its line; the other four keep their words and their order. Mended to the new fact: a line holds the facts that its switch keeps (the line for acting
    // holds two), so the count is of facts, not of lines.
    for line in Line::SWITCHED {
        let note = without(line).session_note().expect("four lines are left");
        let expected: Vec<String> = Line::SWITCHED.iter().filter(|other| **other != line).map(|other| other.text()).collect();
        assert_eq!(note, expected.join("\n"), "{}", line.key());
        assert!(!note.contains(&line.text()), "{}: {note}", line.key());
        assert_eq!(note.lines().count(), crate::briefing::Fact::CORE.len() - line.facts().len(), "{}: {note}", line.key());
    }
}

#[test]
fn a_note_with_no_line_is_no_note_and_naming_asked_for_is_that_one_line_whatever_the_five_say() {
    let all_off = "tell_where = false\ntell_act = false\ntell_plugins = false\ntell_pictures = false\ntell_sender = false\n";
    let said = |file: &str| Config::parse(file).unwrap().session_note();
    assert_eq!(said(&format!("tell_agents = true\n{all_off}")), None, "the note is on and every line is off: nothing is told");
    assert_eq!(
        said(&format!("tell_agents = true\nagents_name_tabs = true\n{all_off}")),
        Some(name_words()),
        "the line that asks for a name is still said"
    );
    // The note off: the five switches choose lines of a note that is not said, so they change nothing.
    assert_eq!(said(all_off), None);
    assert_eq!(said(&format!("agents_name_tabs = true\n{all_off}")), Some(name_words()));
    assert_eq!(said("agents_name_tabs = true\ntell_act = false\n"), Some(name_words()), "off is the naming line alone, as before");
}

#[test]
fn the_naming_line_comes_last_and_the_switches_leave_the_order_of_the_lines_alone() {
    use crate::hint::Line;
    let config = Config::parse("tell_agents = true\nagents_name_tabs = true\ntell_plugins = false\n").unwrap();
    let note = config.session_note().expect("a note");
    let lines: Vec<&str> = note.lines().collect();
    let expected: Vec<String> = [Line::Where, Line::Act, Line::Pictures, Line::Sender, Line::Name].iter().map(|line| line.text()).collect();
    assert_eq!(lines.join("\n"), expected.join("\n"));
}

#[test]
fn the_reference_tells_the_five_lines_and_the_switches_that_keep_them() {
    for (key, word) in [("tell_where", "Cursio pane"), ("tell_act", "start or message"), ("tell_plugins", "plugin"), ("tell_pictures", "picture"), ("tell_sender", "another agent")] {
        let row = reference_row(key);
        assert!(row.contains(word), "the row of {key} does not say {word}: {row}");
    }
}

// ---- t6: the master switch of remote control ------------------------------------------------------------------------------------------

#[test]
fn remote_control_is_on_until_the_person_turns_it_off() {
    assert!(Config::default().remote_control);
    assert!(Config::parse("").unwrap().remote_control);
    assert!(Config::parse("remote_control = true").unwrap().remote_control);
    assert!(!Config::parse("remote_control = false").unwrap().remote_control);
    assert!(Config::parse("remote_control = \"off\"").is_err(), "a word that is not a switch is refused, not read as on");
    // A flat key, beside `[[agents]]`, the person's own agents, which stay what they were.
    let both = Config::parse("remote_control = false\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n").unwrap();
    assert!(!both.remote_control);
    assert_eq!(both.agents.len(), 1);
    // The template's line is today's behaviour, before the first table; the reference has the row, at its default.
    assert!(Config::parse(&template_line("remote_control")).unwrap().remote_control);
    before_the_first_table("remote_control");
    assert!(reference_row("remote_control").starts_with("| `remote_control` | `true` |"), "{}", reference_row("remote_control"));
}

#[test]
fn a_pick_of_the_master_switch_writes_its_own_key_at_the_top_and_leaves_the_caps_words_where_they_are() {
    a_flat_switch_is_written_at_the_top("remote_control", Pick::RemoteControl, |config| config.remote_control);
    let start = "agents_may_focus = true\n\n[orchestration]\nenabled = true\nmax_children = 9\n";
    let off = apply(start, &Pick::RemoteControl(false).changes()).unwrap();
    assert!(!Config::parse(&off).unwrap().remote_control, "{off}");
    // The caps are shut in what is read, and in no word of the file: turned on again, each is as it was set.
    assert!(off.contains("agents_may_focus = true") && off.contains("enabled = true") && off.contains("max_children = 9"), "{off}");
    let on = apply(&off, &Pick::RemoteControl(true).changes()).unwrap();
    let back = Config::parse(&on).unwrap();
    assert!(back.remote_control && back.agents_may_focus && back.orchestration.enabled && back.orchestration.max_children == 9, "{on}");
}

/// The table that the pack asks for: each cap as the person wrote it and as it is in force, for every setting of the master (not said, on,
/// off), every setting of the two switches and each level of the Tools page.
#[test]
fn each_cap_stands_as_set_while_the_master_is_on_and_is_shut_while_it_is_off() {
    use crate::config::{ChatTools, ToolsSet};
    let sets = [("panes", ToolsSet::Panes, ChatTools::Panes), ("look", ToolsSet::Look, ChatTools::Read), ("screen", ToolsSet::Screen, ChatTools::All)];
    let mut rows = 0;
    for master in [None, Some(true), Some(false)] {
        for focus in [false, true] {
            for starts in [false, true] {
                for (word, set, level) in sets {
                    let said = master.map_or(String::new(), |on| format!("remote_control = {on}\n"));
                    let text = format!("{said}agents_may_focus = {focus}\n[orchestration]\nenabled = {starts}\n[tools]\nset = \"{word}\"\n");
                    let config = Config::parse(&text).unwrap();
                    let on = master != Some(false);
                    let at = format!("master {master:?}, may_focus {focus}, starts {starts}, tools {word}");
                    assert_eq!(config.remote_control, on, "{at}");
                    assert_eq!(config.agents_may_focus, on && focus, "{at}");
                    assert_eq!(config.orchestration.enabled, on && starts, "{at}");
                    assert_eq!(config.tools.set, set, "the Tools page keeps the person's own word; what it gives is shut: {at}");
                    assert_eq!(config.chat_tools(), if on { level } else { ChatTools::None }, "{at}");
                    // What the window and the command line ask: a tab comes forward only when the cap is open and the master is on.
                    assert_eq!(focus_for(config.agents_may_focus, true), if on && focus { Focus::Go } else { Focus::Ask }, "{at}");
                    rows += 1;
                }
            }
        }
    }
    assert_eq!(rows, 36, "three masters, two switches, two switches, three levels");
}

#[test]
fn a_thread_is_given_none_of_the_tools_while_the_master_is_off_whatever_the_file_or_a_folder_asks() {
    use crate::config::ChatTools;
    let asked = "chat_tools = \"all\"\n";
    assert_eq!(Config::parse(asked).unwrap().chat_tools(), ChatTools::All);
    let shut = Config::parse(&format!("remote_control = false\n{asked}")).unwrap();
    assert_eq!((shut.chat_tools, shut.chat_tools()), (Some(ChatTools::All), ChatTools::None), "the file's own word is kept; what it gives is none");
    // A folder may lower the level and never raise it past the general one, which is none while the master is off.
    let project = crate::testkit::whole("/tmp/cursio-t6-remote-control");
    let table = format!("chat_tools = \"all\"\n[projects.\"{}\"]\nchat_tools = \"read\"\n", crate::testkit::in_toml(std::path::Path::new(&project)));
    let folder = std::path::Path::new(&project).join("src");
    assert_eq!(Config::parse(&table).unwrap().for_folder(&folder).chat_tools, ChatTools::Read, "a folder may lower it");
    assert_eq!(Config::parse(&format!("remote_control = false\n{table}")).unwrap().for_folder(&folder).chat_tools, ChatTools::None);
}

#[test]
fn a_start_is_refused_in_the_same_words_whether_its_own_switch_or_the_master_is_off() {
    use crate::server::{check_orchestration_caps, orchestration_off_refusal};
    let master_off = Config::parse("remote_control = false\n").unwrap();
    let cap_off = Config::parse("[orchestration]\nenabled = false\n").unwrap();
    let words = orchestration_off_refusal();
    assert!(words.starts_with("refused: subagent orchestration is disabled, so no agent may start agents here"), "{words}");
    for config in [&master_off, &cap_off] {
        assert_eq!(check_orchestration_caps(&config.orchestration, &[], Some(7)), Err(words.clone()));
    }
    // A start by a person has no Manager and is never asked; with both open a start by an agent is let through.
    assert_eq!(check_orchestration_caps(&master_off.orchestration, &[], None), Ok(()));
    assert_eq!(check_orchestration_caps(&Config::default().orchestration, &[], Some(7)), Ok(()));
    // The numbers of the caps are the file's own, shut or not.
    let kept = Config::parse("remote_control = false\n[orchestration]\nmax_depth = 2\nmax_children = 9\nmax_tab_panes = 5\n").unwrap();
    assert_eq!((kept.orchestration.max_depth, kept.orchestration.max_children, kept.orchestration.max_tab_panes), (2, 9, 5));
}
