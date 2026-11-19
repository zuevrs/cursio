//! The key `draw_visuals`: a reply draws the visuals that an agent wrote only after the person turned them on. What an empty file says, what the file's words give, that a word
//! that is not a switch costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells it, and what the settings
//! write for it. What the key does to a Thread is in `chat_ui::visual`, and what it does to the first prompt of a session is in `acp/tests/system_paragraph.rs`.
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
fn visuals_are_not_drawn_until_the_person_turns_them_on() {
    assert!(!Config::default().draw_visuals, "off by default");
    assert!(!Config::parse("").unwrap().draw_visuals, "an old file that says nothing has the key off, as every new key is");
    assert!(Config::parse("draw_visuals = true").unwrap().draw_visuals);
    assert!(!Config::parse("draw_visuals = false").unwrap().draw_visuals);
    assert!(Config::parse("draw_visuals = \"yes\"").is_err(), "a word that is not a switch is refused by the strict reader, not read as on");
    assert!(!Config::parse(&template_line("draw_visuals")).unwrap().draw_visuals, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_draw_visuals_costs_that_key_and_not_the_file() {
    let (config, problem) = load("draw-visuals-bad-word", "tabs = \"vertical\"\ndraw_visuals = \"always\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("draw_visuals") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert!(!config.draw_visuals, "the key that is wrong has its default, which is off");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_draw_visuals_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::DrawVisuals(true).changes(), [Change::Set { table: "", key: "draw_visuals", value: Setting::Bool(true) }]);
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let on = apply(start, &Pick::DrawVisuals(true).changes()).unwrap();
        let config = Config::parse(&on).unwrap();
        assert!(config.draw_visuals, "{on}");
        assert!(on.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("draw_visuals = true")), "{on}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{on}");
        // Turned off again it is the same line and not a new one.
        let off = apply(&on, &Pick::DrawVisuals(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().draw_visuals, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("draw_visuals")).count(), 1, "{off}");
    }
}

#[test]
fn the_reference_tells_draw_visuals() {
    let start = "| `draw_visuals` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for draw_visuals");
    for word in ["`false`", "`visual`", "no network", "no files", "no clipboard", "no cookies", "640 points", "256 KB", "stops answering", "Claude Code and Codex", "`client_prompt`", "Draw visuals in replies"] {
        assert!(row.contains(word), "the row of draw_visuals does not say {word}: {row}");
    }
}
