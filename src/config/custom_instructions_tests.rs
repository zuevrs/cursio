//! `custom_instructions` (b2751): the person's own text that every agent is told besides its own words. Empty unless the file says it, read as the text it is, cut at
//! the most that a field keeps (`CUSTOM_INSTRUCTIONS_MOST`) where it is used, written by the setting as one key and taken out again by an empty one, and documented
//! in the reference and the template.

use super::*;
use crate::config_edit::{Pick, apply};

/// A text with every shape that a TOML string must carry through: new lines, quotes of both kinds and three of them in a row, a backslash, a letter of two parts and a family.
const HOSTILE: &str = "Answer in French.\n\nUse \"double\" and 'single' quotes, and ''' or \"\"\" as well.\r\nA path: C:\\Users\\me\\notes\\new\nLine with a tab:\tend\n\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} caf\u{e9} \u{1F1F7}\u{1F1FA}";

#[test]
fn the_most_is_four_thousand_and_the_window_and_the_template_say_so() {
    assert_eq!(CUSTOM_INSTRUCTIONS_MOST, 4_000, "the limit that the field, the sentence beside it and the file agree on");
    assert!(TEMPLATE.contains("4,000"), "the template says the limit");
}

#[test]
fn it_is_empty_unless_the_file_says_it() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("new_tab = \"terminal\"\n").unwrap()] {
        assert_eq!(config.custom_instructions, "");
        assert_eq!(config.custom_instructions_text(), "", "nothing is sent for it");
    }
    let config = Config::parse("custom_instructions = \"Answer in French.\"\n").unwrap();
    assert_eq!(config.custom_instructions, "Answer in French.");
    assert_eq!(config.custom_instructions_text(), "Answer in French.");
}

#[test]
fn what_is_sent_is_the_text_without_the_spaces_at_its_ends_and_a_text_of_only_spaces_is_empty() {
    for (written, sent) in [("  Answer in French.  ", "Answer in French."), ("\n\nA\n\nB\n\n", "A\n\nB"), (" \t\r\n ", ""), ("\u{a0}\u{2003} ", "")] {
        let config = Config { custom_instructions: written.to_string(), ..Config::default() };
        assert_eq!(config.custom_instructions_text(), sent, "{written:?}");
    }
}

#[test]
fn a_file_that_holds_more_than_the_most_is_cut_at_the_last_whole_letter_and_nothing_longer_is_ever_sent() {
    let long = Config { custom_instructions: "x".repeat(CUSTOM_INSTRUCTIONS_MOST + 500), ..Config::default() };
    assert_eq!(long.custom_instructions_text().chars().count(), CUSTOM_INSTRUCTIONS_MOST);
    let exact = Config { custom_instructions: "y".repeat(CUSTOM_INSTRUCTIONS_MOST), ..Config::default() };
    assert_eq!(exact.custom_instructions_text().chars().count(), CUSTOM_INSTRUCTIONS_MOST, "the most itself is kept whole");
    // A family of emoji is one letter to the eye: the cut never stands in the middle of it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let text = format!("{}{family}{family}", "z".repeat(CUSTOM_INSTRUCTIONS_MOST - 3));
    let cut = Config { custom_instructions: text, ..Config::default() }.custom_instructions_text();
    assert!(cut.chars().count() <= CUSTOM_INSTRUCTIONS_MOST, "{}", cut.chars().count());
    assert!(!cut.ends_with('\u{200D}') && !cut.ends_with('\u{1F468}') && !cut.ends_with('\u{1F469}'), "no half of a family is left at the end");
    let huge = Config { custom_instructions: "w".repeat(3_000_000), ..Config::default() };
    assert_eq!(huge.custom_instructions_text().chars().count(), CUSTOM_INSTRUCTIONS_MOST);
}

#[test]
fn any_text_is_read_back_whole_and_the_rest_of_the_file_is_not_lost() {
    let start = "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n";
    for text in [HOSTILE.to_string(), "plain".to_string(), "a\\nb".to_string(), "\"\"\"".to_string(), "'''".to_string(), "x".repeat(CUSTOM_INSTRUCTIONS_MOST)] {
        let written = apply(start, &Pick::CustomInstructions(text.clone()).changes()).unwrap();
        let read = Config::parse(&written).unwrap_or_else(|error| panic!("{:?} is written so that it reads: {error}\n{written}", &text[..text.len().min(20)]));
        assert_eq!(read.custom_instructions, text.trim(), "the text comes back whole, trimmed at its ends");
        assert_eq!(read.terminal.scrollback, 5000, "the rest of the file is as it was");
        assert_eq!(read.theme, Config::parse(start).unwrap().theme);
    }
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("custom_instructions")).count()
}

#[test]
fn the_setting_writes_one_key_and_an_empty_one_takes_it_out_again() {
    for start in [TEMPLATE, "theme = \"dark\"\n\n[terminal]\nscrollback = 5000\n"] {
        let text = apply(start, &Pick::CustomInstructions("Answer in French.".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().custom_instructions, "Answer in French.");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        let again = apply(&text, &Pick::CustomInstructions("Keep replies short.".to_string()).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().custom_instructions, "Keep replies short.");
        assert_eq!(keys(&again), 1, "the same key is changed in place");
        let none = apply(&again, &Pick::CustomInstructions(String::new()).changes()).unwrap();
        assert_eq!(Config::parse(&none).unwrap().custom_instructions, "");
        assert_eq!(keys(&none), 0, "an empty text takes the key out:\n{none}");
        let blank = apply(&again, &Pick::CustomInstructions(" \n\t ".to_string()).changes()).unwrap();
        assert_eq!(keys(&blank), 0, "so does one of only spaces: it is no instructions");
        assert_eq!(Config::parse(&none).unwrap().terminal.scrollback, Config::parse(start).unwrap().terminal.scrollback, "the rest of the file is as it was");
    }
}

#[test]
fn the_setting_never_writes_more_than_the_most() {
    let written = apply(TEMPLATE, &Pick::CustomInstructions("q".repeat(CUSTOM_INSTRUCTIONS_MOST * 3)).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().custom_instructions.chars().count(), CUSTOM_INSTRUCTIONS_MOST);
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains("| `custom_instructions` |"), "docs/REFERENCE.md has a row for custom_instructions");
    assert!(crate::testkit::tree::read("docs/REFERENCE.md").contains("4,000"), "and the row says the most");
    assert!(TEMPLATE.contains("# custom_instructions = "), "the template has the key, commented out");
    let uncommented: String = TEMPLATE
        .lines()
        .map(|line| if line.starts_with("# custom_instructions = ") { line.trim_start_matches("# ").to_string() } else { String::new() })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(Config::parse(&uncommented).is_ok(), "the example in the template is a line that reads");
}
