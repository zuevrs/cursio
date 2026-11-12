//! `browser_path` (build259): the browser of the agents that a person chose, the program of a Chromium or, on a Mac, its `.app`. It is not
//! set unless the file says it (a file of an older build reads it as absent), blanks round it are no path, the setting writes one key at the
//! top of the file and an empty one takes it out again, a Windows path with its backslashes reads back whole, and the reference and the
//! template say it.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_not_set_unless_the_file_says_it_and_blanks_are_no_path() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("browser_panel = \"manual\"\n").unwrap()] {
        assert_eq!(config.browser_path, None);
    }
    let path = |text: &str| Config::parse(&format!("browser_path = '{text}'\n")).unwrap().browser_path;
    assert_eq!(path("/Applications/Brave Browser.app").as_deref(), Some("/Applications/Brave Browser.app"));
    assert_eq!(path("  /usr/bin/chromium  ").as_deref(), Some("/usr/bin/chromium"), "the blanks round a path are not part of it");
    assert_eq!(path("   "), None);
    assert_eq!(path(""), None, "an empty path is none");
}

#[test]
fn the_files_of_the_older_builds_read_it_as_absent_and_are_read_as_they_were() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/config/fixtures");
    let mut read = 0;
    for entry in std::fs::read_dir(&folder).expect("the folder of the old config files") {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "toml") {
            let text = std::fs::read_to_string(&path).unwrap();
            let config = Config::parse(&text).unwrap_or_else(|error| panic!("{} is read: {error}", path.display()));
            assert_eq!(config.browser_path, None, "{}", path.display());
            read += 1;
        }
    }
    assert!(read >= 5, "the old files were looked at: {read}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("browser_path")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_an_empty_one_takes_it_out_again() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let text = apply(start, &Pick::BrowserPath("/usr/bin/chromium".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().browser_path.as_deref(), Some("/usr/bin/chromium"));
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let again = apply(&text, &Pick::BrowserPath("/Applications/Arc.app".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().browser_path.as_deref(), Some("/Applications/Arc.app"));
        assert_eq!(keys(&again), 1, "the same key is changed in place");
        let none = apply(&again, &Pick::BrowserPath(String::new()).changes()).unwrap();
        assert_eq!(Config::parse(&none).unwrap().browser_path, None);
        assert_eq!(keys(&none), 0, "an empty path takes the key out:\n{none}");
        let blank = apply(&again, &Pick::BrowserPath("   ".to_string()).changes()).unwrap();
        assert_eq!(keys(&blank), 0, "so does one of only spaces: it is no path");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn a_path_with_backslashes_quotes_and_accents_is_written_so_that_it_reads_back_whole() {
    for text in [r"C:\Program Files\Google\Chrome\Application\chrome.exe", "/Users/an \"o\"/Brave Browser.app", "/Users/zo\u{eb}/\u{1F310}/chrome"] {
        let written = apply(TEMPLATE, &Pick::BrowserPath(text.to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&written).unwrap().browser_path.as_deref(), Some(text), "{written}");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `browser_path` |"), "docs/REFERENCE.md has a row for browser_path");
    assert!(TEMPLATE.contains("# browser_path = "), "the template has the key, commented out");
    let uncommented: String = TEMPLATE
        .lines()
        .map(|line| if line.starts_with("# browser_path = ") { line.trim_start_matches("# ").to_string() } else { String::new() })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(Config::parse(&uncommented).is_ok(), "the example in the template is a line that reads");
    assert!(Config::parse(&uncommented).unwrap().browser_path.is_some(), "and it is a path");
}

#[test]
fn the_file_of_windows_gives_a_path_of_windows_as_the_example_and_it_reads() {
    let file = super::windows_template::template_for(true).into_owned();
    let example = file.lines().find(|line| line.starts_with("# browser_path = ")).expect("the file of Windows has the key");
    assert_eq!(example, r"# browser_path = 'C:\Program Files\Google\Chrome\Application\chrome.exe'");
    assert!(!file.contains("/Applications/Brave Browser.app"), "nothing of a Mac's is left in it");
    let read = Config::parse(example.trim_start_matches("# ")).unwrap();
    assert_eq!(read.browser_path.as_deref(), Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
}
