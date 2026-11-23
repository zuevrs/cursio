//! `list_buttons`, the order of the buttons in the head and in the foot of the list of the vertical tabs: the order they always stood in for a file that says nothing, the two words and no others (a word
//! that is not one is a mistake of the file with its line, and the rest of the file is kept), one key at the top of the file when the setting writes it, and the template and the reference that carry the key.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_has_the_buttons_in_the_order_they_always_stood() {
    for text in ["", "theme = \"dark\"\n", "tabs = \"vertical\"\ntabs_side = \"right\"\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().list_buttons, ListButtons::Standard, "{text:?}");
    }
    assert_eq!(Config::default().list_buttons, ListButtons::Standard);
    assert!(!ListButtons::Standard.is_reversed() && ListButtons::Reversed.is_reversed());
}

#[test]
fn each_of_the_two_words_reads_back_and_no_other_word_is_one() {
    for (word, order) in [("standard", ListButtons::Standard), ("reversed", ListButtons::Reversed)] {
        let read = Config::parse(&format!("list_buttons = \"{word}\"\n")).unwrap().list_buttons;
        assert_eq!(read, order, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    for word in ["reverse", "Reversed", "REVERSED", "flipped", "mirrored", "", "yes", "1", "default"] {
        assert!(Config::parse(&format!("list_buttons = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("list_buttons = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"vertical\"\nlist_buttons = \"backwards\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.list_buttons), (TabsLayout::Vertical, Density::Compact, ListButtons::Standard));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("list_buttons"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("list_buttons ")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::ListButtons(ListButtons::Reversed).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.list_buttons, ListButtons::Reversed);
        assert_eq!((config.tabs, config.tabs_side, config.list_rows), (before.tabs, before.tabs_side, before.list_rows), "the list, its edge and what its rows say are not what the line writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("list_buttons = \"reversed\""), "the word of the file for it is reversed:\n{text}");
        let back = apply(&text, &Pick::ListButtons(ListButtons::Standard).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().list_buttons, ListButtons::Standard);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_and_the_reference_carry_the_key_at_its_default() {
    let line = "# list_buttons = \"standard\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().list_buttons, ListButtons::Standard, "the line as a person turns it on is today's order");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# list_rows") < at("# list_buttons"), "it follows the keys of the tabs that stand at the top");
    assert!(at("# list_buttons") < at("# [terminal]"), "and it is a key of the top, not of a table");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `list_buttons` |")).expect("the table has a row for list_buttons");
    assert!(row.contains("| `\"standard\"` |"), "the default is written in the row");
    assert!(row.contains("`standard`") && row.contains("`reversed`"), "and so are its two words");
}
