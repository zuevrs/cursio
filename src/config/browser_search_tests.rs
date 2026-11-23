//! The key `browser_search`: which engine the address field of the Browser searches with when what is typed is no address. DuckDuckGo until the file says another; the file's words are `duckduckgo`,
//! `google`, `bing` and `brave`; a word that is none of them costs the key and not the file; the line of the template where a person finds it, the row of `docs/REFERENCE.md` that
//! tells it, and what the settings write for it. What an engine's address is, is in `browser::stream::engine_tests`.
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
fn the_address_field_searches_with_duckduckgo_until_the_file_says_another_engine() {
    assert_eq!(Config::default().browser_search, SearchEngine::DuckDuckGo, "the engine that was always there");
    assert_eq!(Config::parse("").unwrap().browser_search, SearchEngine::DuckDuckGo, "an old file that says nothing keeps it, as every new key does");
    for (word, engine) in [("duckduckgo", SearchEngine::DuckDuckGo), ("google", SearchEngine::Google), ("bing", SearchEngine::Bing), ("brave", SearchEngine::Brave)] {
        assert_eq!(Config::parse(&format!("browser_search = \"{word}\"")).unwrap().browser_search, engine, "{word}");
        assert_eq!(engine.word(), word, "the word that the settings write is the word that is read");
    }
    assert!(Config::parse("browser_search = \"yahoo\"").is_err(), "a word that is no engine is refused by the strict reader, not read as the default");
    assert!(Config::parse("browser_search = true").is_err());
    assert_eq!(Config::parse(&template_line("browser_search")).unwrap().browser_search, SearchEngine::DuckDuckGo, "the template's line is the default");
}

#[test]
fn a_wrong_word_for_browser_search_costs_that_key_and_not_the_file() {
    let (config, problem) = load("browser-search-bad-word", "tabs = \"vertical\"\nbrowser_search = \"yahoo\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("browser_search") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.browser_search, SearchEngine::DuckDuckGo, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_the_engine_writes_one_key_at_the_top_whatever_the_file_has() {
    assert_eq!(Pick::BrowserSearch(SearchEngine::Google).changes(), [Change::Set { table: "", key: "browser_search", value: Setting::Text("google".to_string()) }]);
    assert_eq!(Pick::BrowserSearch(SearchEngine::DuckDuckGo).changes(), [Change::Set { table: "", key: "browser_search", value: Setting::Text("duckduckgo".to_string()) }], "the choice of the usual engine is written, as the panel's `auto` is");
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for start in [TEMPLATE, own_agents, ""] {
        for engine in [SearchEngine::Google, SearchEngine::Bing, SearchEngine::Brave] {
            let set = apply(start, &Pick::BrowserSearch(engine).changes()).unwrap();
            assert_eq!(Config::parse(&set).unwrap().browser_search, engine, "{set}");
            assert!(set.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("browser_search = ")), "at the top of the file: {set}");
            assert_eq!(Config::parse(&set).unwrap().agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{set}");
            // Another engine is the same line and not a new one.
            let other = apply(&set, &Pick::BrowserSearch(SearchEngine::Google).changes()).unwrap();
            assert_eq!(other.lines().filter(|line| line.starts_with("browser_search")).count(), 1, "{other}");
            let back = apply(&set, &Pick::BrowserSearch(SearchEngine::DuckDuckGo).changes()).unwrap();
            assert_eq!(Config::parse(&back).unwrap().browser_search, SearchEngine::DuckDuckGo, "{back}");
            assert_eq!(back.lines().filter(|line| line.starts_with("browser_search")).count(), 1, "{back}");
        }
    }
}

#[test]
fn the_reference_tells_browser_search() {
    let start = "| `browser_search` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for browser_search");
    for word in ["`duckduckgo`", "`google`", "`bing`", "`brave`", "address", "never search", "Search engine"] {
        assert!(row.contains(word), "the row of browser_search does not say {word}: {row}");
    }
}
