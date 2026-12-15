//! The key `agents_may_switch_mode`: a request of an agent to go into Plan mode is answered for the person only after the person turned the switch on. What an empty file says, what the file's
//! words give, that a word that is not a switch costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells it, and what the
//! settings write for it, to a file on the disk as well as to text. What the key does to a request is in `acp/mode_switch.rs` and `acp/tests/mode_switch.rs`.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{self, Change, Pick, Setting, apply};
use crate::testkit::small::{load_config as load, template_line};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn no_request_is_answered_for_the_person_until_the_switch_is_turned_on() {
    assert!(!Config::default().agents_may_switch_mode, "off by default");
    assert!(!Config::parse("").unwrap().agents_may_switch_mode, "an old file that says nothing has the key off, as every new key is");
    assert!(Config::parse("agents_may_switch_mode = true").unwrap().agents_may_switch_mode);
    assert!(!Config::parse("agents_may_switch_mode = false").unwrap().agents_may_switch_mode);
    assert!(Config::parse("agents_may_switch_mode = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(!Config::parse(&template_line("agents_may_switch_mode")).unwrap().agents_may_switch_mode, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_agents_may_switch_mode_costs_that_key_and_not_the_file() {
    let (config, problem) = load("agents-may-switch-mode-bad-word", "tabs = \"vertical\"\nagents_may_switch_mode = \"always\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("agents_may_switch_mode") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!config.agents_may_switch_mode, "the key that is wrong has its default, which is off");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_agents_may_switch_mode_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::AgentsMaySwitchMode(true).changes(), [Change::Set { table: "", key: "agents_may_switch_mode", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::AgentsMaySwitchMode(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.agents_may_switch_mode, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("agents_may_switch_mode = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        // Turned off again it is the same line and not a new one.
        let off = apply(&on, &Pick::AgentsMaySwitchMode(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().agents_may_switch_mode, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("agents_may_switch_mode")).count(), 1, "{off}");
    }
}

/// The settings write the key to the file the way they write every other (the one writer of the config, which keeps the file's own lines and its link and puts the new text down whole), and
/// the reader that the window and the session of a Thread both use takes it from there.
#[test]
fn the_key_is_written_to_the_file_on_the_disk_and_read_back_from_it() {
    let dir = kit::folder("agents-may-switch-mode-disk");
    let file = dir.join("config.toml");
    std::fs::write(&file, "# mine\ntabs = \"vertical\"\n").unwrap();
    config_edit::save_in(&file, &Pick::AgentsMaySwitchMode(true).changes()).unwrap();
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.starts_with("# mine\ntabs = \"vertical\"\n"), "what the person wrote stays where it was: {written}");
    assert_eq!(written.lines().filter(|line| line.starts_with("agents_may_switch_mode = true")).count(), 1, "{written}");
    let (config, problem) = Config::load_from(&file);
    assert!(problem.is_none(), "{problem:?}");
    assert!(config.agents_may_switch_mode && config.tabs == TabsLayout::Vertical);
    config_edit::save_in(&file, &Pick::AgentsMaySwitchMode(false).changes()).unwrap();
    let (config, problem) = Config::load_from(&file);
    assert!(problem.is_none() && !config.agents_may_switch_mode, "turned off again: {problem:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_reference_tells_agents_may_switch_mode() {
    let start = "| `agents_may_switch_mode` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for agents_may_switch_mode");
    for word in ["`false`", "Plan mode", "`EnterPlanMode`", "Switched to Plan mode", "no more than", "Plan mode without asking"] {
        assert!(row.contains(word), "the row of agents_may_switch_mode does not say {word}: {row}");
    }
}
