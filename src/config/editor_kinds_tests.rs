//! The table `[editor_kinds]` (Settings, Projects, `Editor for a kind of file`): the editor that a kind of file opens in. What an empty file says, what the file's words give, that a word that
//! is no word costs that key and not the file, the lines of the template and the row of `docs/REFERENCE.md` that tell it, and what the settings write for it. What it does to a door is in
//! `workspace::editor_kinds_tests`, and what the fold of the Projects page shows is in `settings_ui::window_tests::editor_kinds_row`.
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

#[test]
fn no_kind_of_file_has_an_editor_of_its_own_until_the_file_names_one() {
    assert!(Config::default().editor_kinds.is_empty(), "nothing is named by default: every file opens in the one editor");
    assert!(Config::parse("").unwrap().editor_kinds.is_empty(), "an old file that says nothing names nothing, as every new table does");
    assert!(Config::parse(TEMPLATE).unwrap().editor_kinds.is_empty(), "the template's lines are comments");
    let config = Config::parse("editor = \"vscode\"\n[editor_kinds]\nrust = \"zed\"\nmarkdown = \" Cursor \"\nswift = \"auto\"\npython = \"   \"\n").unwrap();
    assert_eq!(config.editor_kinds.word("rust"), Some("zed"));
    assert_eq!(config.editor_kinds.word("markdown"), Some("Cursor"), "the blanks round the word are not part of it");
    assert_eq!(config.editor_kinds.word("swift"), None, "auto is the one editor's, as a key that is left out");
    assert_eq!(config.editor_kinds.word("python"), None, "a blank is none");
    assert_eq!(config.editor_kinds.word("go"), None, "a kind that the file does not name is none");
    assert_eq!(config.editor_kinds.word("pascal"), None, "a word that is no kind is no kind's");
    assert!(!config.editor_kinds.is_empty());
    assert_eq!(config.editor.as_deref(), Some("vscode"), "the one editor is as the file says");
}

#[test]
fn a_word_that_is_no_word_for_a_kind_costs_that_key_and_not_the_file() {
    let (config, problem) = load("editor-kinds-bad-word", "tabs = \"vertical\"\n[editor_kinds]\nrust = 5\nmarkdown = \"zed\"\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("editor_kinds.rust") && problem.contains("line 3"), "the line says which key and where: {problem}");
    assert_eq!(config.editor_kinds.word("rust"), None, "the key that is wrong has its default, which is none");
    assert_eq!(config.editor_kinds.word("markdown"), Some("zed"), "the key beside it is used: {problem}");
    assert_eq!(config.tabs, TabsLayout::Vertical, "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_an_editor_for_a_kind_writes_one_key_in_the_table_and_takes_it_out_again() {
    assert_eq!(
        Pick::EditorKind("rust", " zed ".to_string()).changes(),
        [Change::Set { table: "editor_kinds", key: "rust", value: Setting::Text("zed".to_string()) }],
        "the word is written trimmed, in the table of the kinds"
    );
    for blank in ["", "  ", "auto", "Auto"] {
        assert_eq!(
            Pick::EditorKind("markdown", blank.to_string()).changes(),
            [Change::Unset { table: "editor_kinds", key: "markdown" }],
            "{blank:?} is the one editor's: the key is taken out and not written as auto"
        );
    }
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let before = Config::parse(start).unwrap();
        let set = apply(start, &Pick::EditorKind("rust", "zed".to_string()).changes()).unwrap();
        let set = apply(&set, &Pick::EditorKind("markdown", "vscode".to_string()).changes()).unwrap();
        let config = Config::parse(&set).unwrap();
        assert_eq!((config.editor_kinds.word("rust"), config.editor_kinds.word("markdown")), (Some("zed"), Some("vscode")), "{set}");
        assert_eq!(config.agents.len(), before.agents.len(), "the agents are as they were:\n{set}");
        assert_eq!(set.lines().filter(|line| line.trim() == "[editor_kinds]").count(), 1, "the table is made once:\n{set}");
        // Taken out one by one, the table that is left empty goes with the last, and the file is what it was.
        let one_left = apply(&set, &Pick::EditorKind("rust", "auto".to_string()).changes()).unwrap();
        let after = Config::parse(&one_left).unwrap();
        assert_eq!((after.editor_kinds.word("rust"), after.editor_kinds.word("markdown")), (None, Some("vscode")), "{one_left}");
        let none = apply(&one_left, &Pick::EditorKind("markdown", "".to_string()).changes()).unwrap();
        assert!(Config::parse(&none).unwrap().editor_kinds.is_empty(), "{none}");
        assert!(!none.lines().any(|line| line.trim() == "[editor_kinds]"), "the table that is left with no key is not left in the file:\n{none}");
    }
}

#[test]
fn the_template_and_the_reference_tell_the_editor_for_a_kind_of_file() {
    let lines: Vec<&str> = TEMPLATE.lines().filter(|line| line.starts_with("# [editor_kinds]")).collect();
    assert_eq!(lines.len(), 1, "the template has one line for the table of the kinds");
    let table = "[editor_kinds]\nrust = \"zed\"\nmarkdown = \"vscode\"\n";
    assert!(Config::parse(table).unwrap().editor_kinds.word("rust").is_some(), "the lines that the template shows are lines that read");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[editor_kinds]` |")).expect("REFERENCE.md has a row for the table editor_kinds, among the tables of their own");
    for word in ["`rust`", "`markdown`", "`editor`", "Editor for a kind of file", "folder"] {
        assert!(row.contains(word), "the row of editor_kinds does not say {word}: {row}");
    }
}
