//! The key `file_icons` (`build148`): how the icon of a file is drawn in the Files tree and in the Changes list. `calm` unless the file says
//! `colour`; a key at the top of the file; what the choice of Settings, Appearance writes (and takes out again for `calm`, the way it was);
//! told in the template and in `docs/REFERENCE.md`.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_or_a_word_that_is_not_one_has_the_calm_icons() {
    assert_eq!(Config::default().file_icons, FileIcons::Calm);
    assert_eq!(Config::parse("").unwrap().file_icons, FileIcons::Calm, "a file that says nothing leaves it calm");
    assert_eq!(Config::parse("file_icons = \"calm\"").unwrap().file_icons, FileIcons::Calm);
    assert_eq!(Config::parse("file_icons = \"colour\"").unwrap().file_icons, FileIcons::Colour);
    assert_eq!(Config::parse("file_icons = \"color\"").unwrap().file_icons, FileIcons::Colour, "the other spelling is read as well");
    for wrong in ["\"quiet\"", "\"Colour\"", "true", "1", "[]"] {
        assert!(Config::parse(&format!("file_icons = {wrong}")).is_err(), "{wrong} is not a word of the key");
    }
}

#[test]
fn a_wrong_word_costs_that_key_and_not_the_file() {
    let dir = kit::folder("file-icons-bad-word");
    let path = dir.join("config.toml");
    let text = "tabs = \"vertical\"\nfile_icons = \"quiet\"\nglass = true\n";
    std::fs::write(&path, text).unwrap();
    let (config, problem) = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("file_icons") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.file_icons, FileIcons::Calm, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn colour_writes_one_key_at_the_top_and_calm_takes_it_out_again_whatever_the_file_has() {
    assert_eq!(Pick::FileIcons(FileIcons::Colour).changes(), [Change::Set { table: "", key: "file_icons", value: Setting::Text("colour".to_string()) }]);
    assert_eq!(Pick::FileIcons(FileIcons::Calm).changes(), [Change::Unset { table: "", key: "file_icons" }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::FileIcons(FileIcons::Colour).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert_eq!(config.file_icons, FileIcons::Colour, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line == "file_icons = \"colour\""), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        let off = apply(&on, &Pick::FileIcons(FileIcons::Calm).changes()).unwrap();
        assert_eq!(Config::parse(&off).unwrap().file_icons, FileIcons::Calm, "{off}");
        assert!(!off.lines().any(|line| line.starts_with("file_icons")), "calm leaves no line of its own:\n{off}");
        assert_eq!(Config::parse(&off).unwrap().agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{off}");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_before_the_first_table_and_it_parses() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# file_icons = ")).collect();
    assert_eq!(lines, ["# file_icons = \"calm\""], "the key stands once, at its default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with("# file_icons = ")).unwrap();
    assert!(at < first_table, "a key at the top of the file, not one of a table");
    let line = format!("{}\n", &lines[0][2..]);
    assert_eq!(Config::parse(&line).unwrap().file_icons, FileIcons::Calm, "the line says what is already so");
    let about: String = TEMPLATE.lines().skip(at.saturating_sub(4)).take(4).collect::<Vec<_>>().join(" ");
    for word in ["calm", "colour", "Changes list", "tests"] {
        assert!(about.contains(word), "the template does not say `{word}`: {about}");
    }
}

#[test]
fn the_reference_says_what_the_key_does_and_what_its_default_is() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `file_icons` |")).expect("REFERENCE.md has a row for file_icons");
    assert!(row.contains("| `\"calm\"` |"), "the default: {row}");
    for word in ["`colour`", "`src`, `docs`, `tests` or `assets`", "3 to 1", "before its name", "File icons", "Use colour file icons"] {
        assert!(row.contains(word), "the row of file_icons does not say {word}: {row}");
    }
}
