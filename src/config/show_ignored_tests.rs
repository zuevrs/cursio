//! The key `show_ignored_files`: the Files panel lists what git leaves out (`node_modules`, `target`, build output) only after the person turned it on. What an empty file says, what the
//! file's words give, that a word that is not a switch costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells it, and
//! what the settings write for it. What the key does to the tree is in `disk_ignored_tests`.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is not touched by being read");
    let _ = std::fs::remove_dir_all(&dir);
    read
}

/// The template's own line for the key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

#[test]
fn ignored_files_are_left_out_of_the_files_panel_until_the_person_turns_them_on() {
    assert!(!Config::default().show_ignored_files, "off by default");
    assert!(!Config::parse("").unwrap().show_ignored_files, "an old file that says nothing has the key off, as every new key does");
    assert!(Config::parse("show_ignored_files = true").unwrap().show_ignored_files);
    assert!(!Config::parse("show_ignored_files = false").unwrap().show_ignored_files);
    assert!(Config::parse("show_ignored_files = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(!Config::parse(&template_line("show_ignored_files")).unwrap().show_ignored_files, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_show_ignored_files_costs_that_key_and_not_the_file() {
    let (config, problem) = load("show-ignored-bad-word", "tabs = \"vertical\"\nshow_ignored_files = \"always\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("show_ignored_files") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!config.show_ignored_files, "the key that is wrong has its default, which is off");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_show_ignored_files_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::ShowIgnoredFiles(true).changes(), [Change::Set { table: "", key: "show_ignored_files", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::ShowIgnoredFiles(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.show_ignored_files, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("show_ignored_files = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        // Turned off again it is the same line and not a new one.
        let off = apply(&on, &Pick::ShowIgnoredFiles(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().show_ignored_files, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("show_ignored_files")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_tells_show_ignored_files() {
    let start = "| `show_ignored_files` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for show_ignored_files");
    for word in ["`false`", "Files panel", "`.gitignore`", "`node_modules`", "Show ignored files"] {
        assert!(row.contains(word), "the row of show_ignored_files does not say {word}: {row}");
    }
}
