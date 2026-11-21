//! `tabs_side` (build187, b673): which edge of the window the list of the vertical tabs stands at. `left` unless the file says `right`; the two words and no
//! others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept); one key at the top of the file when the
//! setting writes it; the template names it at its default; the reference says what it does and what it does not do; and each edge keeps its own width in
//! the layout (`sidebar_width` is the left's, so a layout from before the right read as it was).

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_left_unless_the_file_says_right_and_each_word_reads_back() {
    assert_eq!(Config::default().tabs_side, TabsSide::Left);
    assert_eq!(Config::parse("").unwrap().tabs_side, TabsSide::Left);
    for (word, side) in [("left", TabsSide::Left), ("right", TabsSide::Right)] {
        let read = Config::parse(&format!("tabs_side = \"{word}\"\n")).unwrap().tabs_side;
        assert_eq!(read, side, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().tabs_side, TabsSide::Left, "the layout of the tabs does not choose the edge");
    assert_eq!(Config::parse("tabs_hide = \"auto\"\n").unwrap().tabs_side, TabsSide::Left, "nor does the drawer");
    assert_eq!((TabsSide::Left.other(), TabsSide::Right.other()), (TabsSide::Right, TabsSide::Left), "the command goes to the other");
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["Right", "LEFT", "top", "", "both", "center", "1", "on", "r"] {
        assert!(Config::parse(&format!("tabs_side = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("tabs_side = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("tabs_side = 2").is_err());
    let text = "tabs = \"vertical\"\ntabs_side = \"middle\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.tabs_side), (TabsLayout::Vertical, Density::Compact, TabsSide::Left));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("tabs_side"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tabs_side")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::TabsSide(TabsSide::Right).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.tabs_side, TabsSide::Right);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the edge writes");
        assert_eq!(config.tabs_hide, before.tabs_hide, "nor the drawer");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("tabs_side = \"right\""), "the word of the file for it is right:\n{text}");
        let back = apply(&text, &Pick::TabsSide(TabsSide::Left).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().tabs_side, TabsSide::Left);
        assert_eq!(keys(&back), 1, "the same key is changed in place, and left is written as a word too");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# tabs_side = \"left\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().tabs_side, TabsSide::Left);
    assert_eq!(Config::parse("tabs_side = \"right\"").unwrap().tabs_side, TabsSide::Right, "and the other word is read");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# tabs_hide") < at("# tabs_side"), "it follows the key of the list that hides");
    assert!(at("# tabs_side") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_edge_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tabs_side` |")).expect("the table has a row for tabs_side");
    for word in [
        "`left` or `right`",
        "right edge",
        "traffic lights",
        "`sidebar_width_right`",
        "nothing with the tabs along the top",
        "`tabs` is not changed",
        // MENDED to the new fact (his A1039f, rule 8): the Settings row was `Tab list side`; it is `Tab position`, one choice of four words, and the manual names it so.
        "`Tab position`",
        "`Put the tab list on the right`",
    ] {
        assert!(row.contains(word), "the row of tabs_side in REFERENCE.md does not say {word}");
    }
}

#[test]
fn each_edge_keeps_its_own_width_in_the_layout_and_an_older_layout_reads_as_it_was() {
    // Nothing is written for a width that was never chosen, so a layout from before the right edge has no key for it.
    let plain = serde_json::to_string(&State::default()).unwrap();
    assert!(!plain.contains("sidebar_width_right"), "{plain}");
    let old: State = serde_json::from_str(r#"{"sidebar_width": 310.0}"#).unwrap();
    assert_eq!((old.sidebar_width, old.sidebar_width_right), (Some(310.0), None), "the old key is the left's");
    // Each is written under its own key and read back, with the other untouched.
    let both = State { sidebar_width: Some(300.0), sidebar_width_right: Some(260.0), ..State::default() };
    let text = serde_json::to_string(&both).unwrap();
    assert!(text.contains("\"sidebar_width\":300") && text.contains("\"sidebar_width_right\":260"), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap(), both);
    let right_only = State { sidebar_width_right: Some(260.0), ..State::default() };
    let text = serde_json::to_string(&right_only).unwrap();
    assert!(text.contains("sidebar_width_right") && !text.contains("\"sidebar_width\""), "{text}");
}
