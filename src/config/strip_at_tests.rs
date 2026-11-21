//! `strip_at` (the owner's A1039f): which edge of the window the strip of the horizontal tabs stands at. `top` unless the file says `bottom`; the two words and
//! no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept, so the key reads as `top`); one key at the top of
//! the file when the setting writes it; the one choice of the place of the tabs (`TabsPlace`) writes `tabs` and the edge key of the layout it names and nothing
//! else; the template names the key at its default; the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_top_unless_the_file_says_bottom_and_each_word_reads_back() {
    assert_eq!(Config::default().strip_at, StripAt::Top);
    assert_eq!(Config::parse("").unwrap().strip_at, StripAt::Top);
    for (word, edge) in [("top", StripAt::Top), ("bottom", StripAt::Bottom)] {
        let read = Config::parse(&format!("strip_at = \"{word}\"\n")).unwrap().strip_at;
        assert_eq!(read, edge, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tabs = \"horizontal\"\n").unwrap().strip_at, StripAt::Top, "the layout of the tabs does not choose the edge");
    assert_eq!(Config::parse("tabs_hide = \"auto\"\n").unwrap().strip_at, StripAt::Top, "nor does the hiding");
    assert_eq!(Config::parse("tabs_side = \"right\"\n").unwrap().strip_at, StripAt::Top, "nor does the edge of the list");
    assert_eq!((StripAt::Top.other(), StripAt::Bottom.other()), (StripAt::Bottom, StripAt::Top), "the command goes to the other");
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file_and_the_key_reads_as_top() {
    for word in ["Bottom", "TOP", "left", "right", "", "both", "middle", "1", "on", "b", "below", "above"] {
        assert!(Config::parse(&format!("strip_at = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("strip_at = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("strip_at = 2").is_err());
    let text = "tabs = \"horizontal\"\nstrip_at = \"sideways\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.strip_at), (TabsLayout::Horizontal, Density::Compact, StripAt::Top), "the rest is kept and the key is the default");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("strip_at"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str, key: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with(key)).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"horizontal\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::StripAt(StripAt::Bottom).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.strip_at, StripAt::Bottom);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the edge writes");
        assert_eq!(config.tabs_hide, before.tabs_hide, "nor the hiding");
        assert_eq!(config.tabs_side, before.tabs_side, "nor the edge of the list");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text, "strip_at"), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("strip_at = \"bottom\""), "the word of the file for it is bottom:\n{text}");
        let back = apply(&text, &Pick::StripAt(StripAt::Top).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().strip_at, StripAt::Top);
        assert_eq!(keys(&back, "strip_at"), 1, "the same key is changed in place, and top is written as a word too");
    }
}

#[test]
fn the_choice_of_the_place_writes_the_layout_and_the_edge_of_that_layout_only() {
    // From a file that sets all four keys: a place changes `tabs` and ONE of the two edge keys, never the other edge and never the hiding.
    let start = "tabs = \"vertical\"\ntabs_side = \"right\"\nstrip_at = \"bottom\"\ntabs_hide = \"auto\"\n\n[terminal]\nscrollback = 5000\n";
    for (place, tabs, side, strip) in [
        (TabsPlace::Top, TabsLayout::Horizontal, TabsSide::Right, StripAt::Top),
        (TabsPlace::Bottom, TabsLayout::Horizontal, TabsSide::Right, StripAt::Bottom),
        (TabsPlace::Left, TabsLayout::Vertical, TabsSide::Left, StripAt::Bottom),
        (TabsPlace::Right, TabsLayout::Vertical, TabsSide::Right, StripAt::Bottom),
    ] {
        let text = apply(start, &Pick::TabsPlace(place).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!((config.tabs, config.tabs_side, config.strip_at), (tabs, side, strip), "{place:?}:\n{text}");
        assert_eq!(config.tabs_hide, TabsHide::Auto, "{place:?}: the hiding is the person's own word and stays");
        assert_eq!(config.terminal.scrollback, 5000, "{place:?}: so is the rest of the file");
        for key in ["tabs", "tabs_side", "strip_at", "tabs_hide"] {
            assert_eq!(keys(&text, &format!("{key} =")), 1, "{place:?}: {key} stays one line:\n{text}");
        }
        assert_eq!(TabsPlace::of(&config), place, "{place:?}: the place that was written is the place that is read back");
    }
    // From a file that has none of them: the layout and the edge of the layout are written, and no key that the choice does not need.
    for (place, written, left_out) in [
        (TabsPlace::Bottom, ["tabs = \"horizontal\"", "strip_at = \"bottom\""], "tabs_side"),
        (TabsPlace::Left, ["tabs = \"vertical\"", "tabs_side = \"left\""], "strip_at"),
    ] {
        let text = apply("theme = \"dark\"\n", &Pick::TabsPlace(place).changes()).unwrap();
        for line in written {
            assert!(text.contains(line), "{place:?} writes {line}:\n{text}");
        }
        assert!(!text.contains(left_out), "{place:?} writes no {left_out}, which the person did not set:\n{text}");
        assert!(!text.contains("tabs_hide"), "{place:?} writes no tabs_hide:\n{text}");
    }
}

#[test]
fn the_place_is_read_from_the_three_keys_and_the_edge_of_the_other_layout_does_not_count() {
    for (text, place) in [
        ("tabs = \"horizontal\"\n", TabsPlace::Top),
        ("tabs = \"horizontal\"\nstrip_at = \"bottom\"\n", TabsPlace::Bottom),
        ("tabs = \"horizontal\"\nstrip_at = \"bottom\"\ntabs_side = \"right\"\n", TabsPlace::Bottom),
        ("tabs = \"vertical\"\n", TabsPlace::Left),
        ("tabs = \"vertical\"\ntabs_side = \"right\"\nstrip_at = \"bottom\"\n", TabsPlace::Right),
    ] {
        assert_eq!(TabsPlace::of(&Config::parse(text).unwrap()), place, "{text:?}");
    }
    assert_eq!(TabsPlace::ALL.len(), 4, "the choice has four words");
    for place in TabsPlace::ALL {
        let horizontal = matches!(place, TabsPlace::Top | TabsPlace::Bottom);
        assert_eq!(place.layout() == TabsLayout::Horizontal, horizontal, "{place:?}");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# strip_at = \"top\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().strip_at, StripAt::Top);
    assert_eq!(Config::parse("strip_at = \"bottom\"").unwrap().strip_at, StripAt::Bottom, "and the other word is read");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# tabs_side") < at("# strip_at"), "it follows the edge of the list, which is its neighbour");
    assert!(at("# strip_at") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_key_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `strip_at` |")).expect("the table has a row for strip_at");
    for word in [
        "`top` or `bottom`",
        "`\"top\"`",
        "the last row of the window",
        "`tabs = \"horizontal\"`",
        "ignored with the list",
        "never changes `tabs`",
        "a mistake of the file",
        "`tabs_hide = \"auto\"`",
        "`Tab position`",
        "`Put the tabs at the bottom`",
        "`Put the tabs at the top`",
    ] {
        assert!(row.contains(word), "the row of strip_at in REFERENCE.md does not say {word}");
    }
}
