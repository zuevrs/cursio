//! The key `browser_zoom`: how far a page of the Browser is zoomed when it opens, in percent. 100 (a page as it is) until the file says another; a number is kept between 50 and 300, the two
//! ends of the steps that a page's own zoom goes by; a value that is no whole number costs the key and not the file; the line of the template where a person finds it, the row of
//! `docs/REFERENCE.md` that tells it, and what the settings write for it. What it does to a page is in `workspace::browser_view::native_pane::zoom_tests`, and the row that sets it is in
//! `settings_ui`.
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
fn a_page_opens_at_its_own_size_until_the_file_says_another_zoom_and_the_number_is_kept_between_the_two_ends() {
    assert_eq!(Config::default().browser_zoom, 100, "a page as it is");
    assert_eq!(Config::parse("").unwrap().browser_zoom, 100, "an old file that says nothing keeps it, as every new key does");
    assert_eq!(Config::parse("browser_zoom = 125").unwrap().browser_zoom, 125);
    assert_eq!(Config::parse("browser_zoom = 50").unwrap().browser_zoom, 50);
    assert_eq!(Config::parse("browser_zoom = 300").unwrap().browser_zoom, 300);
    assert_eq!(Config::parse("browser_zoom = 10").unwrap().browser_zoom, 50, "below the smallest step is the smallest");
    assert_eq!(Config::parse("browser_zoom = 0").unwrap().browser_zoom, 50, "a page is never zoomed to nothing");
    assert_eq!(Config::parse("browser_zoom = 4000").unwrap().browser_zoom, 300, "above the largest step is the largest");
    assert!(Config::parse("browser_zoom = \"big\"").is_err(), "a word is no zoom: the strict reader refuses it");
    assert!(Config::parse("browser_zoom = 1.5").is_err(), "a percent is a whole number: 1.5 would be read as 2 and mean 150");
    assert!(Config::parse("browser_zoom = -20").is_err());
    assert_eq!(Config::parse(&template_line("browser_zoom")).unwrap().browser_zoom, 100, "the template's line is the default");
}

#[test]
fn a_wrong_value_for_browser_zoom_costs_that_key_and_not_the_file() {
    let (config, problem) = load("browser-zoom-bad-value", "tabs = \"vertical\"\nbrowser_zoom = \"big\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("browser_zoom") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.browser_zoom, 100, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_the_zoom_writes_one_whole_number_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::BrowserZoom(125).changes(), [Change::Set { table: "", key: "browser_zoom", value: Setting::Int(125) }]);
    assert_eq!(Pick::BrowserZoom(100).changes(), [Change::Set { table: "", key: "browser_zoom", value: Setting::Int(100) }], "the choice of a page as it is is written, as the panel's `auto` is");
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        let set = apply(start, &Pick::BrowserZoom(150).changes()).unwrap();
        let config = Config::parse(&set).unwrap();
        assert_eq!(config.browser_zoom, 150, "{set}");
        assert!(set.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("browser_zoom = 150")), "at the top of the file: {set}");
        assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{set}");
        // Another zoom is the same line and not a new one.
        let again = apply(&set, &Pick::BrowserZoom(90).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().browser_zoom, 90, "{again}");
        assert_eq!(again.lines().filter(|line| line.starts_with("browser_zoom")).count(), 1, "{again}");
    }
}

#[test]
fn the_reference_tells_browser_zoom() {
    let start = "| `browser_zoom` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for browser_zoom");
    for word in ["`100`", "percent", "`50`", "`300`", "Actual size", "Default zoom"] {
        assert!(row.contains(word), "the row of browser_zoom does not say {word}: {row}");
    }
}
