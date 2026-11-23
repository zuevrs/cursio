//! `list_sort`: how the tabs of the vertical list are put in order. `tabs` (the order the window has them) unless the file says `updated`, `created` or `title`; the four words
//! and no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept); one key at the top of the file when the menu of the funnel
//! writes it; the template names it at its default; the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_the_order_of_the_tabs_unless_the_file_names_a_sort_and_each_word_reads_back() {
    assert_eq!(Config::default().list_sort, ListSort::Tabs);
    assert_eq!(Config::parse("").unwrap().list_sort, ListSort::Tabs);
    for (word, sort) in [("tabs", ListSort::Tabs), ("updated", ListSort::Updated), ("created", ListSort::Created), ("title", ListSort::Title)] {
        let read = Config::parse(&format!("list_sort = \"{word}\"\n")).unwrap().list_sort;
        assert_eq!(read, sort, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("eye_group = \"needs_you\"\n").unwrap().list_sort, ListSort::Tabs, "the order of the eye's list is not a sort of the tabs");
}

#[test]
fn a_word_that_is_not_one_of_the_four_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["Updated", "name", "recent", "newest", "alphabetical", "", "yes", "1", "created_at"] {
        assert!(Config::parse(&format!("list_sort = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("list_sort = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"vertical\"\nlist_sort = \"newest\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.list_sort), (TabsLayout::Vertical, Density::Compact, ListSort::Tabs));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("list_sort"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("list_sort")).count()
}

#[test]
fn the_menu_of_the_funnel_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::ListSort(ListSort::Title).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.list_sort, ListSort::Title);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the sort writes");
        assert_eq!(config.eye_group, before.eye_group, "nor is the order of the eye's list");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("list_sort = \"title\""), "the word of the file for it is title:\n{text}");
        let back = apply(&text, &Pick::ListSort(ListSort::Tabs).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().list_sort, ListSort::Tabs);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# list_sort = \"tabs\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().list_sort, ListSort::Tabs);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# eye_group") < at("# list_sort"), "it follows the key of the order of the eye's list");
    assert!(at("# list_sort") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_sort_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `list_sort` |")).expect("the table has a row for list_sort");
    for word in ["`tabs`", "`updated`", "`created`", "`title`", "`Sort by`", "`Manual`", "pinned", "with the funnel lit"] {
        assert!(row.contains(word), "the row of list_sort in REFERENCE.md does not say {word}");
    }
    assert!(row.contains("| `\"tabs\"` |"), "the default is written in the row");
}

#[test]
fn the_marks_of_the_tabs_are_read_entry_by_entry_and_stand_or_fall_with_the_layout() {
    // The numbers of the panes are of one run of the session server, so the marks that name tabs by them are written and read as the tabs are (`LAYOUT_KEYS`).
    assert!(LAYOUT_KEYS.contains(&"list_tabs"));
    let mut text = serde_json::json!({ "server_id": 7, "active": 0, "tabs": [] });
    text["list_tabs"] = serde_json::json!([{ "panes": [1, 2], "opened": 5 }, 3, { "panes": "x" }, { "panes": [4], "opened": "late" }, { "panes": [6] }]);
    let state = read_what_can_be_read(&text.to_string()).expect("the layout reads");
    assert_eq!(
        state.list_tabs,
        [ListTab { panes: vec![1, 2], section: None, opened: Some(5) }, ListTab { panes: vec![6], section: None, opened: None }],
        "an entry that cannot be read costs that entry and not the list"
    );
    let none = read_what_can_be_read(&serde_json::json!({ "server_id": 7, "active": 0, "tabs": [] }).to_string()).expect("the layout reads");
    assert!(none.list_tabs.is_empty());
    assert!(!serde_json::to_string(&none).unwrap().contains("list_tabs"), "a layout with no marks writes no key");
}
