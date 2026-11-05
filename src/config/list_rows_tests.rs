//! `list_rows` (build138, t3): what a row of a Thread says in the list of the vertical tabs and in the Sessions panel. `title` unless the file says
//! `with_model`; the two words and no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept, as
//! fix150 reads it); one key at the top of the file when Settings or the palette writes it; the template names it at its default; the reference says
//! what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_title_unless_the_file_says_with_model_and_each_word_reads_back() {
    assert_eq!(Config::default().list_rows, ListRows::Title);
    assert_eq!(Config::parse("").unwrap().list_rows, ListRows::Title);
    for (word, rows) in [("title", ListRows::Title), ("with_model", ListRows::WithModel)] {
        let read = Config::parse(&format!("list_rows = \"{word}\"\n")).unwrap().list_rows;
        assert_eq!(read, rows, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().list_rows, ListRows::Title, "the layout of the tabs does not add the line");
    assert_eq!(Config::parse("tab_facts = [\"branch\"]\n").unwrap().list_rows, ListRows::Title, "nor does naming the facts");
    assert!(!ListRows::Title.shows_model() && ListRows::WithModel.shows_model());
    assert_eq!((ListRows::from_switch(false), ListRows::from_switch(true)), (ListRows::Title, ListRows::WithModel), "a switch is on for with_model");
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["with model", "WithModel", "with-model", "Title", "model", "", "yes", "1", "full", "titles"] {
        assert!(Config::parse(&format!("list_rows = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("list_rows = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"vertical\"\nlist_rows = \"model\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.list_rows), (TabsLayout::Vertical, Density::Compact, ListRows::Title));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("list_rows"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("list_rows")).count()
}

#[test]
fn the_switch_and_the_palette_write_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::ListRows(ListRows::WithModel).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.list_rows, ListRows::WithModel);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the line writes");
        assert_eq!(config.tab_facts, before.tab_facts, "nor are the facts under the name");
        assert_eq!(config.eye_group, before.eye_group, "nor is how the eye's list is ordered");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("list_rows = \"with_model\""), "the word of the file for it is with_model:\n{text}");
        let back = apply(&text, &Pick::ListRows(ListRows::Title).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().list_rows, ListRows::Title);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# list_rows = \"title\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().list_rows, ListRows::Title);
    assert_eq!(Config::parse("list_rows = \"with_model\"").unwrap().list_rows, ListRows::WithModel, "and the other word is read");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# eye_group") < at("# list_rows"), "it follows the keys of the tabs that stand at the top");
    assert!(at("# list_rows") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_line_is_and_where_it_is_not() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `list_rows` |")).expect("the table has a row for list_rows");
    for word in [
        "`title` or `with_model`",
        "the list of the vertical tabs",
        "the Sessions panel",
        "`Claude Code, Sonnet 5.5`",
        "as tall as the eye's row",
        "a Terminal",
        "`tab_facts`",
        "`Model under Threads`",
        "`Show model under Threads`",
        "`Hide model under Threads`",
    ] {
        assert!(row.contains(word), "the row of list_rows in REFERENCE.md does not say {word}");
    }
    assert!(row.contains("| `\"title\"` |"), "the default is written in the row");
}
