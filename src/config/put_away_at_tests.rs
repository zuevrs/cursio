//! `put_away_at` (b4149): which corner of the panes the strip of the floating windows that are put away stands in. `bottom_left` unless the file says another of the four words, and no other
//! word is read (a word that is not one is a mistake of the file with its line, and the rest of the file is kept, so the key reads as `bottom_left`); one flat key at the top of the file when
//! Settings, the palette or a capsule let go over another corner writes it; the template names the key at its default; the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("put_away_at")).count()
}

#[test]
fn it_is_the_foot_at_the_left_unless_the_file_says_another_corner_and_each_word_reads_back() {
    assert_eq!(Config::default().put_away_at, PutAwayAt::BottomLeft, "where the strip always stood");
    assert_eq!(Config::parse("").unwrap().put_away_at, PutAwayAt::BottomLeft, "and in an empty file");
    for (word, corner) in [("bottom_left", PutAwayAt::BottomLeft), ("top_left", PutAwayAt::TopLeft), ("top_right", PutAwayAt::TopRight), ("bottom_right", PutAwayAt::BottomRight)] {
        let read = Config::parse(&format!("put_away_at = \"{word}\"\n")).unwrap().put_away_at;
        assert_eq!(read, corner, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("strip_at = \"bottom\"\ntabs_side = \"right\"\n").unwrap().put_away_at, PutAwayAt::BottomLeft, "no other key moves the strip of the windows that are put away");
}

#[test]
fn a_word_that_is_none_of_the_four_is_a_mistake_of_the_file_and_the_key_reads_as_the_foot_at_the_left() {
    for word in ["Top_Left", "top", "bottom", "left", "right", "center", "", "1", "bottom-left", "topleft", "bottom_center"] {
        assert!(Config::parse(&format!("put_away_at = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("put_away_at = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"horizontal\"\nput_away_at = \"sideways\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.put_away_at), (TabsLayout::Horizontal, Density::Compact, PutAwayAt::BottomLeft), "the rest is kept and the key is the default");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("put_away_at"), "{left_out:?}");
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"horizontal\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::PutAwayAt(PutAwayAt::TopRight).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.put_away_at, PutAwayAt::TopRight);
        assert_eq!((config.tabs, config.strip_at, config.tabs_side), (before.tabs, before.strip_at, before.tabs_side), "the places of the tabs are not what it writes");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("put_away_at = \"top_right\""), "the word of the file for it:\n{text}");
        let table = text.lines().position(|line| line.trim_start().starts_with('[')).unwrap_or(usize::MAX);
        let at = text.lines().position(|line| line.trim_start().starts_with("put_away_at")).unwrap();
        assert!(at < table, "a key of the top, not of a table:\n{text}");
        let back = apply(&text, &Pick::PutAwayAt(PutAwayAt::BottomLeft).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().put_away_at, PutAwayAt::BottomLeft);
        assert_eq!(keys(&back), 1, "the same key is changed in place, and the foot at the left is written as a word too");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# put_away_at = \"bottom_left\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().put_away_at, PutAwayAt::BottomLeft);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap_or_else(|| panic!("the template has no line that begins {key}"));
    assert!(at("# put_away_at") < at("# [terminal]"), "it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_key_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `put_away_at` |")).expect("the table has a row for put_away_at");
    for word in [
        "`\"bottom_left\"`",
        "`top_left`",
        "`top_right`",
        "`bottom_right`",
        "ONE corner",
        "under the heads of the panes",
        "a mistake of the file",
        "`Put-away windows`",
        "`Move put-away windows\u{2026}`",
    ] {
        assert!(row.contains(word), "the row of put_away_at in REFERENCE.md does not say {word}");
    }
}
