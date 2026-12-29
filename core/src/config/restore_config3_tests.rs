//! The third pass of `night_restore_old_state`, for `config.toml`: the keys that came after `restore_config2_tests` (`config_f198fb60.toml`,
//! made by hand from the Config of that commit), read as a Windows editor leaves the file, and the word of a newer build for each of them that this
//! build does not read: it costs that key, and what else the file says is used.

use super::*;

const MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

const NEWEST: &str = include_str!("fixtures/config_f198fb60.toml");

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-config3-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `bytes` as the config file of a folder of its own, loaded as the window loads it.
fn load(name: &str, bytes: &[u8]) -> (Config, Option<String>) {
    let dir = folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, bytes).unwrap();
    let loaded = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(dir);
    loaded
}

/// Every key of the fixture, as the file says it.
fn read_as_said(what: &str, (config, problem): (Config, Option<String>)) {
    assert_eq!(problem, None, "{what}: a key of those days was left out");
    assert_eq!((config.language, config.client_prompt, config.thread_ci_lines), (Language::Ru, ClientPrompt::Off, Some(false)), "{what}");
    assert_eq!((config.chrome_when_list_away, config.browser_view), (Some(ChromeWhenListAway::Always), Some(BrowserView::Mirror)), "{what}");
    assert_eq!((config.rail.tile_keys, config.rail.haptics, config.rail.peeks), (false, false, RailPeeks::Never), "{what}");
    assert_eq!(config.orchestration.helpers_open, HelpersOpen::Beside, "{what}");
    // The order of the computers is the key's, and the tables stay as they were written.
    let names: Vec<_> = config.machines.iter().map(|machine| machine.name.as_str()).collect();
    assert_eq!(names, ["build", "devbox"], "{what}");
}

#[test]
fn the_config_of_the_newest_commit_since_the_second_pass_is_read_key_by_key() {
    read_as_said("as it is", load("newest", NEWEST.as_bytes()));
}

#[test]
fn that_config_is_read_as_it_says_with_the_line_ends_of_windows_and_a_byte_order_mark_in_front() {
    let crlf = NEWEST.replace('\n', "\r\n");
    read_as_said("lines that end as Windows ends them", load("crlf", crlf.as_bytes()));
    read_as_said("with the mark", load("mark", &[&MARK[..], NEWEST.as_bytes()].concat()));
    read_as_said("with the mark and the line ends of Windows", load("mark-crlf", &[&MARK[..], crlf.as_bytes()].concat()));
}

/// The key as a file spells it: the table it is in (none at the top), the key, and a word of it that no build reads.
type Word = (&'static str, &'static str, &'static str);

const WORDS_OF_A_NEWER_BUILD: [Word; 10] = [
    ("", "language", "\"de\""),
    ("", "client_prompt", "\"ask\""),
    ("", "chrome_when_list_away", "\"never\""),
    ("", "browser_view", "\"both\""),
    ("", "thread_ci_lines", "\"quiet\""),
    ("", "machine_order", "\"build\""),
    ("rail", "peeks", "\"sometimes\""),
    ("rail", "haptics", "\"soft\""),
    ("rail", "tile_keys", "2"),
    ("orchestration", "helpers_open", "\"window\""),
];

/// A file of the settings that a build reads, with the words in front of it put in the place their tables ask for.
fn file_with(words: &[Word]) -> String {
    let mut text = String::from("check_updates = true\n");
    for (_, key, word) in words.iter().filter(|(table, _, _)| table.is_empty()) {
        text.push_str(&format!("{key} = {word}\n"));
    }
    text.push_str("\n[notifications]\nbanner_buttons = false\n");
    for table in ["rail", "orchestration"] {
        let lines: Vec<String> = words.iter().filter(|(of, _, _)| *of == table).map(|(_, key, word)| format!("{key} = {word}")).collect();
        if !lines.is_empty() {
            text.push_str(&format!("\n[{table}]\n{}\n", lines.join("\n")));
        }
    }
    text.push_str("\n[[machine]]\nname = \"devbox\"\nhost = \"me@devbox.example.com\"\n");
    text
}

/// What the rest of the file says, which a word that is left out must not take with it.
fn the_rest_is_used(what: &str, config: &Config) {
    assert_eq!((config.check_updates, config.notifications.banner_buttons), (Some(true), false), "{what}: the rest of the file is not used");
    assert_eq!(config.machines.len(), 1, "{what}: the computer of the file is not used");
}

/// Whether the key reads as it does when the file says nothing of it, which is what a key that was left out has.
fn is_as_unsaid(key: &str, config: &Config, unsaid: &Config) -> bool {
    match key {
        "language" => config.language == unsaid.language,
        "client_prompt" => config.client_prompt == unsaid.client_prompt,
        "chrome_when_list_away" => config.chrome_when_list_away == unsaid.chrome_when_list_away,
        "browser_view" => config.browser_view == unsaid.browser_view,
        "thread_ci_lines" => config.thread_ci_lines == unsaid.thread_ci_lines,
        "machine_order" => config.machine_order == unsaid.machine_order,
        "peeks" => config.rail.peeks == unsaid.rail.peeks,
        "haptics" => config.rail.haptics == unsaid.rail.haptics,
        "tile_keys" => config.rail.tile_keys == unsaid.rail.tile_keys,
        "helpers_open" => config.orchestration.helpers_open == unsaid.orchestration.helpers_open,
        other => panic!("the key {other} has no word of what it reads as when it is left out: add it"),
    }
}

#[test]
fn a_word_of_a_newer_build_for_a_key_that_came_after_the_second_pass_costs_that_key_and_the_rest_of_the_file_is_used() {
    let unsaid = Config::parse("").unwrap();
    for word in WORDS_OF_A_NEWER_BUILD {
        let (table, key, _) = word;
        let path = if table.is_empty() { key.to_string() } else { format!("{table}.{key}") };
        let (config, problem) = load(&format!("word-{path}"), file_with(&[word]).as_bytes());
        let problem = problem.unwrap_or_else(|| panic!("{path}: a word that is not read was not told"));
        assert!(problem.contains(&path) && !problem.contains('\n'), "{path}: {problem}");
        the_rest_is_used(&path, &config);
        assert!(is_as_unsaid(key, &config, &unsaid), "{path}: the key is not read as when the file does not say it");
    }
}

#[test]
fn every_one_of_those_words_at_once_costs_only_those_keys() {
    let unsaid = Config::parse("").unwrap();
    let (config, problem) = load("all-words", file_with(&WORDS_OF_A_NEWER_BUILD).as_bytes());
    let problem = problem.expect("words that are not read were not told");
    assert!(problem.contains("also left out") && !problem.contains('\n'), "{problem}");
    the_rest_is_used("all at once", &config);
    for (_, key, _) in WORDS_OF_A_NEWER_BUILD {
        assert!(is_as_unsaid(key, &config, &unsaid), "{key}: the key is not read as when the file does not say it");
    }
}
