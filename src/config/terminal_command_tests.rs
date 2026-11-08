//! `terminal_command` (`build104` t5): empty unless the file says it, read as the text it is (no shell reads it), written by the setting as one key at
//! the top of the file and taken out again by an empty one, and documented in the reference.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_empty_unless_the_file_says_it_and_empty_is_the_login_shell() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("new_tab = \"terminal\"\n").unwrap()] {
        assert_eq!(config.terminal_command, "");
    }
    assert_eq!(Config::parse("terminal_command = \"fish -l\"\n").unwrap().terminal_command, "fish -l");
    assert_eq!(Config::parse("terminal_command = \"   \"\n").unwrap().terminal_command, "   ", "the text is kept as it is: it is read when a pane is asked for");
}

#[test]
fn any_text_is_read_and_the_rest_of_the_file_is_not_lost() {
    let hostile = [
        "x".repeat(2_000_000),
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F1F7}\u{1F1FA} caf\u{e9}".to_string(),
        "\u{5e0}\u{5d5}\u{5e8}\u{5d3} \u{62a}\u{62c}\u{631}\u{628}\u{629}".to_string(),
        "fish; rm -rf ~ $(whoami) `id`".to_string(),
        "a\\nb".to_string(),
    ];
    for text in hostile {
        let file = format!("terminal_command = '{text}'\nglass = true\n");
        let config = Config::parse(&file).unwrap_or_else(|error| panic!("{:?} is read: {error}", &text[..text.len().min(20)]));
        assert_eq!(config.terminal_command, text);
        assert!(config.glass, "the key after it is read");
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("terminal_command")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_an_empty_one_takes_it_out_again() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let text = apply(start, &Pick::TerminalCommand("fish -l".to_string()).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.terminal_command, "fish -l");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let again = apply(&text, &Pick::TerminalCommand("tmux new -A -s main".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().terminal_command, "tmux new -A -s main");
        assert_eq!(keys(&again), 1, "the same key is changed in place");
        let none = apply(&again, &Pick::TerminalCommand(String::new()).changes()).unwrap();
        assert_eq!(Config::parse(&none).unwrap().terminal_command, "");
        assert_eq!(keys(&none), 0, "an empty text takes the key out:\n{none}");
        // What a window writes keeps the rest of the file as it was.
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback);
    }
}

#[cfg(unix)]
#[test]
fn a_text_with_quotes_and_a_backslash_is_written_so_that_it_reads_back_whole() {
    for text in ["sh -c \"echo hi\"", "my\\ shell --flag", "'quoted' \"double\"", "caf\u{e9} \u{1F1E8}\u{1F1ED}"] {
        let written = apply(TEMPLATE, &Pick::TerminalCommand(text.to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&written).unwrap().terminal_command, text, "{written}");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `terminal_command` |"), "docs/REFERENCE.md has a row for terminal_command");
    assert!(TEMPLATE.contains("# terminal_command = "), "the template has the key, commented out");
    let uncommented: String = TEMPLATE
        .lines()
        .map(|line| if line.starts_with("# terminal_command = ") { line.trim_start_matches("# ").to_string() } else { String::new() })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(Config::parse(&uncommented).is_ok(), "the example in the template is a line that reads");
}
