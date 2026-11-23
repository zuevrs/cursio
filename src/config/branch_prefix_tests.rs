//! The key `worktree_branch_prefix`: what the branch of a new Task begins with. Not set, it is `cursio/` as it always was; `""` is the choice of no prefix (the branch is the Task's name
//! alone) and is kept as that; the file's word is read and trimmed, a word that is no text costs the key and not the file, the line of the template where a person finds it, the row of
//! `docs/REFERENCE.md` that tells it, and what the settings write for it. What the prefix does to a plan is in `worktree::prefix_tests`, and the block that sets it is in `settings_ui`.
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
fn the_prefix_is_cursio_until_the_file_says_another_and_an_empty_one_is_kept_as_no_prefix() {
    assert_eq!(Config::default().worktree_branch_prefix, None, "not set by default");
    assert_eq!(Config::parse("").unwrap().worktree_branch_prefix, None, "an old file that says nothing keeps `cursio/`, as every new key does");
    assert_eq!(crate::worktree::prefix_of(None), "cursio/");
    assert_eq!(Config::parse("worktree_branch_prefix = \"rz/\"").unwrap().worktree_branch_prefix.as_deref(), Some("rz/"));
    assert_eq!(Config::parse("worktree_branch_prefix = \"  rz/ \"").unwrap().worktree_branch_prefix.as_deref(), Some("rz/"), "trimmed, as a folder or a name is");
    assert_eq!(
        Config::parse("worktree_branch_prefix = \"\"").unwrap().worktree_branch_prefix.as_deref(),
        Some(""),
        "an empty prefix is the choice of no prefix: it is not a key that is missing"
    );
    assert_eq!(
        Config::parse("worktree_branch_prefix = \"   \"").unwrap().worktree_branch_prefix.as_deref(),
        Some(""),
        "spaces alone are no prefix either, and not `cursio/`"
    );
    assert!(Config::parse("worktree_branch_prefix = 3").is_err(), "a number is no prefix: the strict reader refuses it");
    let template = Config::parse(&template_line("worktree_branch_prefix")).unwrap();
    assert_eq!(crate::worktree::prefix_of(template.worktree_branch_prefix.as_deref()), "cursio/", "the template's line is the default");
}

#[test]
fn a_wrong_value_for_the_prefix_costs_that_key_and_not_the_file() {
    let (config, problem) = load("branch-prefix-bad-value", "tabs = \"vertical\"\nworktree_branch_prefix = 7\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("worktree_branch_prefix") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.worktree_branch_prefix, None, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_the_prefix_writes_one_key_at_the_top_and_none_takes_it_out_again() {
    assert_eq!(
        Pick::WorktreeBranchPrefix(Some(" rz/ ".to_string())).changes(),
        [Change::Set { table: "", key: "worktree_branch_prefix", value: Setting::Text("rz/".to_string()) }],
        "trimmed, as the file is read"
    );
    assert_eq!(
        Pick::WorktreeBranchPrefix(Some(String::new())).changes(),
        [Change::Set { table: "", key: "worktree_branch_prefix", value: Setting::Text(String::new()) }],
        "no prefix is written, as `\"\"`: taking the key out would bring `cursio/` back"
    );
    assert_eq!(Pick::WorktreeBranchPrefix(None).changes(), [Change::Unset { table: "", key: "worktree_branch_prefix" }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let set = apply(start, &Pick::WorktreeBranchPrefix(Some("rz/".to_string())).changes()).unwrap();
        assert_eq!(Config::parse(&set).unwrap().worktree_branch_prefix.as_deref(), Some("rz/"), "{set}");
        assert!(set.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("worktree_branch_prefix = ")), "at the top of the file: {set}");
        assert_eq!(Config::parse(&set).unwrap().agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{set}");
        let none = apply(&set, &Pick::WorktreeBranchPrefix(Some(String::new())).changes()).unwrap();
        assert_eq!(Config::parse(&none).unwrap().worktree_branch_prefix.as_deref(), Some(""), "{none}");
        assert_eq!(none.lines().filter(|line| line.starts_with("worktree_branch_prefix")).count(), 1, "the same line, not a new one: {none}");
        let back = apply(&none, &Pick::WorktreeBranchPrefix(None).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().worktree_branch_prefix, None, "{back}");
        assert!(!back.lines().any(|line| line.starts_with("worktree_branch_prefix")), "the key is out of the file: {back}");
    }
}

#[test]
fn the_reference_tells_the_prefix() {
    let start = "| `worktree_branch_prefix` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for worktree_branch_prefix");
    for word in ["`cursio/`", "`\"\"`", "no prefix", "Branch prefix"] {
        assert!(row.contains(word), "the row of worktree_branch_prefix does not say {word}: {row}");
    }
}
